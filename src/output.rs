//! Terminal output formatting utilities (colors, tables).

use std::io::IsTerminal;

/// Format a duration in milliseconds to a human-readable string.
pub fn format_duration(ms: u64) -> String {
    if ms >= 60_000 {
        format!("{}m{:.0}s", ms / 60_000, (ms % 60_000) as f64 / 1_000.0)
    } else if ms >= 1_000 {
        format!("{:.1}s", ms as f64 / 1_000.0)
    } else {
        format!("{}ms", ms)
    }
}

// ---------------------------------------------------------------------------
// Terminal styling
// ---------------------------------------------------------------------------

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const RED: &str = "\x1b[31m";
const BOLD_GREEN: &str = "\x1b[1;32m";

/// Conditional ANSI styling. When disabled, all methods return the input unchanged.
pub struct Style {
    enabled: bool,
}

impl Style {
    /// Create a Style that respects config and TTY detection.
    pub fn new(colors_config: bool) -> Self {
        Self {
            enabled: colors_config && std::io::stdout().is_terminal(),
        }
    }

    /// Create a Style that never applies colors (for tests).
    pub fn plain() -> Self {
        Self { enabled: false }
    }

    /// Create a Style that always applies colors (for tests).
    #[cfg(test)]
    pub fn colored() -> Self {
        Self { enabled: true }
    }

    pub fn bold(&self, s: &str) -> String {
        if self.enabled {
            format!("{BOLD}{s}{RESET}")
        } else {
            s.to_string()
        }
    }

    pub fn dim(&self, s: &str) -> String {
        if self.enabled {
            format!("{DIM}{s}{RESET}")
        } else {
            s.to_string()
        }
    }

    pub fn green(&self, s: &str) -> String {
        if self.enabled {
            format!("{GREEN}{s}{RESET}")
        } else {
            s.to_string()
        }
    }

    pub fn bold_green(&self, s: &str) -> String {
        if self.enabled {
            format!("{BOLD_GREEN}{s}{RESET}")
        } else {
            s.to_string()
        }
    }

    /// Color a savings percentage: ≥70% green, ≥40% yellow, <40% red.
    pub fn pct_color(&self, pct: f64, formatted: &str) -> String {
        if !self.enabled {
            return formatted.to_string();
        }
        let code = if pct >= 70.0 {
            GREEN
        } else if pct >= 40.0 {
            YELLOW
        } else {
            RED
        };
        format!("{code}{formatted}{RESET}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(500), "500ms");
        assert_eq!(format_duration(1500), "1.5s");
        assert_eq!(format_duration(90_000), "1m30s");
    }

    #[test]
    fn test_style_plain_noop() {
        let s = Style::plain();
        assert_eq!(s.bold("hello"), "hello");
        assert_eq!(s.dim("hello"), "hello");
        assert_eq!(s.green("hello"), "hello");
        assert_eq!(s.bold_green("hello"), "hello");
        assert_eq!(s.pct_color(85.0, "85.0%"), "85.0%");
    }

    #[test]
    fn test_style_enabled_bold() {
        let s = Style::colored();
        let result = s.bold("test");
        assert!(result.contains("\x1b[1m"));
        assert!(result.contains("test"));
        assert!(result.contains("\x1b[0m"));
    }

    #[test]
    fn test_style_enabled_green() {
        let s = Style::colored();
        let result = s.green("ok");
        assert!(result.contains("\x1b[32m"));
        assert!(result.contains("\x1b[0m"));
    }

    #[test]
    fn test_style_pct_color_high() {
        let s = Style::colored();
        let result = s.pct_color(85.0, "85.0%");
        // ≥70% → green
        assert!(result.contains("\x1b[32m"));
    }

    #[test]
    fn test_style_pct_color_medium() {
        let s = Style::colored();
        let result = s.pct_color(50.0, "50.0%");
        // ≥40% → yellow
        assert!(result.contains("\x1b[33m"));
    }

    #[test]
    fn test_style_pct_color_low() {
        let s = Style::colored();
        let result = s.pct_color(20.0, "20.0%");
        // <40% → red
        assert!(result.contains("\x1b[31m"));
    }
}
