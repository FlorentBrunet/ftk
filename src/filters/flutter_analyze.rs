use super::analyze_common;
use super::{CommandFilter, FilterResult};

pub struct FlutterAnalyzeFilter;

impl CommandFilter for FlutterAnalyzeFilter {
    fn name(&self) -> &'static str {
        "flutter analyze"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "analyze"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        analyze_common::compress_analyze_output(stdout, stderr, exit_code, "flutter analyze")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean() {
        let input = include_str!("../../fixtures/flutter_analyze_clean.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert_eq!(result.output, "flutter analyze: ok\n");
        assert!(result.success);
        assert!(result.output_tokens < result.input_tokens);
    }

    #[test]
    fn test_mixed_issues_summary() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let first_line = result.output.lines().next().unwrap();
        assert_eq!(first_line, "flutter analyze: 3 errors, 3 warnings, 4 info");
    }

    #[test]
    fn test_mixed_issues_ordering() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let lines: Vec<&str> = result.output.lines().skip(1).collect();
        let first_error = lines.iter().position(|l| l.starts_with("error:"));
        let first_warning = lines.iter().position(|l| l.starts_with("warning:"));
        let first_info = lines.iter().position(|l| l.starts_with("info:"));
        assert!(first_error < first_warning);
        assert!(first_warning < first_info);
    }

    #[test]
    fn test_errors_only() {
        let input = include_str!("../../fixtures/flutter_analyze_errors_only.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let first_line = result.output.lines().next().unwrap();
        assert_eq!(first_line, "flutter analyze: 4 errors");
        assert!(!result.output.contains("warning"));
        assert!(!result.output.contains("info"));
    }

    #[test]
    fn test_warnings_infos() {
        let input = include_str!("../../fixtures/flutter_analyze_warnings_infos.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert!(result.success);
        assert!(!result.output.contains("error:"));
        let first_line = result.output.lines().next().unwrap();
        assert!(first_line.contains("3 warnings"));
        assert!(first_line.contains("3 info"));
    }

    #[test]
    fn test_ansi_same_as_plain() {
        let ansi = include_str!("../../fixtures/flutter_analyze_ansi.txt");
        let plain = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result_ansi = FlutterAnalyzeFilter.compress(ansi, "", 1);
        let result_plain = FlutterAnalyzeFilter.compress(plain, "", 1);
        assert_eq!(result_ansi.output, result_plain.output);
    }

    #[test]
    fn test_empty() {
        let input = include_str!("../../fixtures/flutter_analyze_empty.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert_eq!(result.output, "");
        assert!(result.success);
    }

    #[test]
    fn test_single_issue() {
        let input = include_str!("../../fixtures/flutter_analyze_single_issue.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let first_line = result.output.lines().next().unwrap();
        assert_eq!(first_line, "flutter analyze: 1 error");
        assert!(result.output.contains(" at "));
        assert!(!result.output.contains(" -- "));
    }

    #[test]
    fn test_dedup_count() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let unused_lines: Vec<&str> = result
            .output
            .lines()
            .filter(|l| l.contains("unused_import"))
            .collect();
        assert_eq!(unused_lines.len(), 1, "unused_import should appear once");
        assert!(unused_lines[0].contains("10 files"), "should show 10 files");
    }

    #[test]
    fn test_dedup_locations_listed() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let depr_line = result
            .output
            .lines()
            .find(|l| l.contains("deprecated_member_use"))
            .expect("should have deprecated_member_use line");
        assert!(depr_line.contains("3 files:"));
        assert!(depr_line.contains("lib/legacy.dart:22"));
    }

    #[test]
    fn test_stderr_appended() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "Some stderr content\n", 1);
        assert!(result.output.contains("[stderr] Some stderr content"));
    }

    #[test]
    fn test_exit_code_success() {
        let input = include_str!("../../fixtures/flutter_analyze_clean.txt");
        assert!(FlutterAnalyzeFilter.compress(input, "", 0).success);
        assert!(!FlutterAnalyzeFilter.compress(input, "", 1).success);
    }

    #[test]
    fn test_compression_ratio() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        assert!(
            result.output_tokens < result.input_tokens,
            "output ({}) should be smaller than input ({})",
            result.output_tokens,
            result.input_tokens
        );
    }

    #[test]
    fn test_column_stripped() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        assert!(result.output.contains("lib/bar.dart:24"));
        assert!(!result.output.contains("lib/bar.dart:24:5"));
    }

    // --- Snapshot tests (insta) ---

    #[test]
    fn snapshot_clean() {
        let input = include_str!("../../fixtures/flutter_analyze_clean.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_issues() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_errors_only() {
        let input = include_str!("../../fixtures/flutter_analyze_errors_only.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_warnings_infos() {
        let input = include_str!("../../fixtures/flutter_analyze_warnings_infos.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_single_issue() {
        let input = include_str!("../../fixtures/flutter_analyze_single_issue.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_many_issues() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_with_stderr() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "Some stderr content\n", 1);
        insta::assert_snapshot!(result.output);
    }
}
