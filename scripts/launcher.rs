#![windows_subsystem = "windows"]

use std::env;
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::Path;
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

    let _ = Command::new("cmd")
        .args(["/C", "start", "", &url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
