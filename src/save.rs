//! Local save file (plain text, offline). Stores player name, chosen color
//! and the best score of every game.

use std::fs;
use std::path::Path;

#[derive(Clone)]
pub struct SaveData {
    pub name: String,
    pub color_idx: usize,
    /// best[0]=snake, best[1]=agar, best[2]=paper, best[3]=shooter
    pub best: [u32; 4],
    pub plays: u32,
    /// transient dirty flag (not persisted as-is)
    pub save_needed: bool,
}

impl Default for SaveData {
    fn default() -> SaveData {
        SaveData {
            name: "PLAYER1".to_string(),
            color_idx: 4,
            best: [0, 0, 0, 0],
            plays: 0,
            save_needed: false,
        }
    }
}

impl SaveData {
    pub fn file_path(dir: &str) -> String {
        if dir.is_empty() {
            "ioarena_save.txt".to_string()
        } else {
            let p = Path::new(dir).join("ioarena_save.txt");
            p.to_string_lossy().into_owned()
        }
    }

    pub fn load(dir: &str) -> SaveData {
        let mut s = SaveData::default();
        let path = Self::file_path(dir);
        if let Ok(text) = fs::read_to_string(&path) {
            for line in text.lines() {
                let mut it = line.splitn(2, '=');
                let key = match it.next() {
                    Some(k) => k.trim(),
                    None => continue,
                };
                let val = match it.next() {
                    Some(v) => v.trim(),
                    None => continue,
                };
                match key {
                    "name" => {
                        if !val.is_empty() && val.chars().count() <= 16 {
                            s.name = val.to_string();
                        }
                    }
                    "color" => {
                        if let Ok(n) = val.parse::<usize>() {
                            s.color_idx = n % 8;
                        }
                    }
                    "best0" => s.best[0] = val.parse::<u32>().unwrap_or(0),
                    "best1" => s.best[1] = val.parse::<u32>().unwrap_or(0),
                    "best2" => s.best[2] = val.parse::<u32>().unwrap_or(0),
                    "best3" => s.best[3] = val.parse::<u32>().unwrap_or(0),
                    "plays" => s.plays = val.parse::<u32>().unwrap_or(0),
                    _ => {}
                }
            }
        }
        s
    }

    pub fn save(&self, dir: &str) {
        let path = Self::file_path(dir);
        let _ = fs::write(
            &path,
            format!(
                "name={}\ncolor={}\nbest0={}\nbest1={}\nbest2={}\nbest3={}\nplays={}\n",
                self.name, self.color_idx, self.best[0], self.best[1], self.best[2], self.best[3],
                self.plays
            ),
        );
    }
}
