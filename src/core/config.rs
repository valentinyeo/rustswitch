use std::fs;
use std::path::Path;

pub const DEFAULT_CLUSTER_THRESHOLD: usize = 3;
pub const DEFAULT_MAX_VISIBLE_ROWS: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppConfig {
    pub cluster_threshold: usize,
    pub max_visible_rows: usize,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            cluster_threshold: DEFAULT_CLUSTER_THRESHOLD,
            max_visible_rows: DEFAULT_MAX_VISIBLE_ROWS,
        }
    }
}

impl AppConfig {
    pub fn parse_ini(raw: &str) -> Self {
        let mut cfg = Self::default();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim();
                match key.as_str() {
                    "cluster_threshold" => {
                        if let Ok(n) = val.parse::<usize>() {
                            cfg.cluster_threshold = n.clamp(1, 50);
                        }
                    }
                    "max_visible_rows" => {
                        if let Ok(n) = val.parse::<usize>() {
                            cfg.max_visible_rows = n.clamp(3, 40);
                        }
                    }
                    _ => {}
                }
            }
        }
        cfg
    }

    pub fn load_file(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|s| Self::parse_ini(&s))
            .unwrap_or_default()
    }
}
