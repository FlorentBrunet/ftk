use super::pub_common;
use super::{CommandFilter, FilterResult};

pub struct FlutterPubFilter;

impl CommandFilter for FlutterPubFilter {
    fn name(&self) -> &'static str {
        "flutter pub"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "pub"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        pub_common::compress_pub_output(stdout, stderr, exit_code, "flutter pub")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_NO_CHANGES: &str = include_str!("../../fixtures/flutter_pub_no_changes.txt");
    const FIXTURE_CHANGES: &str = include_str!("../../fixtures/flutter_pub_changes.txt");
    const FIXTURE_UPGRADE: &str = include_str!("../../fixtures/flutter_pub_upgrade.txt");
    const FIXTURE_CONFLICT: &str = include_str!("../../fixtures/flutter_pub_conflict.txt");
    const FIXTURE_EMPTY: &str = include_str!("../../fixtures/flutter_pub_empty.txt");

    fn filter() -> FlutterPubFilter {
        FlutterPubFilter
    }

    // -- Unit tests --

    #[test]
    fn test_no_changes() {
        let result = filter().compress(FIXTURE_NO_CHANGES, "", 0);
        assert_eq!(result.output, "flutter pub: ok\n");
        assert!(result.success);
    }

    #[test]
    fn test_changes_summary() {
        let result = filter().compress(FIXTURE_CHANGES, "", 0);
        assert_eq!(result.output, "flutter pub: 7 changed (+4 >2 -1)\n");
        assert!(result.success);
    }

    #[test]
    fn test_upgrade_with_overrides_and_outdated() {
        let result = filter().compress(FIXTURE_UPGRADE, "", 0);
        assert!(result.output.contains("flutter pub: 3 changed (>3)"));
        assert!(result.output.contains("1 overridden"));
        assert!(result.output.contains("3 outdated"));
    }

    #[test]
    fn test_conflict_failure() {
        let result = filter().compress(FIXTURE_CONFLICT, "", 1);
        assert!(result.output.starts_with("flutter pub: FAILED\n"));
        assert!(result.output.contains("version solving failed"));
        assert!(!result.success);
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

    #[test]
    fn test_change_lines_stripped() {
        let result = filter().compress(FIXTURE_CHANGES, "", 0);
        // Individual change lines should NOT appear in output
        assert!(!result.output.contains("async 2.10.0"));
        assert!(!result.output.contains("boolean_selector"));
    }

    #[test]
    fn test_resolving_header_stripped() {
        let result = filter().compress(FIXTURE_CHANGES, "", 0);
        assert!(!result.output.contains("Resolving dependencies"));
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

    #[test]
    fn snapshot_upgrade() {
        let result = filter().compress(FIXTURE_UPGRADE, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_conflict() {
        let result = filter().compress(FIXTURE_CONFLICT, "", 1);
        insta::assert_snapshot!(result.output);
    }
}
