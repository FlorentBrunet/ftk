use std::sync::LazyLock;

use regex::Regex;

use super::common;
use super::FilterResult;

/// Max error lines to include when version solving fails.
const MAX_ERROR_LINES: usize = 10;

/// Regex matching "N packages have newer versions..." availability warning.
static OUTDATED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+)\s+packages?\s+have\s+newer\s+versions?").unwrap());

/// Parsed result from `flutter pub` / `dart pub` output.
struct PubResult {
    added: usize,
    upgraded: usize,
    downgraded: usize,
    removed: usize,
    overridden: usize,
    outdated: usize,
    got_deps: bool,
    has_markers: bool,
}

/// Compress `flutter pub` or `dart pub` output.
pub(super) fn compress_pub_output(
    stdout: &str,
    stderr: &str,
    exit_code: i32,
    command_prefix: &str,
) -> FilterResult {
    let input_len = stdout.len() + stderr.len();

    if stdout.trim().is_empty() && stderr.trim().is_empty() {
        return FilterResult {
            output: String::new(),
            input_tokens: input_len,
            output_tokens: 0,
            success: exit_code == 0,
        };
    }

    let cleaned = common::strip_ansi(stdout);
    let result = parse_pub_result(&cleaned);

    // No pub markers found: passthrough
    if !result.has_markers {
        let output = format!("{}{}", stdout, stderr);
        return FilterResult {
            output_tokens: output.len(),
            output,
            input_tokens: input_len,
            success: exit_code == 0,
        };
    }

    let mut output = format_pub_summary(&result, command_prefix, exit_code);

    // On failure, include error lines from stdout (version solving messages)
    if exit_code != 0 && !result.got_deps {
        let error_lines: Vec<&str> = cleaned
            .lines()
            .filter(|line| {
                let trimmed = line.trim();
                !trimmed.is_empty()
                    && !trimmed.starts_with("Resolving dependencies")
                    && !trimmed.starts_with("+ ")
                    && !trimmed.starts_with("> ")
                    && !trimmed.starts_with("< ")
                    && !trimmed.starts_with("- ")
                    && !trimmed.starts_with("! ")
                    && !trimmed.starts_with("Changed ")
                    && !trimmed.starts_with("Got dependencies")
                    && !trimmed.starts_with("No dependencies changed")
            })
            .take(MAX_ERROR_LINES)
            .collect();
        for line in error_lines {
            output.push_str(line.trim());
            output.push('\n');
        }
    }

    // Stderr
    let stderr_clean = common::strip_ansi(stderr);
    let stderr_trimmed = stderr_clean.trim();
    if !stderr_trimmed.is_empty() {
        output.push_str(&format!("[stderr] {}\n", stderr_trimmed));
    }

    FilterResult {
        input_tokens: input_len,
        output_tokens: output.len(),
        output,
        success: exit_code == 0,
    }
}

/// Parse `flutter pub` / `dart pub` output into counts.
fn parse_pub_result(input: &str) -> PubResult {
    let mut result = PubResult {
        added: 0,
        upgraded: 0,
        downgraded: 0,
        removed: 0,
        overridden: 0,
        outdated: 0,
        got_deps: false,
        has_markers: false,
    };

    for line in input.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("Resolving dependencies") {
            result.has_markers = true;
            continue;
        }

        if trimmed.starts_with("Got dependencies") {
            result.has_markers = true;
            result.got_deps = true;
            continue;
        }

        if trimmed.starts_with("Changed ") || trimmed.starts_with("No dependencies changed") {
            result.has_markers = true;
            continue;
        }

        // Change lines: symbol followed by space
        if trimmed.starts_with("+ ") {
            result.added += 1;
            result.has_markers = true;
        } else if trimmed.starts_with("> ") {
            result.upgraded += 1;
            result.has_markers = true;
        } else if trimmed.starts_with("< ") {
            result.downgraded += 1;
            result.has_markers = true;
        } else if trimmed.starts_with("- ") {
            result.removed += 1;
            result.has_markers = true;
        } else if trimmed.starts_with("! ") {
            result.overridden += 1;
            result.has_markers = true;
        }

        // Availability warning
        if let Some(caps) = OUTDATED_RE.captures(trimmed) {
            if let Some(n) = caps.get(1) {
                if let Ok(count) = n.as_str().parse::<usize>() {
                    result.outdated = count;
                }
            }
        }
    }

    result
}

/// Format the one-line summary.
fn format_pub_summary(result: &PubResult, command_prefix: &str, exit_code: i32) -> String {
    let total = result.added + result.upgraded + result.downgraded + result.removed;

    if exit_code != 0 && !result.got_deps {
        return format!("{}: FAILED\n", command_prefix);
    }

    let mut summary = if total == 0 {
        format!("{}: ok", command_prefix)
    } else {
        let mut parts: Vec<String> = Vec::new();
        if result.added > 0 {
            parts.push(format!("+{}", result.added));
        }
        if result.upgraded > 0 {
            parts.push(format!(">{}", result.upgraded));
        }
        if result.downgraded > 0 {
            parts.push(format!("<{}", result.downgraded));
        }
        if result.removed > 0 {
            parts.push(format!("-{}", result.removed));
        }
        format!(
            "{}: {} changed ({})",
            command_prefix,
            total,
            parts.join(" ")
        )
    };

    if result.overridden > 0 {
        summary.push_str(&format!(". {} overridden", result.overridden));
    }

    if result.outdated > 0 {
        summary.push_str(&format!(". {} outdated", result.outdated));
    }

    summary.push('\n');
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_no_changes() {
        let input = "Resolving dependencies...\nGot dependencies!\n";
        let result = parse_pub_result(input);
        assert!(result.has_markers);
        assert!(result.got_deps);
        assert_eq!(result.added, 0);
    }

    #[test]
    fn test_parse_changes() {
        let input = "Resolving dependencies...\n+ foo 1.0.0\n> bar 2.0.0 (was 1.0.0)\n- old 0.1.0\n! baz 3.0.0 (overridden)\nChanged 3 dependencies!\n";
        let result = parse_pub_result(input);
        assert!(result.has_markers);
        assert_eq!(result.added, 1);
        assert_eq!(result.upgraded, 1);
        assert_eq!(result.removed, 1);
        assert_eq!(result.overridden, 1);
    }

    #[test]
    fn test_parse_outdated() {
        let input = "Resolving dependencies...\n> foo 2.0.0 (was 1.0.0)\nChanged 1 dependency!\n3 packages have newer versions incompatible with dependency constraints.\n";
        let result = parse_pub_result(input);
        assert_eq!(result.outdated, 3);
    }

    #[test]
    fn test_format_ok() {
        let result = PubResult {
            added: 0,
            upgraded: 0,
            downgraded: 0,
            removed: 0,
            overridden: 0,
            outdated: 0,
            got_deps: true,
            has_markers: true,
        };
        assert_eq!(
            format_pub_summary(&result, "flutter pub", 0),
            "flutter pub: ok\n"
        );
    }

    #[test]
    fn test_format_changes() {
        let result = PubResult {
            added: 4,
            upgraded: 2,
            downgraded: 0,
            removed: 1,
            overridden: 0,
            outdated: 0,
            got_deps: false,
            has_markers: true,
        };
        assert_eq!(
            format_pub_summary(&result, "flutter pub", 0),
            "flutter pub: 7 changed (+4 >2 -1)\n"
        );
    }

    #[test]
    fn test_format_with_overridden_and_outdated() {
        let result = PubResult {
            added: 0,
            upgraded: 3,
            downgraded: 0,
            removed: 0,
            overridden: 1,
            outdated: 3,
            got_deps: false,
            has_markers: true,
        };
        assert_eq!(
            format_pub_summary(&result, "dart pub", 0),
            "dart pub: 3 changed (>3). 1 overridden. 3 outdated\n"
        );
    }

    #[test]
    fn test_format_ok_with_overridden() {
        let result = PubResult {
            added: 0,
            upgraded: 0,
            downgraded: 0,
            removed: 0,
            overridden: 2,
            outdated: 0,
            got_deps: true,
            has_markers: true,
        };
        assert_eq!(
            format_pub_summary(&result, "flutter pub", 0),
            "flutter pub: ok. 2 overridden\n"
        );
    }

    #[test]
    fn test_format_ok_with_outdated() {
        let result = PubResult {
            added: 0,
            upgraded: 0,
            downgraded: 0,
            removed: 0,
            overridden: 0,
            outdated: 5,
            got_deps: true,
            has_markers: true,
        };
        assert_eq!(
            format_pub_summary(&result, "dart pub", 0),
            "dart pub: ok. 5 outdated\n"
        );
    }

    #[test]
    fn test_format_failed() {
        let result = PubResult {
            added: 0,
            upgraded: 0,
            downgraded: 0,
            removed: 0,
            overridden: 0,
            outdated: 0,
            got_deps: false,
            has_markers: true,
        };
        assert_eq!(
            format_pub_summary(&result, "flutter pub", 1),
            "flutter pub: FAILED\n"
        );
    }
}
