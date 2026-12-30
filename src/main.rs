mod http;
mod platform;
mod scanner;
mod state;

use std::env;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use crate::http::handle_client;
use crate::scanner::perform_scan;
use crate::state::AppState;

fn locate_base_dir() -> PathBuf {
    if let Ok(cwd) = env::current_dir() {
        if cwd.join("static").join("index.html").exists() {
            return cwd;
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("static").join("index.html").exists() {
                return dir.to_path_buf();
            }
            if let Some(root) = dir.parent().and_then(|d| d.parent()) {
                if root.join("static").join("index.html").exists() {
                    return root.to_path_buf();
                }
            }
        }
    }
    if let Some(xdg_data) = env::var_os("XDG_DATA_HOME") {
        let p = PathBuf::from(xdg_data).join("playframe");
        if p.join("static").join("index.html").exists() {
            return p;
        }
    }
    if let Some(home) = env::var_os("HOME") {
        let p = PathBuf::from(home).join(".local").join("share").join("playframe");
        if p.join("static").join("index.html").exists() {
            return p;
        }
    }
    PathBuf::from(".")
}

fn main() {
    let base = locate_base_dir();
    let static_dir = base.join("static");
    let state_file = base.join("playframe_state.txt");
    let port = env::var("PLAYFRAME_PORT").unwrap_or_else(|_| "8788".into());
    let addr = format!("127.0.0.1:{}", port);

    let state = Arc::new(AppState::new(static_dir, state_file));
    let (count, ms) = perform_scan(&state);
    println!("PlayFrame indexed {} files in {} ms", count, ms);
    println!("Listening at http://{}", addr);

    let listener = TcpListener::bind(&addr).expect("failed to bind address");
    for stream in listener.incoming().flatten() {
        let st = Arc::clone(&state);
        thread::spawn(move || handle_client(stream, st));
    }
}
