use super::{CommandFilter, FilterResult};

pub struct FlutterAnalyzeFilter;

impl CommandFilter for FlutterAnalyzeFilter {
    fn name(&self) -> &'static str {
        "flutter analyze"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "analyze"
    }

    fn compress(&self, stdout: &str, stderr: &str, _exit_code: i32) -> FilterResult {
        // TODO: implement — group issues by severity, relative paths, skip preamble
        FilterResult::passthrough(stdout, stderr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_clean() {
        let input = include_str!("../../fixtures/flutter_analyze_clean.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert!(result.success);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn smoke_issues() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn smoke_errors_only() {
        let input = include_str!("../../fixtures/flutter_analyze_errors_only.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn smoke_warnings_infos() {
        let input = include_str!("../../fixtures/flutter_analyze_warnings_infos.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn smoke_ansi() {
        let input = include_str!("../../fixtures/flutter_analyze_ansi.txt");
        assert!(
            input.contains("\x1b["),
            "fixture must contain ANSI escape codes"
        );
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn smoke_empty() {
        let input = include_str!("../../fixtures/flutter_analyze_empty.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert!(result.output.is_empty());
    }

    #[test]
    fn smoke_single_issue() {
        let input = include_str!("../../fixtures/flutter_analyze_single_issue.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn smoke_many_issues() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn smoke_with_stderr() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "Some stderr content\n", 1);
        assert!(!result.output.is_empty());
    }
}
