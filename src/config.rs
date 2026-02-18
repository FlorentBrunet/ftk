use anyhow::Result;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub tracking: TrackingConfig,
    #[serde(default)]
    pub display: DisplayConfig,
}

#[derive(Debug, Deserialize)]
pub struct TrackingConfig {
    pub enabled: bool,
    pub history_days: u32,
}

impl Default for TrackingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            history_days: 90,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct DisplayConfig {
    pub colors: bool,
    pub max_width: usize,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            colors: true,
            max_width: 120,
        }
    }
}

/// Load config from the standard location, falling back to defaults.
pub fn load() -> Config {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("ftk").join("config.toml"))
}

/// Handle the `ftk config` subcommand.
pub fn run_cmd(args: &[String]) -> Result<()> {
    if args.iter().any(|a| a == "--create") {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ftk");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("config.toml");
        if path.exists() {
            println!("Config already exists: {}", path.display());
        } else {
            std::fs::write(
                &path,
                "[tracking]\nenabled = true\nhistory_days = 90\n\n[display]\ncolors = true\nmax_width = 120\n",
            )?;
            println!("Created config: {}", path.display());
        }
    } else {
        let cfg = load();
        println!("FTK Configuration:");
        println!("  tracking.enabled = {}", cfg.tracking.enabled);
        println!("  tracking.history_days = {}", cfg.tracking.history_days);
        println!("  display.colors = {}", cfg.display.colors);
        println!("  display.max_width = {}", cfg.display.max_width);
        if let Some(p) = config_path() {
            println!("  config path = {}", p.display());
        }
    }
    Ok(())
}
