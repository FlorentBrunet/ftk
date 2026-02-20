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
#[serde(default)]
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
#[serde(default)]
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

/// Default config TOML template with comments explaining each option.
pub fn default_config_toml() -> &'static str {
    "\
# FTK Configuration

[tracking]
# Enable/disable token savings tracking (default: true)
enabled = true
# Number of days to keep in history for `ftk gain` (default: 90)
history_days = 90

[display]
# Enable colored output (default: true)
colors = true
# Maximum display width in characters (default: 120)
max_width = 120
"
}

/// Load config from the standard location, falling back to defaults.
pub fn load() -> Config {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| load_from_str(&s).ok())
        .unwrap_or_default()
}

/// Parse a config from a TOML string. Missing fields use defaults.
pub fn load_from_str(s: &str) -> Result<Config> {
    let cfg: Config = toml::from_str(s)?;
    Ok(cfg)
}

/// Path to the config file.
pub(crate) fn config_path() -> Option<PathBuf> {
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
            std::fs::write(&path, default_config_toml())?;
            println!("Created config: {}", path.display());
        }
    } else {
        let cfg = load();
        println!("FTK Configuration");
        println!("═══════════════════════════════");
        println!("  tracking.enabled     = {}", cfg.tracking.enabled);
        println!("  tracking.history_days = {}", cfg.tracking.history_days);
        println!("  display.colors       = {}", cfg.display.colors);
        println!("  display.max_width    = {}", cfg.display.max_width);
        match config_path() {
            Some(p) if p.exists() => println!("  config file: {}", p.display()),
            Some(p) => println!("  config file: {} (not found, using defaults)", p.display()),
            None => println!("  config file: (unable to determine path)"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tracking_defaults() {
        let t = TrackingConfig::default();
        assert!(t.enabled);
        assert_eq!(t.history_days, 90);
    }

    #[test]
    fn test_display_defaults() {
        let d = DisplayConfig::default();
        assert!(d.colors);
        assert_eq!(d.max_width, 120);
    }

    #[test]
    fn test_default_values() {
        let cfg = Config::default();
        assert!(cfg.tracking.enabled);
        assert_eq!(cfg.tracking.history_days, 90);
        assert!(cfg.display.colors);
        assert_eq!(cfg.display.max_width, 120);
    }

    #[test]
    fn test_load_from_str_full() {
        let toml = r#"
[tracking]
enabled = false
history_days = 30

[display]
colors = false
max_width = 80
"#;
        let cfg = load_from_str(toml).unwrap();
        assert!(!cfg.tracking.enabled);
        assert_eq!(cfg.tracking.history_days, 30);
        assert!(!cfg.display.colors);
        assert_eq!(cfg.display.max_width, 80);
    }

    #[test]
    fn test_load_from_str_partial() {
        let toml = r#"
[tracking]
history_days = 60
"#;
        let cfg = load_from_str(toml).unwrap();
        // tracking.enabled uses default (true) since not specified
        assert!(cfg.tracking.enabled);
        assert_eq!(cfg.tracking.history_days, 60);
        // display section entirely missing → all defaults
        assert!(cfg.display.colors);
        assert_eq!(cfg.display.max_width, 120);
    }

    #[test]
    fn test_load_from_str_empty() {
        let cfg = load_from_str("").unwrap();
        assert!(cfg.tracking.enabled);
        assert_eq!(cfg.tracking.history_days, 90);
        assert!(cfg.display.colors);
        assert_eq!(cfg.display.max_width, 120);
    }

    #[test]
    fn test_load_from_str_unknown_keys() {
        let toml = r#"
[tracking]
enabled = true
unknown_key = "ignored"

[unknown_section]
foo = "bar"
"#;
        // Should not error — unknown keys are silently ignored
        let result = load_from_str(toml);
        assert!(result.is_ok());
    }

    #[test]
    fn test_default_toml_roundtrip() {
        let cfg = load_from_str(default_config_toml()).unwrap();
        assert!(cfg.tracking.enabled);
        assert_eq!(cfg.tracking.history_days, 90);
        assert!(cfg.display.colors);
        assert_eq!(cfg.display.max_width, 120);
    }

    #[test]
    fn test_default_toml_has_comments() {
        let toml = default_config_toml();
        assert!(toml.lines().any(|l| l.starts_with('#')));
        assert!(toml.contains("[tracking]"));
        assert!(toml.contains("[display]"));
    }

    #[test]
    fn test_config_path_not_none() {
        // On macOS/Linux, dirs::config_dir() should return Some
        assert!(config_path().is_some());
    }
}
