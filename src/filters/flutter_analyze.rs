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
