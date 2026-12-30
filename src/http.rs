use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::TcpStream;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::platform::{reveal_path, trash_file, user_home};
use crate::scanner::{ext_of, perform_scan};
use crate::state::AppState;

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn mime_for(path: &Path) -> &'static str {
    match ext_of(path).as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        "tif" | "tiff" => "image/tiff",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "ogv" => "video/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" | "aac" => "audio/mp4",
        "wma" => "audio/x-ms-wma",
        _ => "application/octet-stream",
    }
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((h << 4) | l);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn parse_query(qs: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in qs.split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(url_decode(k), url_decode(v));
        } else {
            map.insert(url_decode(pair), String::new());
        }
    }
    map
}

fn parse_json_str(body: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let idx = body.find(&pat)?;
    let rest = body[idx + pat.len()..].trim_start().strip_prefix(':')?.trim_start();
    let s = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            return Some(out);
        }
        if c == '\\' {
            if let Some(esc) = chars.next() {
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            }
        } else {
            out.push(c);
        }
    }
    None
}

fn normalize_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Path is required".into());
    }
    let mut norm = PathBuf::new();
    for c in PathBuf::from(trimmed).components() {
        match c {
            Component::Prefix(p) => norm.push(p.as_os_str()),
            Component::RootDir => norm.push(c.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                norm.pop();
            }
            Component::Normal(n) => norm.push(n),
        }
    }
    Ok(norm)
}

fn write_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status, content_type, body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn write_json(stream: &mut TcpStream, code: u16, body: &str) {
    let status = match code {
        200 => "200 OK",
        400 => "400 Bad Request",
        404 => "404 Not Found",
        _ => "500 Internal Server Error",
    };
    write_response(stream, status, "application/json; charset=utf-8", body.as_bytes());
}

fn serve_media_range(stream: &mut TcpStream, target: &Path, range_hdr: Option<&str>) {
    let mut file = match File::open(target) {
        Ok(f) => f,
        Err(_) => return write_json(stream, 404, r#"{"error":"File not found"}"#),
    };
    let size = match file.metadata() {
        Ok(m) if m.is_file() => m.len(),
        _ => return write_json(stream, 404, r#"{"error":"Not a file"}"#),
    };
    let mime = mime_for(target);

    if let Some(rh) = range_hdr.and_then(|s| s.strip_prefix("bytes=")) {
        if size > 0 {
            let spec = rh.split(',').next().unwrap_or("").trim();
            let (s_part, e_part) = spec.split_once('-').unwrap_or((spec, ""));
            let start = s_part.parse::<u64>().unwrap_or(0).min(size - 1);
            let end = e_part.parse::<u64>().unwrap_or(size - 1).min(size - 1).max(start);
            let len = end - start + 1;
            let hdr = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Type: {}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                mime, start, end, size, len
            );
            if stream.write_all(hdr.as_bytes()).is_err() {
                return;
            }
            let _ = file.seek(SeekFrom::Start(start));
            let mut rem = len;
            let mut buf = [0u8; 65536];
            while rem > 0 {
                let nread = (rem as usize).min(buf.len());
                match file.read(&mut buf[..nread]) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if stream.write_all(&buf[..n]).is_err() {
                            break;
                        }
                        rem -= n as u64;
                    }
                }
            }
            let _ = stream.flush();
            return;
        }
    }

    let hdr = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nCache-Control: max-age=120\r\nConnection: close\r\n\r\n",
        mime, size
    );
    if stream.write_all(hdr.as_bytes()).is_err() {
        return;
    }
    let mut buf = [0u8; 65536];
    loop {
        match file.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if stream.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
        }
    }
    let _ = stream.flush();
}

fn fnv1a_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

static THUMB_SLOTS: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

struct ThumbGuard;
impl ThumbGuard {
    fn acquire() -> Self {
        let mut count = THUMB_SLOTS.0.lock().unwrap();
        while *count >= 3 {
            count = THUMB_SLOTS.1.wait(count).unwrap();
        }
        *count += 1;
        Self
    }
}
impl Drop for ThumbGuard {
    fn drop(&mut self) {
        let mut count = THUMB_SLOTS.0.lock().unwrap();
        *count = count.saturating_sub(1);
        THUMB_SLOTS.1.notify_one();
    }
}

fn serve_video_thumb(stream: &mut TcpStream, target: &Path) {
    let meta = match fs::metadata(target) {
        Ok(m) if m.is_file() => m,
        _ => return write_json(stream, 404, r#"{"error":"File not found"}"#),
    };
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = fnv1a_hex(&format!("{}|{}|{}", target.to_string_lossy(), meta.len(), mtime));
    let cache_dir = std::env::temp_dir().join("playframe_thumbs");
    let _ = fs::create_dir_all(&cache_dir);
    let cache_file = cache_dir.join(format!("{}.jpg", key));

    if let Ok(bytes) = fs::read(&cache_file) {
        if !bytes.is_empty() {
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nCache-Control: public, max-age=86400\r\nConnection: close\r\n\r\n",
                bytes.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&bytes);
            let _ = stream.flush();
            return;
        }
    }

    let _guard = ThumbGuard::acquire();
    let tmp_file = cache_dir.join(format!("{}.{}.tmp.jpg", key, std::process::id()));
    let mut generated = false;
    for seek in ["0.5", "0"] {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-hide_banner", "-loglevel", "error", "-ss", seek, "-i"])
            .arg(target)
            .args([
                "-frames:v", "1",
                "-vf", "scale='min(420,iw)':-2",
                "-q:v", "5",
            ])
            .arg(&tmp_file)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(crate::platform::CREATE_NO_WINDOW);
        if let Ok(status) = cmd.status() {
            if status.success() && tmp_file.is_file() {
                if fs::metadata(&tmp_file).map(|m| m.len() > 0).unwrap_or(false) {
                    generated = true;
                    break;
                }
            }
        }
    }
    if generated {
        let _ = fs::rename(&tmp_file, &cache_file);
        if let Ok(bytes) = fs::read(&cache_file) {
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nCache-Control: public, max-age=86400\r\nConnection: close\r\n\r\n",
                bytes.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&bytes);
            let _ = stream.flush();
            return;
        }
    }
    let _ = fs::remove_file(&tmp_file);
    write_json(stream, 404, r#"{"error":"Thumbnail unavailable"}"#);
}

fn serve_transcoded(stream: &mut TcpStream, target: &Path, start_sec: f64) {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if start_sec > 0.0 {
        cmd.args(["-ss", &format!("{:.2}", start_sec)]);
    }
    cmd.arg("-i")
        .arg(target)
        .args([
            "-c:v", "libx264", "-preset", "ultrafast", "-crf", "23", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-b:a", "192k", "-ac", "2",
            "-movflags", "frag_keyframe+empty_moov+default_base_moof",
            "-f", "mp4", "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(crate::platform::CREATE_NO_WINDOW);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => {
            return write_json(stream, 500, r#"{"error":"ffmpeg not found on PATH"}"#);
        }
    };
    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n";
    if stream.write_all(hdr.as_bytes()).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return;
    }
    if let Some(mut stdout) = child.stdout.take() {
        let mut buf = [0u8; 32768];
        loop {
            match stdout.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if stream.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn serve_ytdlp_stream(stream: &mut TcpStream, url: &str) {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return write_json(stream, 400, r#"{"error":"Enter a valid http(s) URL"}"#);
    }
    let fmt = "best[vcodec^=h264][acodec!=none][ext=mp4]/best[vcodec^=avc1][acodec!=none][ext=mp4]/best[vcodec!=none][acodec!=none][ext=mp4]/best[ext=mp4]/best";
    let mut cmd = Command::new("yt-dlp");
    cmd.args(["--no-playlist", "--no-part", "--no-warnings", "-q", "-f", fmt, "-o", "-", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(crate::platform::CREATE_NO_WINDOW);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => {
            return write_json(stream, 500, r#"{"error":"yt-dlp not found on PATH"}"#);
        }
    };
    let mut stdout = match child.stdout.take() {
        Some(s) => s,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return write_json(stream, 500, r#"{"error":"Failed to open yt-dlp stdout"}"#);
        }
    };

    // Wait for the first chunk before sending HTTP 200 so failures return a clean JSON error.
    let mut buf = [0u8; 32768];
    let first_n = match stdout.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            return write_json(stream, 502, r#"{"error":"yt-dlp returned an empty stream"}"#);
        }
    };

    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n";
    if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(&buf[..first_n]).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return;
    }
    loop {
        match stdout.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if stream.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn handle_client(stream: TcpStream, state: Arc<AppState>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let target_url = parts[1];

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let t = line.trim_end();
        if t.is_empty() {
            break;
        }
        if let Some((k, v)) = t.split_once(':') {
            headers.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }

    let mut out = stream;
    if method == "OPTIONS" {
        let _ = out.write_all(b"HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n");
        return;
    }

    let (route, qs_raw) = target_url.split_once('?').unwrap_or((target_url, ""));
    let qs = parse_query(qs_raw);

    if method == "GET" {
        match route {
            "/api/health" => {
                write_json(&mut out, 200, r#"{"ok":true,"service":"PlayFrame","version":"1.0.0"}"#);
            }
            "/api/scan" => {
                let (count, ms) = perform_scan(&state);
                write_json(&mut out, 200, &format!(r#"{{"ok":true,"count":{},"scanMs":{}}}"#, count, ms));
            }
            "/api/library" => {
                let items = state.index.lock().unwrap().clone();
                let favs = state.favorites.lock().unwrap().clone();
                let scan_ms = *state.last_scan_ms.lock().unwrap();
                let roots = state.roots.lock().unwrap().clone();
                let q = qs.get("q").map(|s| s.to_lowercase()).unwrap_or_default();
                let kind_filter = qs.get("kind").map(|s| s.as_str()).unwrap_or("all");

                let (mut videos, mut audios, mut images, mut fav_cnt) = (0usize, 0usize, 0usize, 0usize);
                let mut arr = Vec::new();
                for it in &items {
                    match it.kind {
                        "video" => videos += 1,
                        "audio" => audios += 1,
                        "image" => images += 1,
                        _ => {}
                    }
                    let is_fav = favs.contains(&it.path);
                    if is_fav {
                        fav_cnt += 1;
                    }
                    if kind_filter == "fav" && !is_fav {
                        continue;
                    }
                    if kind_filter == "large" && it.size < 50 * 1024 * 1024 {
                        continue;
                    }
                    if matches!(kind_filter, "video" | "audio" | "image") && it.kind != kind_filter {
                        continue;
                    }
                    if !q.is_empty()
                        && !it.name.to_lowercase().contains(&q)
                        && !it.dir.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    arr.push(format!(
                        r#"{{"path":{},"name":{},"dir":{},"ext":{},"kind":{},"size":{},"mtime":{},"fav":{}}}"#,
                        json_escape(&it.path),
                        json_escape(&it.name),
                        json_escape(&it.dir),
                        json_escape(&it.ext),
                        json_escape(it.kind),
                        it.size,
                        it.mtime,
                        is_fav
                    ));
                }
                let roots_json: Vec<String> = roots.iter().map(|r| json_escape(r)).collect();
                let body = format!(
                    r#"{{"scanMs":{},"total":{},"counts":{{"video":{},"audio":{},"image":{},"fav":{}}},"roots":[{}],"items":[{}]}}"#,
                    scan_ms,
                    items.len(),
                    videos,
                    audios,
                    images,
                    fav_cnt,
                    roots_json.join(","),
                    arr.join(",")
                );
                write_json(&mut out, 200, &body);
            }
            "/api/stream" => {
                let raw = qs.get("path").map(|s| s.as_str()).unwrap_or("");
                match normalize_path(raw) {
                    Ok(p) => serve_media_range(&mut out, &p, headers.get("range").map(|s| s.as_str())),
                    Err(e) => write_json(&mut out, 400, &format!(r#"{{"error":{}}}"#, json_escape(&e))),
                }
            }
            "/api/thumb" => {
                let raw = qs.get("path").map(|s| s.as_str()).unwrap_or("");
                match normalize_path(raw) {
                    Ok(p) if p.is_file() => serve_video_thumb(&mut out, &p),
                    _ => write_json(&mut out, 404, r#"{"error":"File not found"}"#),
                }
            }
            "/api/transcode" => {
                let raw = qs.get("path").map(|s| s.as_str()).unwrap_or("");
                let start = qs.get("t").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                match normalize_path(raw) {
                    Ok(p) if p.is_file() => serve_transcoded(&mut out, &p, start),
                    _ => write_json(&mut out, 404, r#"{"error":"File not found"}"#),
                }
            }
            "/api/ytdlp/stream" => {
                let url = qs.get("url").map(|s| s.as_str()).unwrap_or("");
                serve_ytdlp_stream(&mut out, url);
            }
            _ => {
                let rel = if route == "/" { "index.html" } else { route.trim_start_matches('/') };
                if rel.contains("..") {
                    return write_json(&mut out, 400, r#"{"error":"Forbidden"}"#);
                }
                let fp = if let Some(asset_rel) = rel.strip_prefix("assets/") {
                    state.static_dir.parent().unwrap_or(&state.static_dir).join("assets").join(asset_rel)
                } else {
                    state.static_dir.join(rel)
                };
                if let Ok(bytes) = fs::read(&fp) {
                    write_response(&mut out, "200 OK", mime_for(&fp), &bytes);
                } else {
                    write_json(&mut out, 404, r#"{"error":"Not found"}"#);
                }
            }
        }
        return;
    }

    if method == "POST" {
        let len = headers
            .get("content-length")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0)
            .min(1024 * 1024);
        let mut buf = vec![0u8; len];
        if len > 0 {
            let _ = reader.read_exact(&mut buf);
        }
        let body = String::from_utf8_lossy(&buf);

        match route {
            "/api/fav" => {
                if let Some(p) = parse_json_str(&body, "path") {
                    let is_now_fav = {
                        let mut favs = state.favorites.lock().unwrap();
                        if favs.contains(&p) {
                            favs.remove(&p);
                            false
                        } else {
                            favs.insert(p);
                            true
                        }
                    };
                    state.save_prefs();
                    write_json(&mut out, 200, &format!(r#"{{"ok":true,"fav":{}}}"#, is_now_fav));
                } else {
                    write_json(&mut out, 400, r#"{"error":"Missing path"}"#);
                }
            }
            "/api/roots/add" => {
                if let Some(raw) = parse_json_str(&body, "path") {
                    match normalize_path(&raw) {
                        Ok(p) if p.is_dir() => {
                            let s = p.to_string_lossy().into_owned();
                            {
                                let mut roots = state.roots.lock().unwrap();
                                if !roots.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
                                    roots.push(s);
                                }
                            }
                            state.save_prefs();
                            let (count, ms) = perform_scan(&state);
                            write_json(&mut out, 200, &format!(r#"{{"ok":true,"count":{},"scanMs":{}}}"#, count, ms));
                        }
                        _ => write_json(&mut out, 400, r#"{"error":"Folder does not exist"}"#),
                    }
                } else {
                    write_json(&mut out, 400, r#"{"error":"Missing path"}"#);
                }
            }
            "/api/roots/remove" => {
                if let Some(raw) = parse_json_str(&body, "path") {
                    state.roots.lock().unwrap().retain(|x| !x.eq_ignore_ascii_case(&raw));
                    state.save_prefs();
                    let (count, ms) = perform_scan(&state);
                    write_json(&mut out, 200, &format!(r#"{{"ok":true,"count":{},"scanMs":{}}}"#, count, ms));
                } else {
                    write_json(&mut out, 400, r#"{"error":"Missing path"}"#);
                }
            }
            "/api/reveal" => {
                if let Some(raw) = parse_json_str(&body, "path") {
                    if let Ok(p) = normalize_path(&raw) {
                        let _ = reveal_path(&p);
                        return write_json(&mut out, 200, r#"{"ok":true}"#);
                    }
                }
                write_json(&mut out, 400, r#"{"error":"Invalid path"}"#);
            }
            "/api/delete" => {
                if let Some(raw) = parse_json_str(&body, "path") {
                    if let Ok(p) = normalize_path(&raw) {
                        if p.is_file() {
                            match trash_file(&p) {
                                Ok(_) => {
                                    let ps = p.to_string_lossy().to_lowercase();
                                    state.index.lock().unwrap().retain(|it| it.path.to_lowercase() != ps);
                                    return write_json(&mut out, 200, r#"{"ok":true}"#);
                                }
                                Err(e) => {
                                    return write_json(&mut out, 500, &format!(r#"{{"error":{}}}"#, json_escape(&e)));
                                }
                            }
                        }
                    }
                }
                write_json(&mut out, 400, r#"{"error":"Invalid file path"}"#);
            }
            "/api/clip" => {
                let raw = parse_json_str(&body, "path").unwrap_or_default();
                let start_s = parse_json_str(&body, "start").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                let end_s = parse_json_str(&body, "end").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                if end_s <= start_s + 0.1 {
                    return write_json(&mut out, 400, r#"{"error":"Invalid A-B clip range"}"#);
                }
                let src = match normalize_path(&raw) {
                    Ok(p) if p.is_file() => p,
                    _ => return write_json(&mut out, 404, r#"{"error":"Source video not found"}"#),
                };
                let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "clip".into());
                let ext = src.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "mp4".into());
                let out_dir = src.parent().unwrap_or_else(|| Path::new("."));
                let out_path = out_dir.join(format!("{}_clip_{:.0}-{:.0}s.{}", stem, start_s, end_s, ext));

                let mut cmd = Command::new("ffmpeg");
                cmd.args([
                    "-y", "-hide_banner", "-loglevel", "error",
                    "-ss", &format!("{:.2}", start_s),
                    "-to", &format!("{:.2}", end_s),
                    "-i",
                ])
                .arg(&src)
                .args(["-c", "copy", "-avoid_negative_ts", "1"])
                .arg(&out_path);
                #[cfg(windows)]
                cmd.creation_flags(crate::platform::CREATE_NO_WINDOW);

                match cmd.output() {
                    Ok(o) if o.status.success() => {
                        let _ = perform_scan(&state);
                        write_json(
                            &mut out,
                            200,
                            &format!(r#"{{"ok":true,"path":{}}}"#, json_escape(&out_path.to_string_lossy())),
                        );
                    }
                    Ok(o) => {
                        let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                        write_json(&mut out, 500, &format!(r#"{{"error":{}}}"#, json_escape(&err)));
                    }
                    Err(_) => write_json(&mut out, 500, r#"{"error":"ffmpeg not found on PATH"}"#),
                }
            }
            "/api/ytdlp/resolve" => {
                let url = parse_json_str(&body, "url").unwrap_or_default();
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return write_json(&mut out, 400, r#"{"error":"Enter a valid http(s) URL"}"#);
                }
                let fmt = "best[vcodec^=h264][acodec!=none][ext=mp4]/best[vcodec^=avc1][acodec!=none][ext=mp4]/best[vcodec!=none][acodec!=none][ext=mp4]/best[ext=mp4]/best";
                let mut cmd = Command::new("yt-dlp");
                cmd.args(["--no-playlist", "--no-warnings", "-f", fmt, "--get-title", &url]);
                #[cfg(windows)]
                cmd.creation_flags(crate::platform::CREATE_NO_WINDOW);
                match cmd.output() {
                    Ok(o) if o.status.success() => {
                        let title = std::str::from_utf8(&o.stdout)
                            .unwrap_or("")
                            .lines()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("Online Video");
                        let proxy_url = format!("/api/ytdlp/stream?url={}", url_encode(&url));
                        write_json(
                            &mut out,
                            200,
                            &format!(r#"{{"ok":true,"title":{},"url":{}}}"#, json_escape(title), json_escape(&proxy_url)),
                        );
                    }
                    Ok(o) => {
                        let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                        write_json(&mut out, 500, &format!(r#"{{"error":{}}}"#, json_escape(&err)));
                    }
                    Err(_) => write_json(&mut out, 500, r#"{"error":"yt-dlp not found on PATH"}"#),
                }
            }
            "/api/ytdlp/download" => {
                let url = parse_json_str(&body, "url").unwrap_or_default();
                let mode = parse_json_str(&body, "mode").unwrap_or_else(|| "video".into());
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return write_json(&mut out, 400, r#"{"error":"Enter a valid http(s) URL"}"#);
                }
                let dl_dir = user_home()
                    .map(|h| h.join("Downloads"))
                    .unwrap_or_else(|| PathBuf::from("."));
                let out_tpl = dl_dir.join("%(title).80s.%(ext)s");
                let mut cmd = Command::new("yt-dlp");
                cmd.args(["--no-playlist", "--no-warnings", "-o"]).arg(&out_tpl);
                if mode == "audio" {
                    cmd.args(["-x", "--audio-format", "mp3", "--audio-quality", "0"]);
                } else {
                    cmd.args(["-f", "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/b", "--merge-output-format", "mp4"]);
                }
                cmd.arg(&url);
                #[cfg(windows)]
                cmd.creation_flags(crate::platform::CREATE_NO_WINDOW);
                match cmd.output() {
                    Ok(o) if o.status.success() => {
                        let _ = perform_scan(&state);
                        write_json(
                            &mut out,
                            200,
                            &format!(r#"{{"ok":true,"dir":{}}}"#, json_escape(&dl_dir.to_string_lossy())),
                        );
                    }
                    Ok(o) => {
                        let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                        write_json(&mut out, 500, &format!(r#"{{"error":{}}}"#, json_escape(&err)));
                    }
                    Err(_) => write_json(&mut out, 500, r#"{"error":"yt-dlp not found on PATH"}"#),
                }
            }
            _ => write_json(&mut out, 404, r#"{"error":"Unknown endpoint"}"#),
        }
        return;
    }

    write_json(&mut out, 405, r#"{"error":"Method not allowed"}"#);
}
