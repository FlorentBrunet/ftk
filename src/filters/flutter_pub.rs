use super::{CommandFilter, FilterResult};

pub struct FlutterPubFilter;

impl CommandFilter for FlutterPubFilter {
    fn name(&self) -> &'static str {
        "flutter pub"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "pub"
    }

    fn compress(&self, stdout: &str, stderr: &str, _exit_code: i32) -> FilterResult {
        // TODO: implement — summary count of changed deps, skip unchanged
        FilterResult::passthrough(stdout, stderr)
    }
}
