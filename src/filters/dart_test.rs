use super::{CommandFilter, FilterResult};

pub struct DartTestFilter;

impl CommandFilter for DartTestFilter {
    fn name(&self) -> &'static str {
        "dart test"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "dart" && cmd_parts[1] == "test"
    }

    fn compress(&self, stdout: &str, stderr: &str, _exit_code: i32) -> FilterResult {
        // TODO: implement — same strategy as flutter test
        FilterResult::passthrough(stdout, stderr)
    }
}
