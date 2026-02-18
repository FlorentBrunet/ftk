use super::{CommandFilter, FilterResult};

pub struct BuildRunnerFilter;

impl CommandFilter for BuildRunnerFilter {
    fn name(&self) -> &'static str {
        "build_runner"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        // Match: dart run build_runner build/watch/...
        if cmd_parts.len() >= 3
            && cmd_parts[0] == "dart"
            && cmd_parts[1] == "run"
            && cmd_parts[2] == "build_runner"
        {
            return true;
        }
        // Match: flutter pub run build_runner build/watch/...
        if cmd_parts.len() >= 4
            && cmd_parts[0] == "flutter"
            && cmd_parts[1] == "pub"
            && cmd_parts[2] == "run"
            && cmd_parts[3] == "build_runner"
        {
            return true;
        }
        false
    }

    fn compress(&self, stdout: &str, stderr: &str, _exit_code: i32) -> FilterResult {
        // TODO: implement — strip [INFO]/[FINE] lines, keep only summary + errors
        FilterResult::passthrough(stdout, stderr)
    }
}
