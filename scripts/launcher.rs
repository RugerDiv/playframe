#![windows_subsystem = "windows"]

use std::env;
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SERVER_EXE: &str = r"C:\Users\Ruger\Downloads\playframe\target\release\playframe.exe";
const SERVER_DIR: &str = r"C:\Users\Ruger\Downloads\playframe";
const ADDR: &str = "127.0.0.1:8788";

fn is_listening() -> bool {
    let addr: SocketAddr = ADDR.parse().unwrap();
    TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok()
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

fn find_app_browser() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn main() {
    if !is_listening() && Path::new(SERVER_EXE).is_file() {
        let _ = Command::new(SERVER_EXE)
            .current_dir(SERVER_DIR)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        for _ in 0..40 {
            if is_listening() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }

    let url = match env::args().nth(1) {
        Some(p) if !p.is_empty() => format!("http://{}/?open={}", ADDR, url_encode(&p)),
        _ => format!("http://{}", ADDR),
    };

    if let Some(browser) = find_app_browser() {
        let mut cmd = Command::new(browser);
        cmd.arg(format!("--app={}", url))
            .arg("--window-size=1280,820")
            .arg("--disable-features=Translate");
        if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
            let profile = PathBuf::from(local_app_data).join("PlayFrame").join("window");
            cmd.arg(format!("--user-data-dir={}", profile.display()));
        }
        if cmd.spawn().is_ok() {
            return;
        }
    }

    let _ = Command::new("cmd")
        .args(["/C", "start", "", &url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
