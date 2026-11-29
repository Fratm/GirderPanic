//! Local persistence: leaderboard and user-made levels.
//!
//! Linux:   $XDG_DATA_HOME/girder-panic  (default ~/.local/share/girder-panic)
//! macOS:   ~/Library/Application Support/girder-panic
//! Windows: %APPDATA%\girder-panic
//! Override with the GIRDER_PANIC_DIR environment variable.

use crate::level::Level;
use std::fs;
use std::path::PathBuf;

pub const MAX_SCORES: usize = 10;

#[derive(Clone, Debug)]
pub struct ScoreEntry {
    pub name: String,
    pub score: u32,
    pub stage: u32,
}

pub struct Store {
    pub dir: PathBuf,
    pub scores: Vec<ScoreEntry>,
}

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("GIRDER_PANIC_DIR") {
        return PathBuf::from(d);
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    let base = if cfg!(target_os = "windows") {
        std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(&home))
    } else if cfg!(target_os = "macos") {
        PathBuf::from(&home).join("Library/Application Support")
    } else {
        std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(&home).join(".local/share"))
    };
    base.join("girder-panic")
}

fn default_scores() -> Vec<ScoreEntry> {
    let names = ["BLT", "RVT", "PXL", "MAC", "HAT", "OIL", "GDR", "LAD", "HMR", "JMP"];
    names
        .iter()
        .enumerate()
        .map(|(i, n)| ScoreEntry {
            name: n.to_string(),
            score: 20000 - i as u32 * 2000,
            stage: (5 - i as u32 / 2).max(1),
        })
        .collect()
}

impl Store {
    pub fn open() -> Store {
        let dir = data_dir();
        let _ = fs::create_dir_all(dir.join("levels"));
        let mut s = Store {
            dir,
            scores: vec![],
        };
        s.load_scores();
        s
    }

    fn scores_path(&self) -> PathBuf {
        self.dir.join("scores.txt")
    }

    fn load_scores(&mut self) {
        self.scores = match fs::read_to_string(self.scores_path()) {
            Ok(text) => text
                .lines()
                .filter_map(|l| {
                    let t: Vec<&str> = l.split_whitespace().collect();
                    if t.len() < 3 {
                        return None;
                    }
                    Some(ScoreEntry {
                        name: t[0].chars().take(3).collect(),
                        score: t[1].parse().ok()?,
                        stage: t[2].parse().ok()?,
                    })
                })
                .collect(),
            Err(_) => default_scores(),
        };
        self.scores.sort_by(|a, b| b.score.cmp(&a.score));
        self.scores.truncate(MAX_SCORES);
    }

    pub fn save_scores(&self) {
        let text: String = self
            .scores
            .iter()
            .map(|e| format!("{} {} {}\n", e.name, e.score, e.stage))
            .collect();
        let _ = fs::write(self.scores_path(), text);
    }

    pub fn high(&self) -> u32 {
        self.scores.first().map(|e| e.score).unwrap_or(0)
    }

    pub fn qualifies(&self, score: u32) -> bool {
        score > 0 && (self.scores.len() < MAX_SCORES || score > self.scores.last().unwrap().score)
    }

    /// Insert and return the rank (0-based).
    pub fn insert(&mut self, name: &str, score: u32, stage: u32) -> usize {
        let e = ScoreEntry {
            name: name.to_string(),
            score,
            stage,
        };
        let pos = self.scores.iter().position(|s| score > s.score).unwrap_or(self.scores.len());
        self.scores.insert(pos, e);
        self.scores.truncate(MAX_SCORES);
        self.save_scores();
        pos
    }

    pub fn levels_dir(&self) -> PathBuf {
        self.dir.join("levels")
    }

    /// User-made levels, sorted by file name.
    pub fn custom_levels(&self) -> Vec<(PathBuf, Level)> {
        let mut v: Vec<(PathBuf, Level)> = vec![];
        if let Ok(rd) = fs::read_dir(self.levels_dir()) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("lvl") {
                    if let Ok(text) = fs::read_to_string(&p) {
                        if let Ok(l) = Level::parse(&text) {
                            v.push((p, l));
                        }
                    }
                }
            }
        }
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }

    pub fn save_level(&self, l: &Level) -> Result<PathBuf, String> {
        let slug: String = l
            .name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let slug = slug.trim_matches('_').to_string();
        let slug = if slug.is_empty() { "untitled".to_string() } else { slug };
        let path = self.levels_dir().join(format!("{}.lvl", slug));
        fs::create_dir_all(self.levels_dir()).map_err(|e| e.to_string())?;
        fs::write(&path, l.to_text()).map_err(|e| e.to_string())?;
        Ok(path)
    }

    pub fn delete_level(&self, path: &PathBuf) -> bool {
        fs::remove_file(path).is_ok()
    }
}
