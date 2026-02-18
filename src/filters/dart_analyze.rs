use super::{CommandFilter, FilterResult};

pub struct DartAnalyzeFilter;

impl CommandFilter for DartAnalyzeFilter {
    fn name(&self) -> &'static str {
        "dart analyze"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "dart" && cmd_parts[1] == "analyze"
    }

    fn compress(&self, stdout: &str, stderr: &str, _exit_code: i32) -> FilterResult {
        // TODO: implement — similar to flutter analyze, group by severity
        FilterResult::passthrough(stdout, stderr)
    }
}
