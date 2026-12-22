use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Instant, UNIX_EPOCH};

use crate::platform::user_home;
use crate::state::AppState;

#[derive(Clone)]
pub struct MediaItem {
    pub path: String,
    pub name: String,
    pub dir: String,
    pub ext: String,
    pub kind: &'static str, // "video" | "audio" | "image"
    pub size: u64,
    pub mtime: u64,
}

pub fn default_roots() -> Vec<String> {
    let subdirs = ["Videos", "Downloads", "Pictures", "Music", "Desktop"];
    let mut out = Vec::new();
    if let Some(home) = user_home() {
        for sub in subdirs {
            let p = home.join(sub);
            if p.is_dir() {
                out.push(p.to_string_lossy().into_owned());
            }
        }
    }
    out
}

pub fn classify_media(ext: &str) -> Option<&'static str> {
    match ext {
        "mp4" | "webm" | "mov" | "mkv" | "avi" | "m4v" | "flv" | "wmv" | "mpg" | "mpeg" | "ts"
        | "3gp" | "ogv" => Some("video"),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" | "wma" | "aiff" | "alac" => {
            Some("audio")
        }
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "avif" | "ico" | "tiff"
        | "tif" => Some("image"),
        _ => None,
    }
}

pub fn ext_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn should_skip_dir(name_lower: &str) -> bool {
    matches!(
        name_lower,
        "node_modules"
            | ".git"
            | "__pycache__"
            | "target"
            | "target-ramtest"
            | "winsxs"
            | "$recycle.bin"
            | "system volume information"
            | ".venv"
            | "venv"
            | "frames"
            | "dist"
            | "build"
            | ".gradle"
            | "appdata"
    )
}

fn make_item(path: &Path, meta: &fs::Metadata, kind: &'static str, ext: String) -> MediaItem {
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    MediaItem {
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        dir: path
            .parent()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default(),
        ext,
        kind,
        size: meta.len(),
        mtime,
    }
}

fn scan_subtree(root: &Path) -> Vec<MediaItem> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for entry in rd.flatten() {
            let ft = match entry.file_type() {
                Ok(f) => f,
                Err(_) => continue,
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            if ft.is_dir() {
                let lower = entry.file_name().to_string_lossy().to_lowercase();
                if !should_skip_dir(&lower) {
                    stack.push(p);
                }
            } else {
                let ext = ext_of(&p);
                if let Some(kind) = classify_media(&ext) {
                    if let Ok(meta) = entry.metadata() {
                        // Filter out tiny icon/stub images
                        if kind == "image" && meta.len() < 4096 {
                            continue;
                        }
                        found.push(make_item(&p, &meta, kind, ext));
                    }
                }
            }
        }
    }
    found
}

/// Multi-threaded parallel library scan across all configured roots.
pub fn perform_scan(state: &AppState) -> (usize, u128) {
    let t0 = Instant::now();
    let roots: Vec<String> = state.roots.lock().unwrap().clone();
    let mut work_dirs: Vec<PathBuf> = Vec::new();
    let mut root_files: Vec<MediaItem> = Vec::new();

    for r in &roots {
        let rp = Path::new(r);
        if let Ok(rd) = fs::read_dir(rp) {
            for e in rd.flatten() {
                if let Ok(ft) = e.file_type() {
                    if ft.is_symlink() {
                        continue;
                    }
                    let p = e.path();
                    if ft.is_dir() {
                        let lower = e.file_name().to_string_lossy().to_lowercase();
                        if !should_skip_dir(&lower) {
                            work_dirs.push(p);
                        }
                    } else {
                        let ext = ext_of(&p);
                        if let Some(kind) = classify_media(&ext) {
                            if let Ok(meta) = e.metadata() {
                                root_files.push(make_item(&p, &meta, kind, ext));
                            }
                        }
                    }
                }
            }
        }
    }

    let chunks: Vec<Vec<MediaItem>> = thread::scope(|s| {
        let handles: Vec<_> = work_dirs
            .iter()
            .map(|d| s.spawn(move || scan_subtree(d)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });

    let mut seen = HashSet::new();
    let mut all = Vec::new();
    for it in root_files.into_iter().chain(chunks.into_iter().flatten()) {
        if seen.insert(it.path.to_lowercase()) {
            all.push(it);
        }
    }
    all.sort_by(|a, b| b.mtime.cmp(&a.mtime));

    let count = all.len();
    let elapsed = t0.elapsed().as_millis();
    *state.index.lock().unwrap() = all;
    *state.last_scan_ms.lock().unwrap() = elapsed;
    (count, elapsed)
}
