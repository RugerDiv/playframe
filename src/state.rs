use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::scanner::{default_roots, MediaItem};

pub struct AppState {
    pub static_dir: PathBuf,
    pub state_file: PathBuf,
    pub index: Mutex<Vec<MediaItem>>,
    pub last_scan_ms: Mutex<u128>,
    pub roots: Mutex<Vec<String>>,
    pub favorites: Mutex<HashSet<String>>,
    pub state_lock: Mutex<()>,
}

impl AppState {
    pub fn new(static_dir: PathBuf, state_file: PathBuf) -> Self {
        let s = Self {
            static_dir,
            state_file,
            index: Mutex::new(Vec::new()),
            last_scan_ms: Mutex::new(0),
            roots: Mutex::new(default_roots()),
            favorites: Mutex::new(HashSet::new()),
            state_lock: Mutex::new(()),
        };
        s.load_prefs();
        s
    }

    pub fn load_prefs(&self) {
        let raw = match fs::read_to_string(&self.state_file) {
            Ok(s) => s,
            Err(_) => return,
        };
        let mut favs = HashSet::new();
        let mut roots = Vec::new();
        let mut section = "";
        for line in raw.lines() {
            let t = line.trim();
            match t {
                "[favorites]" => section = "fav",
                "[roots]" => section = "roots",
                "" => {}
                _ if section == "fav" => {
                    favs.insert(t.to_string());
                }
                _ if section == "roots" && Path::new(t).is_dir() => {
                    roots.push(t.to_string());
                }
                _ => {}
            }
        }
        if !favs.is_empty() {
            *self.favorites.lock().unwrap() = favs;
        }
        if !roots.is_empty() {
            *self.roots.lock().unwrap() = roots;
        }
    }

    pub fn save_prefs(&self) {
        let _guard = self.state_lock.lock().unwrap();
        let mut out = String::from("[roots]\n");
        for r in self.roots.lock().unwrap().iter() {
            out.push_str(r);
            out.push('\n');
        }
        out.push_str("[favorites]\n");
        for f in self.favorites.lock().unwrap().iter() {
            out.push_str(f);
            out.push('\n');
        }
        let _ = fs::write(&self.state_file, out);
    }
}
