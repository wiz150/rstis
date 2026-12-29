//! High score persistence: `$XDG_CONFIG_HOME/rustris/highscore.toml`
//! (fallback `~/.config/rustris/highscore.toml`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
struct HighScoreFile {
    score: u32,
}

/// Config file path, honoring XDG_CONFIG_HOME with a ~/.config fallback.
pub fn default_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("rustris").join("highscore.toml")
}

/// Reads the stored score, or `None` when missing or unreadable.
pub fn load_high_score(path: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(path).ok()?;
    toml::from_str::<HighScoreFile>(&text)
        .ok()
        .map(|file| file.score)
}

/// Writes the score, creating the config directory when needed.
pub fn save_high_score(path: &Path, score: u32) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = toml::to_string(&HighScoreFile { score }).map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let path = std::env::temp_dir().join(format!("rustris-test-{}.toml", std::process::id()));
        save_high_score(&path, 1234).expect("write");
        assert_eq!(load_high_score(&path), Some(1234));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn missing_file_is_none() {
        assert_eq!(
            load_high_score(Path::new("/nonexistent/rustris/highscore.toml")),
            None
        );
    }

    #[test]
    fn respects_xdg_config_home() {
        let previous = std::env::var_os("XDG_CONFIG_HOME");
        std::env::set_var("XDG_CONFIG_HOME", "/tmp/rustris-xdg");
        assert_eq!(
            default_path(),
            PathBuf::from("/tmp/rustris-xdg/rustris/highscore.toml")
        );
        match previous {
            Some(value) => std::env::set_var("XDG_CONFIG_HOME", value),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }
    }
}
