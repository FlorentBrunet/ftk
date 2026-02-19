use super::test_common;
use super::{CommandFilter, FilterResult};

pub struct FlutterTestFilter;

impl CommandFilter for FlutterTestFilter {
    fn name(&self) -> &'static str {
        "flutter test"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "test"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        test_common::compress_test_output(stdout, stderr, exit_code, "flutter test")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_ALL_PASSED: &str = include_str!("../../fixtures/flutter_test_all_passed.txt");
    const FIXTURE_FAILURES: &str = include_str!("../../fixtures/flutter_test_failures.txt");
    const FIXTURE_WITH_SKIPPED: &str = include_str!("../../fixtures/flutter_test_with_skipped.txt");
    const FIXTURE_ALL_FAILED: &str = include_str!("../../fixtures/flutter_test_all_failed.txt");
    const FIXTURE_MIXED: &str = include_str!("../../fixtures/flutter_test_mixed.txt");
    const FIXTURE_EMPTY: &str = include_str!("../../fixtures/flutter_test_empty.txt");
    const FIXTURE_SINGLE_FAILURE: &str =
        include_str!("../../fixtures/flutter_test_single_failure.txt");

    fn filter() -> FlutterTestFilter {
        FlutterTestFilter
    }

    #[test]
    fn test_all_passed() {
        let result = filter().compress(FIXTURE_ALL_PASSED, "", 0);
        assert_eq!(result.output, "flutter test: 5 passed (00:05)\n");
        assert!(result.success);
    }

    #[test]
    fn test_failures() {
        let result = filter().compress(FIXTURE_FAILURES, "", 1);
        assert!(result
            .output
            .starts_with("flutter test: 3 passed, 2 failed"));
        assert!(result
            .output
            .contains("FAIL: Counter decrements below zero"));
        assert!(result
            .output
            .contains("FAIL: Counter toString formats correctly"));
        assert!(!result.success);
    }

    #[test]
    fn test_with_skipped() {
        let result = filter().compress(FIXTURE_WITH_SKIPPED, "", 0);
        assert!(result
            .output
            .starts_with("flutter test: 6 passed, 2 skipped"));
        assert!(result.success);
        // No FAIL blocks
        assert!(!result.output.contains("FAIL:"));
    }

    #[test]
    fn test_all_failed() {
        let result = filter().compress(FIXTURE_ALL_FAILED, "", 1);
        assert!(result
            .output
            .starts_with("flutter test: 0 passed, 3 failed"));
        assert_eq!(result.output.matches("FAIL:").count(), 3);
        assert!(!result.success);
    }

    #[test]
    fn test_mixed() {
        let result = filter().compress(FIXTURE_MIXED, "", 1);
        assert!(result.output.contains("6 passed"));
        assert!(result.output.contains("2 skipped"));
        assert!(result.output.contains("2 failed"));
        assert_eq!(result.output.matches("FAIL:").count(), 2);
    }

    #[test]
    fn test_empty() {
        let result = filter().compress(FIXTURE_EMPTY, "", 0);
        assert_eq!(result.output, "flutter test: no tests ran\n");
        assert!(result.success);
    }

    #[test]
    fn test_single_failure_multiline() {
        let result = filter().compress(FIXTURE_SINGLE_FAILURE, "", 1);
        assert!(result
            .output
            .contains("FAIL: JSON serialization round-trip"));
        // Multi-line expected/actual content should be preserved
        assert!(result.output.contains("\"name\": \"Alice\""));
        assert!(result.output.contains("\"age\": 30"));
        assert!(result.output.contains("\"age\": null"));
        assert!(result.output.contains("at test/json_test.dart:28"));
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
    fn test_failure_without_expected_actual() {
        // The timeout failure in all_failed has no Expected/Actual
        let result = filter().compress(FIXTURE_ALL_FAILED, "", 1);
        assert!(result.output.contains("FAIL: Login validates password"));
        assert!(result.output.contains("TimeoutException"));
    }

    #[test]
    fn test_stack_trace_filtered() {
        let result = filter().compress(FIXTURE_FAILURES, "", 1);
        // No package frames in output
        assert!(!result.output.contains("package:test_api"));
        assert!(!result.output.contains("package:flutter_test"));
        // App frame preserved
        assert!(result.output.contains("at test/counter_test.dart:42"));
        assert!(result.output.contains("at test/counter_test.dart:67"));
    }

    #[test]
    fn test_rerun_hints_stripped() {
        let result = filter().compress(FIXTURE_FAILURES, "", 1);
        assert!(!result.output.contains("To run this test again"));
    }

    #[test]
    fn test_chain_stack_traces_stripped() {
        let result = filter().compress(FIXTURE_SINGLE_FAILURE, "", 1);
        assert!(!result
            .output
            .contains("Consider enabling the flag chain-stack-traces"));
        assert!(!result.output.contains("dart test --chain-stack-traces"));
    }

    #[test]
    fn test_unparseable_passthrough() {
        let garbage = "This is not flutter test output\nJust random text\n";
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

    #[test]
    fn snapshot_with_skipped() {
        let result = filter().compress(FIXTURE_WITH_SKIPPED, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_all_failed() {
        let result = filter().compress(FIXTURE_ALL_FAILED, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_mixed() {
        let result = filter().compress(FIXTURE_MIXED, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_single_failure() {
        let result = filter().compress(FIXTURE_SINGLE_FAILURE, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_with_stderr() {
        let result = filter().compress(FIXTURE_FAILURES, "Build warning: unused import\n", 1);
        insta::assert_snapshot!(result.output);
    }
}
