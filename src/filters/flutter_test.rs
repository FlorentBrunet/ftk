use super::{CommandFilter, FilterResult};

pub struct FlutterTestFilter;

impl CommandFilter for FlutterTestFilter {
    fn name(&self) -> &'static str {
        "flutter test"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "test"
    }

    fn compress(&self, stdout: &str, stderr: &str, _exit_code: i32) -> FilterResult {
        // TODO: implement — parse test summary, keep only failures with file:line
        FilterResult::passthrough(stdout, stderr)
    }
}
