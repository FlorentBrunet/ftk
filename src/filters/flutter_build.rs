use super::{CommandFilter, FilterResult};

pub struct FlutterBuildFilter;

impl CommandFilter for FlutterBuildFilter {
    fn name(&self) -> &'static str {
        "flutter build"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "build"
    }

    fn compress(&self, stdout: &str, stderr: &str, _exit_code: i32) -> FilterResult {
        // TODO: implement — strip gradle/xcode build logs, keep only final status + errors
        FilterResult::passthrough(stdout, stderr)
    }
}
