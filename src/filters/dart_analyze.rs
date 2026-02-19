use super::analyze_common;
use super::{CommandFilter, FilterResult};

pub struct DartAnalyzeFilter;

impl CommandFilter for DartAnalyzeFilter {
    fn name(&self) -> &'static str {
        "dart analyze"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "dart" && cmd_parts[1] == "analyze"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        analyze_common::compress_analyze_output(stdout, stderr, exit_code, "dart analyze")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_CLEAN: &str = include_str!("../../fixtures/dart_analyze_clean.txt");
    const FIXTURE_ISSUES: &str = include_str!("../../fixtures/dart_analyze_issues.txt");

    fn filter() -> DartAnalyzeFilter {
        DartAnalyzeFilter
    }

    #[test]
    fn test_clean() {
        let result = filter().compress(FIXTURE_CLEAN, "", 0);
        assert_eq!(result.output, "dart analyze: ok\n");
        assert!(result.success);
        assert!(result.output_tokens < result.input_tokens);
    }

    #[test]
    fn test_mixed_issues_summary() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        let first_line = result.output.lines().next().unwrap();
        assert_eq!(first_line, "dart analyze: 2 errors, 2 warnings, 2 info");
    }

    #[test]
    fn test_errors_only_prefix() {
        // Verify the output uses "dart analyze:" not "flutter analyze:"
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        assert!(result.output.starts_with("dart analyze:"));
        assert!(!result.output.contains("flutter analyze:"));
    }

    #[test]
    fn test_compression_ratio() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        assert!(
            result.output_tokens < result.input_tokens,
            "compressed ({}) should be smaller than input ({})",
            result.output_tokens,
            result.input_tokens,
        );
    }

    #[test]
    fn test_exit_code_success() {
        assert!(filter().compress(FIXTURE_CLEAN, "", 0).success);
        assert!(!filter().compress(FIXTURE_CLEAN, "", 1).success);
    }

    #[test]
    fn test_stderr_appended() {
        let result = filter().compress(FIXTURE_ISSUES, "Some warning\n", 1);
        assert!(result.output.contains("[stderr] Some warning"));
    }

    #[test]
    fn test_empty() {
        let result = filter().compress("", "", 0);
        assert_eq!(result.output, "");
        assert_eq!(result.output_tokens, 0);
        assert!(result.success);
    }

    #[test]
    fn test_passthrough_unknown() {
        let garbage = "Not analyzer output\nJust random text\n";
        let result = filter().compress(garbage, "", 0);
        assert_eq!(result.output, garbage);
        assert_eq!(result.input_tokens, result.output_tokens);
    }

    #[test]
    fn test_column_stripped() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        assert!(result.output.contains("lib/foo.dart:18"));
        assert!(!result.output.contains("lib/foo.dart:18:5"));
    }

    #[test]
    fn test_ordering() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        let lines: Vec<&str> = result.output.lines().skip(1).collect();
        let first_error = lines.iter().position(|l| l.starts_with("error:"));
        let first_warning = lines.iter().position(|l| l.starts_with("warning:"));
        let first_info = lines.iter().position(|l| l.starts_with("info:"));
        assert!(first_error < first_warning);
        assert!(first_warning < first_info);
    }

    // -- Snapshot tests --

    #[test]
    fn snapshot_clean() {
        let result = filter().compress(FIXTURE_CLEAN, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_issues() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        insta::assert_snapshot!(result.output);
    }
}
