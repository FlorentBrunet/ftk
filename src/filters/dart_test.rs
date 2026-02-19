use super::test_common;
use super::{CommandFilter, FilterResult};

pub struct DartTestFilter;

impl CommandFilter for DartTestFilter {
    fn name(&self) -> &'static str {
        "dart test"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "dart" && cmd_parts[1] == "test"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        test_common::compress_test_output(stdout, stderr, exit_code, "dart test")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_ALL_PASSED: &str = include_str!("../../fixtures/dart_test_all_passed.txt");
    const FIXTURE_FAILURES: &str = include_str!("../../fixtures/dart_test_failures.txt");
    const FIXTURE_WITH_SKIPPED: &str = include_str!("../../fixtures/flutter_test_with_skipped.txt");
    const FIXTURE_EMPTY: &str = include_str!("../../fixtures/flutter_test_empty.txt");

    fn filter() -> DartTestFilter {
        DartTestFilter
    }

    #[test]
    fn test_all_passed() {
        let result = filter().compress(FIXTURE_ALL_PASSED, "", 0);
        assert_eq!(result.output, "dart test: 5 passed (00:05)\n");
        assert!(result.success);
    }

    #[test]
    fn test_failures() {
        let result = filter().compress(FIXTURE_FAILURES, "", 1);
        assert!(result.output.starts_with("dart test: 3 passed, 2 failed"));
        assert!(result
            .output
            .contains("FAIL: Counter decrements below zero"));
        assert!(result
            .output
            .contains("FAIL: Counter toString formats correctly"));
        assert!(!result.success);
    }

    #[test]
    fn test_empty() {
        let result = filter().compress(FIXTURE_EMPTY, "", 0);
        assert_eq!(result.output, "dart test: no tests ran\n");
        assert!(result.success);
    }

    #[test]
    fn test_with_skipped() {
        let result = filter().compress(FIXTURE_WITH_SKIPPED, "", 0);
        assert!(result.output.starts_with("dart test: 6 passed, 2 skipped"));
        assert!(result.success);
        assert!(!result.output.contains("FAIL:"));
    }

    #[test]
    fn test_compression_ratio() {
        let result = filter().compress(FIXTURE_ALL_PASSED, "", 0);
        assert!(
            result.output_tokens < result.input_tokens,
            "compressed ({}) should be smaller than input ({})",
            result.output_tokens,
            result.input_tokens,
        );
    }

    #[test]
    fn test_exit_code_success() {
        let result = filter().compress(FIXTURE_ALL_PASSED, "", 0);
        assert!(result.success);
    }

    #[test]
    fn test_exit_code_failure() {
        let result = filter().compress(FIXTURE_ALL_PASSED, "", 1);
        assert!(!result.success);
    }

    #[test]
    fn test_stderr_appended() {
        let result = filter().compress(FIXTURE_ALL_PASSED, "Compiler warning\n", 0);
        assert!(result.output.contains("[stderr] Compiler warning"));
    }

    #[test]
    fn test_unparseable_passthrough() {
        let garbage = "This is not dart test output\nJust random text\n";
        let result = filter().compress(garbage, "", 1);
        assert_eq!(result.output, garbage);
        assert_eq!(result.input_tokens, result.output_tokens);
    }

    #[test]
    fn test_completely_empty() {
        let result = filter().compress("", "", 0);
        assert_eq!(result.output, "");
        assert_eq!(result.output_tokens, 0);
    }

    // -- Snapshot tests --

    #[test]
    fn snapshot_all_passed() {
        let result = filter().compress(FIXTURE_ALL_PASSED, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_failures() {
        let result = filter().compress(FIXTURE_FAILURES, "", 1);
        insta::assert_snapshot!(result.output);
    }
}
