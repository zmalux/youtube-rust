//! Preferências e posição da janela, gravadas em JSON na pasta de dados do app.

use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub width: u32,
    pub height: u32,
    pub position: Option<(i32, i32)>,
    pub maximized: bool,
    pub close_to_tray: bool,
    pub always_on_top: bool,
    /// Mostra no Discord o vídeo que está tocando.
    pub discord: bool,
    /// Application ID do Discord de quem usa este PC. Nunca vai para o log.
    pub discord_app_id: String,
    /// Tempo escondido e sem tocar até descarregar a página; 0 desliga.
    pub hibernate_seconds: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 800,
            position: None,
            maximized: false,
            close_to_tray: true,
            always_on_top: false,
            discord: false,
            discord_app_id: String::new(),
            hibernate_seconds: 300,
        }
    }
}

impl Config {
    /// Um arquivo ausente ou corrompido não impede o app de abrir.
    pub fn load(path: &Path) -> Self {
        let config: Self = fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            width: config.width.clamp(480, 16_384),
            height: config.height.clamp(360, 16_384),
            ..config
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_recovery() {
        let dir = std::env::temp_dir().join(format!("youtube-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        assert_eq!(Config::load(&path), Config::default());

        let config = Config {
            width: 900,
            position: Some((-1200, 40)),
            close_to_tray: false,
            ..Config::default()
        };
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path), config);

        fs::write(&path, "{quebrado").unwrap();
        assert_eq!(Config::load(&path), Config::default());
        fs::write(&path, r#"{"width":1}"#).unwrap();
        assert_eq!(Config::load(&path).width, 480);
        fs::remove_dir_all(dir).unwrap();
    }
}
