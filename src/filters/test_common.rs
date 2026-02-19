use std::sync::LazyLock;

use regex::Regex;

use super::common;
use super::FilterResult;

/// Regex matching expanded-reporter progress lines.
/// Format: `MM:SS +PASSED [~SKIPPED] [-FAILED]: description`
pub(super) static PROGRESS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d{2}:\d{2})\s+\+(\d+)(?:\s+~(\d+))?(?:\s+-(\d+))?:\s+(.+)$").unwrap()
});

/// Regex matching an app-level stack frame (test/ or lib/ paths, not in .pub-cache).
static APP_FRAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s+((?:test|lib)/\S+\.dart)\s+(\d+)(?::\d+)?(?:\s|$)").unwrap());

#[derive(Debug)]
pub(super) struct TestFailure {
    pub test_name: String,
    pub message_lines: Vec<String>,
    pub location: Option<String>,
}

#[derive(Debug)]
pub(super) struct TestSummary {
    pub passed: usize,
    pub skipped: usize,
    pub failed: usize,
    pub duration: Option<String>,
    pub failures: Vec<TestFailure>,
}

pub(super) enum ParserState {
    Scanning,
    CollectingFailure {
        test_name: String,
        message_lines: Vec<String>,
        location: Option<String>,
    },
}

/// Compress Dart test runner output (used by both `flutter test` and `dart test`).
pub(super) fn compress_test_output(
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
    let summary = parse_test_output(&cleaned);

    // Fallback: if we couldn't parse anything meaningful, passthrough
    if summary.passed == 0
        && summary.failed == 0
        && summary.skipped == 0
        && summary.failures.is_empty()
        && !has_known_summary(&cleaned)
    {
        let combined = format!("{}{}", stdout, stderr);
        return FilterResult {
            output: combined.clone(),
            input_tokens: input_len,
            output_tokens: combined.len(),
            success: exit_code == 0,
        };
    }

    let mut output = format_summary(&summary, command_prefix);

    for failure in &summary.failures {
        output.push_str(&format_failure(failure));
    }

    let stderr_cleaned = common::strip_ansi(stderr);
    let stderr_trimmed = stderr_cleaned.trim();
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

/// Parse Dart test runner expanded-reporter output into a structured summary.
fn parse_test_output(cleaned: &str) -> TestSummary {
    let mut summary = TestSummary {
        passed: 0,
        skipped: 0,
        failed: 0,
        duration: None,
        failures: Vec::new(),
    };

    let mut state = ParserState::Scanning;
    let mut prev_failed: usize = 0;

    for line in cleaned.lines() {
        // Check for progress line
        if let Some(caps) = PROGRESS_RE.captures(line) {
            // Finalize any in-progress failure
            state = finalize_failure(state, &mut summary);

            let duration = caps.get(1).map(|m| m.as_str().to_string());
            let passed: usize = caps
                .get(2)
                .and_then(|m| m.as_str().parse().ok())
                .unwrap_or(0);
            let skipped: usize = caps
                .get(3)
                .and_then(|m| m.as_str().parse().ok())
                .unwrap_or(0);
            let failed: usize = caps
                .get(4)
                .and_then(|m| m.as_str().parse().ok())
                .unwrap_or(0);
            let description = caps.get(5).map(|m| m.as_str()).unwrap_or("");

            summary.passed = passed;
            summary.skipped = skipped;
            summary.failed = failed;
            summary.duration = duration;

            // If failure count increased, start collecting failure details
            if failed > prev_failed {
                state = ParserState::CollectingFailure {
                    test_name: description.to_string(),
                    message_lines: Vec::new(),
                    location: None,
                };
            }

            prev_failed = failed;
            continue;
        }

        // Check for known summary lines
        if is_summary_line(line) {
            state = finalize_failure(state, &mut summary);
            // Parse skipped count from summary like "2 skipped test(s)..."
            if let Some(n) = parse_skipped_from_summary(line) {
                summary.skipped = n;
            }
            continue;
        }

        // In CollectingFailure state, collect failure details
        if let ParserState::CollectingFailure {
            ref mut message_lines,
            ref mut location,
            ..
        } = state
        {
            let trimmed = line.trim();

            // Skip empty lines at start of block
            if trimmed.is_empty() && message_lines.is_empty() {
                continue;
            }

            // Skip noise lines
            if is_noise_line(trimmed) {
                continue;
            }

            // Skip package-level stack frames
            if is_package_frame(trimmed) {
                continue;
            }

            // Detect app-level stack frame
            if let Some(frame) = parse_app_frame(line) {
                if location.is_none() {
                    *location = Some(frame);
                }
                continue;
            }

            // Skip "Skip:" lines (they appear for skipped tests, not failures)
            if trimmed.starts_with("Skip:") {
                continue;
            }

            // Collect message line (normalize indentation to 2 spaces)
            if !trimmed.is_empty() {
                message_lines.push(trimmed.to_string());
            }
        }
    }

    // Finalize any trailing failure
    finalize_failure(state, &mut summary);

    summary
}

/// If the parser is in CollectingFailure state, push the failure and return Scanning.
fn finalize_failure(state: ParserState, summary: &mut TestSummary) -> ParserState {
    if let ParserState::CollectingFailure {
        test_name,
        message_lines,
        location,
    } = state
    {
        summary.failures.push(TestFailure {
            test_name,
            message_lines,
            location,
        });
    }
    ParserState::Scanning
}

/// Format the one-line summary.
fn format_summary(summary: &TestSummary, command_prefix: &str) -> String {
    // Special case: no tests ran
    if summary.passed == 0 && summary.failed == 0 && summary.skipped == 0 {
        return format!("{}: no tests ran\n", command_prefix);
    }

    let mut parts = Vec::new();
    parts.push(format!("{} passed", summary.passed));
    if summary.skipped > 0 {
        parts.push(format!("{} skipped", summary.skipped));
    }
    if summary.failed > 0 {
        parts.push(format!("{} failed", summary.failed));
    }

    match &summary.duration {
        Some(d) => format!("{}: {} ({})\n", command_prefix, parts.join(", "), d),
        None => format!("{}: {}\n", command_prefix, parts.join(", ")),
    }
}

/// Format a single failure block.
fn format_failure(failure: &TestFailure) -> String {
    let mut output = format!("\nFAIL: {}\n", failure.test_name);
    for line in &failure.message_lines {
        output.push_str(&format!("  {}\n", line));
    }
    if let Some(ref loc) = failure.location {
        output.push_str(&format!("  at {}\n", loc));
    }
    output
}

/// Check if a line is a known summary line.
fn is_summary_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed == "All tests passed!"
        || trimmed == "Some tests failed."
        || trimmed == "All tests skipped."
        || trimmed == "No tests ran."
        || trimmed.ends_with("All other tests passed!")
}

/// Check if output contains a known summary pattern.
fn has_known_summary(text: &str) -> bool {
    text.lines()
        .any(|line| is_summary_line(line) || PROGRESS_RE.is_match(line))
}

/// Parse "N skipped test(s)" from summary lines.
fn parse_skipped_from_summary(line: &str) -> Option<usize> {
    let trimmed = line.trim();
    trimmed
        .strip_suffix(" skipped test(s). All other tests passed!")
        .or_else(|| trimmed.strip_suffix(" skipped test(s)."))
        .and_then(|prefix| prefix.parse().ok())
}

/// Check if a line is noise (re-run hints, chain-stack-traces notice).
fn is_noise_line(trimmed: &str) -> bool {
    trimmed.starts_with("To run this test again:")
        || trimmed.starts_with("Consider enabling the flag chain-stack-traces")
        || trimmed.starts_with("For example, 'dart test --chain-stack-traces'")
}

/// Check if a line is a package-level stack frame.
fn is_package_frame(trimmed: &str) -> bool {
    trimmed.starts_with("package:")
}

/// Extract file:line from an app-level stack frame.
fn parse_app_frame(line: &str) -> Option<String> {
    let caps = APP_FRAME_RE.captures(line)?;
    let file = caps.get(1)?.as_str();
    let line_num = caps.get(2)?.as_str();
    // Exclude frames from .pub-cache
    if file.contains(".pub-cache") {
        return None;
    }
    Some(format!("{}:{}", file, line_num))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_progress_regex() {
        // All passed format
        let caps = PROGRESS_RE.captures("00:05 +5: All tests passed!").unwrap();
        assert_eq!(caps.get(1).unwrap().as_str(), "00:05");
        assert_eq!(caps.get(2).unwrap().as_str(), "5");
        assert!(caps.get(3).is_none());
        assert!(caps.get(4).is_none());
        assert_eq!(caps.get(5).unwrap().as_str(), "All tests passed!");

        // Mixed format
        let caps = PROGRESS_RE
            .captures("00:06 +6 ~2 -2: Some tests failed.")
            .unwrap();
        assert_eq!(caps.get(2).unwrap().as_str(), "6");
        assert_eq!(caps.get(3).unwrap().as_str(), "2");
        assert_eq!(caps.get(4).unwrap().as_str(), "2");
    }

    #[test]
    fn test_parse_app_frame() {
        assert_eq!(
            parse_app_frame("  test/counter_test.dart 42:5  main.<fn>"),
            Some("test/counter_test.dart:42".to_string())
        );
        assert_eq!(
            parse_app_frame("  lib/src/model.dart 15:3  MyClass.method"),
            Some("lib/src/model.dart:15".to_string())
        );
        // Package frame should not match
        assert_eq!(parse_app_frame("  package:test_api  expect"), None);
    }
}
