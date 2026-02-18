use super::{CommandFilter, FilterResult};

pub struct FlutterDoctorFilter;

impl CommandFilter for FlutterDoctorFilter {
    fn name(&self) -> &'static str {
        "flutter doctor"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "doctor"
    }

    fn compress(&self, stdout: &str, stderr: &str, _exit_code: i32) -> FilterResult {
        // TODO: implement — keep only status symbols + section names + issues
        FilterResult::passthrough(stdout, stderr)
    }
}
