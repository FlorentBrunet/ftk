use regex::Regex;
use std::sync::LazyLock;

static ANSI_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]*[a-zA-Z]").unwrap());

/// Remove ANSI escape codes and normalize line endings.
/// Handles \r\n (Windows) and lone \r (Flutter compact reporter overwrites).
pub fn strip_ansi(input: &str) -> String {
    let stripped = ANSI_RE.replace_all(input, "").into_owned();
    // Normalize: \r\n → \n first (avoid doubling), then lone \r → \n
    stripped.replace("\r\n", "\n").replace('\r', "\n")
}

/// Remove lines that look like progress indicators (spinners, \r overwrites).
pub fn strip_progress_lines(input: &str) -> String {
    input
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            // Skip empty lines and pure spinner/progress lines
            !trimmed.is_empty()
                && !trimmed.starts_with("⠋")
                && !trimmed.starts_with("⠙")
                && !trimmed.starts_with("⠹")
                && !trimmed.starts_with("⠸")
                && !trimmed.starts_with("⠼")
                && !trimmed.starts_with("⠴")
                && !trimmed.starts_with("⠦")
                && !trimmed.starts_with("⠧")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Collapse consecutive blank lines into a single blank line.
pub fn collapse_blanks(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut prev_blank = false;
    for line in input.lines() {
        if line.trim().is_empty() {
            prev_blank = true;
        } else {
            if prev_blank && !result.is_empty() {
                result.push('\n');
            }
            result.push_str(line);
            result.push('\n');
            prev_blank = false;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_ansi() {
        assert_eq!(strip_ansi("\x1b[31mhello\x1b[0m"), "hello");
        assert_eq!(strip_ansi("no escapes"), "no escapes");
    }

    #[test]
    fn test_strip_ansi_normalizes_cr() {
        // Lone \r (Flutter compact reporter overwrites)
        assert_eq!(strip_ansi("line1\rline2\rline3"), "line1\nline2\nline3");
        // \r\n (Windows line endings) → single \n
        assert_eq!(strip_ansi("line1\r\nline2\r\n"), "line1\nline2\n");
        // Mixed
        assert_eq!(strip_ansi("a\r\nb\rc"), "a\nb\nc");
        // ANSI + \r combined
        assert_eq!(
            strip_ansi("\x1b[32m00:05 +5:\x1b[0m ok\r\x1b[32m00:05 +6:\x1b[0m ok2"),
            "00:05 +5: ok\n00:05 +6: ok2"
        );
    }

    #[test]
    fn test_strip_progress_lines() {
        let input = "⠋ Loading...\nActual content\n⠙ Still loading...\nMore content";
        let result = strip_progress_lines(input);
        assert_eq!(result, "Actual content\nMore content");
    }

    #[test]
    fn test_collapse_blanks() {
        let input = "a\n\n\n\nb\n\nc\n";
        let result = collapse_blanks(input);
        assert_eq!(result, "a\n\nb\n\nc\n");
    }
}
