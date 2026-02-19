use std::sync::LazyLock;

use regex::Regex;

use super::common;
use super::{CommandFilter, FilterResult};

/// Max number of SEVERE blocks to include in compressed output.
const MAX_SEVERE_BLOCKS: usize = 10;

/// Max number of WARNING blocks to include in compressed output.
const MAX_WARNING_BLOCKS: usize = 10;

/// Number of trailing lines to show for unknown failures.
const UNKNOWN_FAILURE_TAIL: usize = 10;

/// Matches the build_runner summary line:
/// `[INFO] Succeeded after 6.4s with 2 outputs (7 actions)`
/// `[INFO] Failed after 2.1s with 1 outputs (3 actions)`
static SUMMARY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\[INFO\]\s+(Succeeded|Failed)\s+after\s+(\S+)\s+with\s+(\d+)\s+outputs?\s+\((\d+)\s+actions?\)",
    )
    .unwrap()
});

pub struct BuildRunnerFilter;

impl CommandFilter for BuildRunnerFilter {
    fn name(&self) -> &'static str {
        "build_runner"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        // Match: dart run build_runner build/watch/...
        if cmd_parts.len() >= 3
            && cmd_parts[0] == "dart"
            && cmd_parts[1] == "run"
            && cmd_parts[2] == "build_runner"
        {
            return true;
        }
        // Match: flutter pub run build_runner build/watch/...
        if cmd_parts.len() >= 4
            && cmd_parts[0] == "flutter"
            && cmd_parts[1] == "pub"
            && cmd_parts[2] == "run"
            && cmd_parts[3] == "build_runner"
        {
            return true;
        }
        false
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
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
        let stripped = common::strip_progress_lines(&cleaned);
        let result = parse_build_runner_output(&stripped);

        // Passthrough if no build_runner markers detected and exit was 0
        if result.succeeded.is_none()
            && result.severe_blocks.is_empty()
            && result.warnings.is_empty()
            && !result.has_any_marker
            && exit_code == 0
        {
            let combined = format!("{}{}", stdout, stderr);
            return FilterResult {
                output: combined.clone(),
                input_tokens: input_len,
                output_tokens: combined.len(),
                success: true,
            };
        }

        let output = format_build_runner_result(&result, &stripped, exit_code, stderr);

        FilterResult {
            input_tokens: input_len,
            output_tokens: output.len(),
            output,
            success: exit_code == 0,
        }
    }
}

#[derive(Debug)]
struct BuildRunnerResult {
    /// None = no summary found, Some(true) = succeeded, Some(false) = failed
    succeeded: Option<bool>,
    duration: Option<String>,
    outputs: Option<usize>,
    actions: Option<usize>,
    severe_blocks: Vec<String>,
    warnings: Vec<String>,
    total_severe: usize,
    total_warnings: usize,
    /// Whether any build_runner log prefix was seen during parsing.
    has_any_marker: bool,
}

enum ParserState {
    Scanning,
    CollectingContext {
        block_lines: Vec<String>,
        is_severe: bool,
    },
}

/// Parse build_runner output into a structured result.
fn parse_build_runner_output(cleaned: &str) -> BuildRunnerResult {
    let mut result = BuildRunnerResult {
        succeeded: None,
        duration: None,
        outputs: None,
        actions: None,
        severe_blocks: Vec::new(),
        warnings: Vec::new(),
        total_severe: 0,
        total_warnings: 0,
        has_any_marker: false,
    };

    let mut state = ParserState::Scanning;

    for line in cleaned.lines() {
        let trimmed = line.trim();

        // Summary line: [INFO] Succeeded/Failed after Xs with N outputs (M actions)
        if let Some(caps) = SUMMARY_RE.captures(trimmed) {
            finalize_block(&mut state, &mut result);
            result.has_any_marker = true;
            let status = caps.get(1).map(|m| m.as_str());
            result.succeeded = Some(status == Some("Succeeded"));
            result.duration = caps.get(2).map(|m| m.as_str().to_string());
            result.outputs = caps.get(3).and_then(|m| m.as_str().parse().ok());
            result.actions = caps.get(4).and_then(|m| m.as_str().parse().ok());
            continue;
        }

        // [SEVERE] line — start collecting context
        if trimmed.starts_with("[SEVERE]") {
            finalize_block(&mut state, &mut result);
            result.has_any_marker = true;
            state = ParserState::CollectingContext {
                block_lines: vec![trimmed.to_string()],
                is_severe: true,
            };
            continue;
        }

        // [WARNING] line — start collecting context
        if trimmed.starts_with("[WARNING]") {
            finalize_block(&mut state, &mut result);
            result.has_any_marker = true;
            state = ParserState::CollectingContext {
                block_lines: vec![trimmed.to_string()],
                is_severe: false,
            };
            continue;
        }

        // [INFO] or [FINE] — noise, finalize any open block
        if trimmed.starts_with("[INFO]") || trimmed.starts_with("[FINE]") {
            finalize_block(&mut state, &mut result);
            result.has_any_marker = true;
            continue;
        }

        // Non-prefixed line
        match &mut state {
            ParserState::CollectingContext { block_lines, .. } => {
                if trimmed.is_empty() {
                    // Empty line terminates the block
                    finalize_block(&mut state, &mut result);
                } else {
                    block_lines.push(trimmed.to_string());
                }
            }
            ParserState::Scanning => {
                // Orphan line, skip
            }
        }
    }

    // Finalize any remaining open block
    finalize_block(&mut state, &mut result);

    result
}

/// Finalize an open context block and add it to the result.
fn finalize_block(state: &mut ParserState, result: &mut BuildRunnerResult) {
    let old_state = std::mem::replace(state, ParserState::Scanning);
    if let ParserState::CollectingContext {
        block_lines,
        is_severe,
    } = old_state
    {
        if block_lines.is_empty() {
            return;
        }
        let block = block_lines.join("\n");
        if is_severe {
            result.total_severe += 1;
            if result.severe_blocks.len() < MAX_SEVERE_BLOCKS {
                result.severe_blocks.push(block);
            }
        } else {
            result.total_warnings += 1;
            if result.warnings.len() < MAX_WARNING_BLOCKS {
                result.warnings.push(block);
            }
        }
    }
}

/// Format the compressed build_runner output.
fn format_build_runner_result(
    result: &BuildRunnerResult,
    stripped: &str,
    exit_code: i32,
    stderr: &str,
) -> String {
    let mut output = String::new();

    let succeeded = result.succeeded.unwrap_or(exit_code == 0);

    if succeeded {
        output.push_str("build_runner: SUCCESS");
        if let (Some(outputs), Some(actions)) = (result.outputs, result.actions) {
            output.push_str(&format!(" {} outputs ({} actions)", outputs, actions));
        }
        if let Some(ref dur) = result.duration {
            output.push_str(&format!(" [{}]", dur));
        }
        output.push('\n');
    } else {
        output.push_str("build_runner: FAILED");
        if let Some(ref dur) = result.duration {
            output.push_str(&format!(" [{}]", dur));
        }
        output.push('\n');

        // SEVERE blocks
        if !result.severe_blocks.is_empty() {
            output.push('\n');
            for (i, block) in result.severe_blocks.iter().enumerate() {
                if i > 0 {
                    output.push('\n');
                }
                output.push_str(block);
                output.push('\n');
            }
            if result.total_severe > MAX_SEVERE_BLOCKS {
                output.push_str(&format!(
                    "...[{} more errors]\n",
                    result.total_severe - MAX_SEVERE_BLOCKS
                ));
            }
        }

        // Failure without specific errors: show tail for context
        if result.severe_blocks.is_empty() && exit_code != 0 {
            let tail: Vec<&str> = stripped
                .lines()
                .filter(|l| !l.trim().is_empty())
                .rev()
                .take(UNKNOWN_FAILURE_TAIL)
                .collect();
            if !tail.is_empty() {
                output.push('\n');
                for line in tail.iter().rev() {
                    output.push_str(line);
                    output.push('\n');
                }
            }
        }
    }

    // Warnings (shown for both success and failure)
    if !result.warnings.is_empty() {
        output.push('\n');
        for (i, warning) in result.warnings.iter().enumerate() {
            if i > 0 {
                output.push('\n');
            }
            output.push_str(warning);
            output.push('\n');
        }
        if result.total_warnings > MAX_WARNING_BLOCKS {
            output.push_str(&format!(
                "...[{} more warnings]\n",
                result.total_warnings - MAX_WARNING_BLOCKS
            ));
        }
    }

    // Append stderr
    let stderr_cleaned = common::strip_ansi(stderr);
    let stderr_trimmed = stderr_cleaned.trim();
    if !stderr_trimmed.is_empty() {
        output.push_str(&format!("[stderr] {}\n", stderr_trimmed));
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_SUCCESS: &str = include_str!("../../fixtures/build_runner_success.txt");
    const FIXTURE_SUCCESS_FULL: &str = include_str!("../../fixtures/build_runner_success_full.txt");
    const FIXTURE_FAILURE_SEVERE: &str =
        include_str!("../../fixtures/build_runner_failure_severe.txt");
    const FIXTURE_FAILURE_MULTIPLE: &str =
        include_str!("../../fixtures/build_runner_failure_multiple_severe.txt");
    const FIXTURE_WARNING: &str = include_str!("../../fixtures/build_runner_warning.txt");
    const FIXTURE_VERBOSE: &str = include_str!("../../fixtures/build_runner_verbose.txt");
    const FIXTURE_EMPTY: &str = include_str!("../../fixtures/build_runner_empty.txt");

    fn filter() -> BuildRunnerFilter {
        BuildRunnerFilter
    }

    // -- matches() tests --

    #[test]
    fn test_matches_dart_run() {
        assert!(filter().matches(&["dart", "run", "build_runner", "build"]));
    }

    #[test]
    fn test_matches_flutter_pub_run() {
        assert!(filter().matches(&["flutter", "pub", "run", "build_runner", "build"]));
    }

    #[test]
    fn test_matches_watch() {
        assert!(filter().matches(&["dart", "run", "build_runner", "watch"]));
    }

    #[test]
    fn test_no_match_unrelated() {
        assert!(!filter().matches(&["flutter", "test"]));
        assert!(!filter().matches(&["dart", "analyze"]));
    }

    // -- Success tests --

    #[test]
    fn test_success_summary() {
        let result = filter().compress(FIXTURE_SUCCESS, "", 0);
        assert!(result.output.starts_with("build_runner: SUCCESS"));
        assert!(result.success);
    }

    #[test]
    fn test_success_outputs_actions() {
        let result = filter().compress(FIXTURE_SUCCESS, "", 0);
        assert!(result.output.contains("2 outputs (7 actions)"));
    }

    #[test]
    fn test_success_duration() {
        let result = filter().compress(FIXTURE_SUCCESS, "", 0);
        assert!(result.output.contains("[6.4s]"));
    }

    #[test]
    fn test_success_full_duration() {
        let result = filter().compress(FIXTURE_SUCCESS_FULL, "", 0);
        assert!(result.output.contains("[13.0s]"));
        assert!(result.output.contains("8 outputs (112 actions)"));
    }

    // -- Failure tests --

    #[test]
    fn test_failure_summary() {
        let result = filter().compress(FIXTURE_FAILURE_SEVERE, "", 1);
        assert!(result.output.starts_with("build_runner: FAILED"));
        assert!(!result.success);
    }

    #[test]
    fn test_severe_preserved() {
        let result = filter().compress(FIXTURE_FAILURE_SEVERE, "", 1);
        assert!(result.output.contains("[SEVERE]"));
        assert!(result.output.contains("Error running SourceGen"));
    }

    #[test]
    fn test_severe_context_preserved() {
        let result = filter().compress(FIXTURE_FAILURE_SEVERE, "", 1);
        assert!(result
            .output
            .contains("Could not generate 'toJson' code for 'User'."));
        assert!(result.output.contains("Field 'createdAt'"));
    }

    #[test]
    fn test_multiple_severe_blocks() {
        let result = filter().compress(FIXTURE_FAILURE_MULTIPLE, "", 1);
        assert!(result.output.contains("lib/models/user.dart"));
        assert!(result.output.contains("lib/models/order.dart"));
    }

    // -- Warning tests --

    #[test]
    fn test_warning_preserved() {
        let result = filter().compress(FIXTURE_WARNING, "", 0);
        assert!(result.output.contains("[WARNING]"));
        assert!(result.output.contains("deprecated annotation"));
    }

    #[test]
    fn test_warning_context_preserved() {
        let result = filter().compress(FIXTURE_WARNING, "", 0);
        assert!(result
            .output
            .contains("Consider migrating to the new @JsonValue annotation."));
    }

    // -- Stripping tests --

    #[test]
    fn test_info_stripped() {
        let result = filter().compress(FIXTURE_SUCCESS, "", 0);
        assert!(!result.output.contains("[INFO] Generating"));
        assert!(!result.output.contains("[INFO] Reading cached"));
        assert!(!result.output.contains("[INFO] Running build"));
    }

    #[test]
    fn test_fine_stripped() {
        let result = filter().compress(FIXTURE_VERBOSE, "", 0);
        assert!(!result.output.contains("[FINE]"));
    }

    #[test]
    fn test_progress_stripped() {
        let result = filter().compress(FIXTURE_SUCCESS_FULL, "", 0);
        assert!(!result.output.contains("elapsed,"));
        assert!(!result.output.contains("actions completed"));
    }

    // -- Edge cases --

    #[test]
    fn test_empty_input() {
        let result = filter().compress(FIXTURE_EMPTY, "", 0);
        assert_eq!(result.output, "");
        assert_eq!(result.output_tokens, 0);
        assert!(result.success);
    }

    #[test]
    fn test_passthrough_unknown() {
        let garbage = "This is not build_runner output\nJust random text\n";
        let result = filter().compress(garbage, "", 0);
        assert_eq!(result.output, garbage);
        assert_eq!(result.input_tokens, result.output_tokens);
    }

    #[test]
    fn test_stderr_appended() {
        let result = filter().compress(FIXTURE_SUCCESS, "Some warning on stderr\n", 0);
        assert!(result.output.contains("[stderr] Some warning on stderr"));
    }

    #[test]
    fn test_compression_ratio() {
        let result = filter().compress(FIXTURE_SUCCESS_FULL, "", 0);
        assert!(
            result.output_tokens < result.input_tokens,
            "compressed ({}) should be smaller than input ({})",
            result.output_tokens,
            result.input_tokens,
        );
    }

    #[test]
    fn test_exit_code_success() {
        let result = filter().compress(FIXTURE_SUCCESS, "", 0);
        assert!(result.success);
    }

    #[test]
    fn test_exit_code_failure() {
        let result = filter().compress(FIXTURE_SUCCESS, "", 1);
        assert!(!result.success);
    }

    #[test]
    fn test_unknown_failure_last_lines() {
        let unknown = "[INFO] Starting something\n[INFO] line2\n[INFO] line3\n";
        let result = filter().compress(unknown, "", 1);
        assert!(result.output.starts_with("build_runner: FAILED"));
        // Should show tail lines since no summary and no SEVERE
        assert!(result.output.contains("line3"));
    }

    // -- Snapshot tests --

    #[test]
    fn snapshot_success() {
        let result = filter().compress(FIXTURE_SUCCESS, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_success_full() {
        let result = filter().compress(FIXTURE_SUCCESS_FULL, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_failure_severe() {
        let result = filter().compress(FIXTURE_FAILURE_SEVERE, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_failure_multiple_severe() {
        let result = filter().compress(FIXTURE_FAILURE_MULTIPLE, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_warning() {
        let result = filter().compress(FIXTURE_WARNING, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_verbose() {
        let result = filter().compress(FIXTURE_VERBOSE, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_with_stderr() {
        let result = filter().compress(FIXTURE_SUCCESS, "Build cache expired\n", 0);
        insta::assert_snapshot!(result.output);
    }
}
