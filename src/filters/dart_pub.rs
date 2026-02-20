use super::pub_common;
use super::{CommandFilter, FilterResult};

pub struct DartPubFilter;

impl CommandFilter for DartPubFilter {
    fn name(&self) -> &'static str {
        "dart pub"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "dart" && cmd_parts[1] == "pub"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        pub_common::compress_pub_output(stdout, stderr, exit_code, "dart pub")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_NO_CHANGES: &str = include_str!("../../fixtures/dart_pub_no_changes.txt");
    const FIXTURE_CHANGES: &str = include_str!("../../fixtures/dart_pub_changes.txt");

    fn filter() -> DartPubFilter {
        DartPubFilter
    }

    // -- Unit tests --

    #[test]
    fn test_no_changes() {
        let result = filter().compress(FIXTURE_NO_CHANGES, "", 0);
        assert_eq!(result.output, "dart pub: ok\n");
        assert!(result.success);
    }

    #[test]
    fn test_changes_prefix() {
        let result = filter().compress(FIXTURE_CHANGES, "", 0);
        assert!(result.output.starts_with("dart pub: "));
        assert!(result.output.contains("4 changed"));
    }

    #[test]
    fn test_passthrough_unknown() {
        let garbage = "Not pub output\nJust random text\n";
        let result = filter().compress(garbage, "", 0);
        assert_eq!(result.output, garbage);
        assert_eq!(result.input_tokens, result.output_tokens);
    }

    #[test]
    fn test_compression_ratio() {
        let result = filter().compress(FIXTURE_CHANGES, "", 0);
        assert!(
            result.output_tokens < result.input_tokens,
            "compressed ({}) should be smaller than input ({})",
            result.output_tokens,
            result.input_tokens,
        );
    }

    #[test]
    fn test_exit_code() {
        assert!(filter().compress(FIXTURE_NO_CHANGES, "", 0).success);
        assert!(!filter().compress(FIXTURE_NO_CHANGES, "", 1).success);
    }

    #[test]
    fn test_stderr_appended() {
        let result = filter().compress(FIXTURE_NO_CHANGES, "Some warning\n", 0);
        assert!(result.output.contains("[stderr] Some warning"));
    }

    // -- Snapshot tests --

    #[test]
    fn snapshot_no_changes() {
        let result = filter().compress(FIXTURE_NO_CHANGES, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_changes() {
        let result = filter().compress(FIXTURE_CHANGES, "", 0);
        insta::assert_snapshot!(result.output);
    }
}
