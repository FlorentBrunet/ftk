use super::common;
use super::{CommandFilter, FilterResult};

pub struct FlutterDoctorFilter;

impl CommandFilter for FlutterDoctorFilter {
    fn name(&self) -> &'static str {
        "flutter doctor"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "doctor"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        let input_len = stdout.len() + stderr.len();

        if stdout.trim().is_empty() && stderr.trim().is_empty() {
            return FilterResult {
                output: String::new(),
                input_tokens: input_len,
                output_tokens: 0,
                success: exit_code == 0,
            };
        }

        // Detect --machine JSON output: passthrough
        let trimmed_stdout = stdout.trim_start();
        if trimmed_stdout.starts_with("[{") || trimmed_stdout.starts_with('{') {
            let output = format!("{}{}", stdout, stderr);
            return FilterResult {
                output_tokens: output.len(),
                output,
                input_tokens: input_len,
                success: exit_code == 0,
            };
        }

        let cleaned = common::strip_ansi(stdout);
        let sections = parse_sections(&cleaned);

        // No section markers found: passthrough
        if sections.is_empty() {
            let output = format!("{}{}", stdout, stderr);
            return FilterResult {
                output_tokens: output.len(),
                output,
                input_tokens: input_len,
                success: exit_code == 0,
            };
        }

        let issue_count = sections
            .iter()
            .filter(|s| !matches!(s.status, SectionStatus::Passing))
            .count();

        let mut output = String::new();

        // Summary line
        if issue_count == 0 {
            output.push_str("flutter doctor: ok\n");
        } else {
            output.push_str(&format!(
                "flutter doctor: {} {}\n",
                issue_count,
                if issue_count == 1 { "issue" } else { "issues" }
            ));
        }

        // Section lines
        for section in &sections {
            output.push_str(&section.header);
            output.push('\n');

            if !matches!(section.status, SectionStatus::Passing) {
                for issue in &section.issues {
                    output.push_str(&format!("    {}\n", issue));
                }
                for detail in &section.details {
                    output.push_str(&format!("    {}\n", detail));
                }
            }
        }

        // Stderr
        let stderr_clean = common::strip_ansi(stderr);
        let stderr_trimmed = stderr_clean.trim();
        if !stderr_trimmed.is_empty() {
            output.push_str(&format!("[stderr] {}\n", stderr_trimmed));
        }

        FilterResult {
            input_tokens: input_len,
            output_tokens: output.len(),
            output,
            success: exit_code == 0,
        }
    }
}

#[derive(Debug, PartialEq)]
enum SectionStatus {
    Passing,
    Warning,
}

struct DoctorSection {
    status: SectionStatus,
    header: String,
    issues: Vec<String>,
    details: Vec<String>,
}

/// Parse flutter doctor output into sections.
/// Each section starts with a line containing [✓], [!], [✗], or [-].
fn parse_sections(input: &str) -> Vec<DoctorSection> {
    let mut sections: Vec<DoctorSection> = Vec::new();

    for line in input.lines() {
        let trimmed = line.trim();

        // Skip header line ("Doctor summary...")
        if trimmed.starts_with("Doctor summary") {
            continue;
        }

        // Skip summary/footer lines
        if trimmed.starts_with("! Doctor found")
            || trimmed.starts_with("• No issues found")
            || trimmed.starts_with("No issues found")
        {
            continue;
        }

        // Skip ultra-verbose trace lines: [ +14 ms], [  +123 ms]
        if is_trace_line(trimmed) {
            continue;
        }

        // Skip empty lines
        if trimmed.is_empty() {
            continue;
        }

        // Section header: [✓], [!], [✗], [-]
        if is_section_header(trimmed) {
            let status = if trimmed.starts_with("[✓]") || trimmed.starts_with("[-]") {
                SectionStatus::Passing
            } else {
                SectionStatus::Warning
            };
            sections.push(DoctorSection {
                status,
                header: trimmed.to_string(),
                issues: Vec::new(),
                details: Vec::new(),
            });
            continue;
        }

        // Indented line under a section
        if let Some(section) = sections.last_mut() {
            if trimmed.starts_with('✗') {
                section.issues.push(trimmed.to_string());
            } else if trimmed.starts_with('•') {
                section.details.push(trimmed.to_string());
            }
            // Other indented lines (URLs, "Run ...", "See ...", plugin links) are stripped
        }
    }

    sections
}

/// Check if a line is a section header: [✓], [!], [✗], [-]
fn is_section_header(line: &str) -> bool {
    line.starts_with("[✓]")
        || line.starts_with("[!]")
        || line.starts_with("[✗]")
        || line.starts_with("[-]")
}

/// Check if a line is an ultra-verbose trace line: [ +14 ms], [  +123 ms]
fn is_trace_line(line: &str) -> bool {
    if let Some(rest) = line.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let inside = rest[..end].trim();
            return inside.starts_with('+') && inside.ends_with("ms");
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_OK: &str = include_str!("../../fixtures/flutter_doctor_ok.txt");
    const FIXTURE_ISSUES: &str = include_str!("../../fixtures/flutter_doctor_issues.txt");
    const FIXTURE_VERBOSE_OK: &str = include_str!("../../fixtures/flutter_doctor_verbose_ok.txt");
    const FIXTURE_VERBOSE_ISSUES: &str =
        include_str!("../../fixtures/flutter_doctor_verbose_issues.txt");
    const FIXTURE_EMPTY: &str = include_str!("../../fixtures/flutter_doctor_empty.txt");

    fn filter() -> FlutterDoctorFilter {
        FlutterDoctorFilter
    }

    // -- Unit tests --

    #[test]
    fn test_ok() {
        let result = filter().compress(FIXTURE_OK, "", 0);
        assert!(result.output.starts_with("flutter doctor: ok\n"));
        assert!(result.success);
    }

    #[test]
    fn test_issues_summary() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        let first_line = result.output.lines().next().unwrap();
        assert_eq!(first_line, "flutter doctor: 2 issues");
        assert!(!result.success);
    }

    #[test]
    fn test_section_headers_kept() {
        let result = filter().compress(FIXTURE_OK, "", 0);
        assert!(result.output.contains("[✓] Flutter"));
        assert!(result.output.contains("[✓] Android toolchain"));
        assert!(result.output.contains("[✓] Xcode"));
    }

    #[test]
    fn test_issue_lines_kept() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        assert!(result
            .output
            .contains("✗ cmdline-tools component is missing"));
        assert!(result.output.contains("✗ Android license status unknown."));
        assert!(result
            .output
            .contains("✗ Unable to find bundled Java version."));
    }

    #[test]
    fn test_issue_context_stripped() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        // URLs and "Run ..." lines under issues should be stripped
        assert!(!result.output.contains("Run `path/to/sdkmanager"));
        assert!(!result.output.contains("See https://"));
    }

    #[test]
    fn test_passing_details_stripped() {
        let result = filter().compress(FIXTURE_VERBOSE_OK, "", 0);
        // Detail bullets under passing sections should be stripped
        assert!(!result.output.contains("• Flutter version"));
        assert!(!result.output.contains("• Android SDK at"));
        assert!(!result.output.contains("• Xcode at"));
    }

    #[test]
    fn test_failing_details_kept() {
        let result = filter().compress(FIXTURE_VERBOSE_ISSUES, "", 1);
        // Detail bullets under failing [!] sections should be kept
        assert!(result.output.contains("• Android SDK at"));
        assert!(result.output.contains("• Android Studio at"));
    }

    #[test]
    fn test_header_stripped() {
        let result = filter().compress(FIXTURE_OK, "", 0);
        assert!(!result.output.contains("Doctor summary"));
    }

    #[test]
    fn test_summary_footer_stripped() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        assert!(!result.output.contains("Doctor found issues"));
        let result_ok = filter().compress(FIXTURE_OK, "", 0);
        assert!(!result_ok.output.contains("No issues found"));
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
        let garbage = "Not flutter doctor output\nJust random text\n";
        let result = filter().compress(garbage, "", 0);
        assert_eq!(result.output, garbage);
        assert_eq!(result.input_tokens, result.output_tokens);
    }

    #[test]
    fn test_machine_json_passthrough() {
        let json = r#"[{"name":"Flutter","installed":true}]"#;
        let result = filter().compress(json, "", 0);
        assert_eq!(result.output, json);
    }

    #[test]
    fn test_compression_ratio() {
        let result = filter().compress(FIXTURE_VERBOSE_OK, "", 0);
        assert!(
            result.output_tokens < result.input_tokens,
            "compressed ({}) should be smaller than input ({})",
            result.output_tokens,
            result.input_tokens,
        );
    }

    #[test]
    fn test_exit_code() {
        assert!(filter().compress(FIXTURE_OK, "", 0).success);
        assert!(!filter().compress(FIXTURE_OK, "", 1).success);
    }

    #[test]
    fn test_stderr_appended() {
        let result = filter().compress(FIXTURE_OK, "Some warning\n", 0);
        assert!(result.output.contains("[stderr] Some warning"));
    }

    #[test]
    fn test_trace_lines_stripped() {
        let input = "[✓] Flutter (stable)\n[ +14 ms] executing: /usr/bin/xcode-select\n[  +123 ms] Exit code 0\n[✓] Xcode (16.2)\n• No issues found!\n";
        let result = filter().compress(input, "", 0);
        assert!(!result.output.contains("executing"));
        assert!(!result.output.contains("+14 ms"));
        assert!(!result.output.contains("Exit code"));
        assert!(result.output.contains("[✓] Flutter"));
        assert!(result.output.contains("[✓] Xcode"));
    }

    #[test]
    fn test_is_trace_line() {
        assert!(is_trace_line("[ +14 ms] executing: /usr/bin/xcode-select"));
        assert!(is_trace_line("[  +123 ms] Exit code 0"));
        assert!(is_trace_line("[+2 ms] something"));
        assert!(!is_trace_line("[✓] Flutter (stable)"));
        assert!(!is_trace_line("[!] Android toolchain"));
        assert!(!is_trace_line("just a regular line"));
    }

    // -- Snapshot tests --

    #[test]
    fn snapshot_ok() {
        let result = filter().compress(FIXTURE_OK, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_issues() {
        let result = filter().compress(FIXTURE_ISSUES, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_verbose_ok() {
        let result = filter().compress(FIXTURE_VERBOSE_OK, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_verbose_issues() {
        let result = filter().compress(FIXTURE_VERBOSE_ISSUES, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_empty() {
        let result = filter().compress(FIXTURE_EMPTY, "", 0);
        insta::assert_snapshot!(result.output);
    }
}
