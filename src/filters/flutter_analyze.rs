use super::common;
use super::{CommandFilter, FilterResult};

/// Bullet separator used by the Dart SDK error formatter on Unix/macOS.
const BULLET_SEP: &str = " \u{2022} ";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    fn label(&self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

#[derive(Debug)]
struct AnalyzeIssue {
    severity: Severity,
    message: String,
    location: String,
    rule: String,
}

struct IssueGroup {
    severity: Severity,
    message: String,
    rule: String,
    locations: Vec<String>,
}

pub struct FlutterAnalyzeFilter;

impl CommandFilter for FlutterAnalyzeFilter {
    fn name(&self) -> &'static str {
        "flutter analyze"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2 && cmd_parts[0] == "flutter" && cmd_parts[1] == "analyze"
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

        let cleaned = common::strip_ansi(stdout);
        let issues: Vec<AnalyzeIssue> = cleaned.lines().filter_map(parse_issue_line).collect();

        let mut output = String::new();

        if issues.is_empty() {
            if cleaned.contains("No issues found") {
                output.push_str("flutter analyze: ok\n");
            } else {
                // Unparseable output — pass through defensively
                let combined = format!("{}{}", stdout, stderr);
                return FilterResult {
                    output: combined.clone(),
                    input_tokens: input_len,
                    output_tokens: combined.len(),
                    success: exit_code == 0,
                };
            }
        } else {
            let (errors, warnings, infos) = count_by_severity(&issues);
            output.push_str(&format_summary(errors, warnings, infos));
            output.push('\n');

            let groups = group_issues(&issues);
            for group in &groups {
                output.push_str(&format_group(group));
                output.push('\n');
            }
        }

        let stderr_trimmed = stderr.trim();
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

fn parse_issue_line(line: &str) -> Option<AnalyzeIssue> {
    let parts: Vec<&str> = line.split(BULLET_SEP).collect();
    if parts.len() != 4 {
        return None;
    }

    let severity = match parts[0].trim() {
        "error" => Severity::Error,
        "warning" => Severity::Warning,
        "info" => Severity::Info,
        _ => return None,
    };

    Some(AnalyzeIssue {
        severity,
        message: parts[1].to_string(),
        location: parts[2].to_string(),
        rule: parts[3].trim().to_string(),
    })
}

/// Strip column number from a location: "lib/bar.dart:24:5" → "lib/bar.dart:24"
fn strip_column(location: &str) -> String {
    // Only strip if there are at least 2 colons (file:line:col)
    if location.matches(':').count() >= 2 {
        // rsplitn(2, ':') on "lib/bar.dart:24:5" yields ["5", "lib/bar.dart:24"]
        let parts: Vec<&str> = location.rsplitn(2, ':').collect();
        parts[1].to_string()
    } else {
        location.to_string()
    }
}

fn count_by_severity(issues: &[AnalyzeIssue]) -> (usize, usize, usize) {
    let mut errors = 0;
    let mut warnings = 0;
    let mut infos = 0;
    for issue in issues {
        match issue.severity {
            Severity::Error => errors += 1,
            Severity::Warning => warnings += 1,
            Severity::Info => infos += 1,
        }
    }
    (errors, warnings, infos)
}

fn format_summary(errors: usize, warnings: usize, infos: usize) -> String {
    let mut parts = Vec::new();
    if errors > 0 {
        parts.push(format!(
            "{} {}",
            errors,
            if errors == 1 { "error" } else { "errors" }
        ));
    }
    if warnings > 0 {
        parts.push(format!(
            "{} {}",
            warnings,
            if warnings == 1 { "warning" } else { "warnings" }
        ));
    }
    if infos > 0 {
        parts.push(format!("{} info", infos));
    }
    format!("flutter analyze: {}", parts.join(", "))
}

fn group_issues(issues: &[AnalyzeIssue]) -> Vec<IssueGroup> {
    let mut groups: Vec<IssueGroup> = Vec::new();

    for issue in issues {
        let location = strip_column(&issue.location);

        if let Some(group) = groups.iter_mut().find(|g| {
            g.severity == issue.severity && g.rule == issue.rule && g.message == issue.message
        }) {
            group.locations.push(location);
        } else {
            groups.push(IssueGroup {
                severity: issue.severity.clone(),
                message: issue.message.clone(),
                rule: issue.rule.clone(),
                locations: vec![location],
            });
        }
    }

    // Stable sort: errors first, then warnings, then info
    groups.sort_by(|a, b| a.severity.cmp(&b.severity));
    groups
}

fn format_group(group: &IssueGroup) -> String {
    let label = group.severity.label();
    let count = group.locations.len();

    // Errors always list all locations; info/warning truncate at 5
    let max_listed = if group.severity == Severity::Error {
        usize::MAX
    } else {
        5
    };

    if count == 1 {
        format!(
            "{}: {} ({}) at {}",
            label, group.message, group.rule, group.locations[0]
        )
    } else if count <= max_listed {
        let locs = group.locations.join(", ");
        format!(
            "{}: {} ({}) -- {} files: {}",
            label, group.message, group.rule, count, locs
        )
    } else {
        format!(
            "{}: {} ({}) -- {} files",
            label, group.message, group.rule, count
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean() {
        let input = include_str!("../../fixtures/flutter_analyze_clean.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert_eq!(result.output, "flutter analyze: ok\n");
        assert!(result.success);
        assert!(result.output_tokens < result.input_tokens);
    }

    #[test]
    fn test_mixed_issues_summary() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let first_line = result.output.lines().next().unwrap();
        assert_eq!(first_line, "flutter analyze: 3 errors, 3 warnings, 4 info");
    }

    #[test]
    fn test_mixed_issues_ordering() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let lines: Vec<&str> = result.output.lines().skip(1).collect();
        // Find first occurrence of each severity
        let first_error = lines.iter().position(|l| l.starts_with("error:"));
        let first_warning = lines.iter().position(|l| l.starts_with("warning:"));
        let first_info = lines.iter().position(|l| l.starts_with("info:"));
        assert!(first_error < first_warning);
        assert!(first_warning < first_info);
    }

    #[test]
    fn test_errors_only() {
        let input = include_str!("../../fixtures/flutter_analyze_errors_only.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let first_line = result.output.lines().next().unwrap();
        assert_eq!(first_line, "flutter analyze: 4 errors");
        assert!(!result.output.contains("warning"));
        assert!(!result.output.contains("info"));
    }

    #[test]
    fn test_warnings_infos() {
        let input = include_str!("../../fixtures/flutter_analyze_warnings_infos.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert!(result.success);
        assert!(!result.output.contains("error:"));
        let first_line = result.output.lines().next().unwrap();
        assert!(first_line.contains("3 warnings"));
        assert!(first_line.contains("3 info"));
    }

    #[test]
    fn test_ansi_same_as_plain() {
        let ansi = include_str!("../../fixtures/flutter_analyze_ansi.txt");
        let plain = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result_ansi = FlutterAnalyzeFilter.compress(ansi, "", 1);
        let result_plain = FlutterAnalyzeFilter.compress(plain, "", 1);
        assert_eq!(result_ansi.output, result_plain.output);
    }

    #[test]
    fn test_empty() {
        let input = include_str!("../../fixtures/flutter_analyze_empty.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        assert_eq!(result.output, "");
        assert!(result.success);
    }

    #[test]
    fn test_single_issue() {
        let input = include_str!("../../fixtures/flutter_analyze_single_issue.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        let first_line = result.output.lines().next().unwrap();
        assert_eq!(first_line, "flutter analyze: 1 error");
        // Single issue uses "at" not "-- N files"
        assert!(result.output.contains(" at "));
        assert!(!result.output.contains(" -- "));
    }

    #[test]
    fn test_dedup_count() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        // unused_import appears 10 times but should be grouped as "-- 10 files"
        let unused_lines: Vec<&str> = result
            .output
            .lines()
            .filter(|l| l.contains("unused_import"))
            .collect();
        assert_eq!(unused_lines.len(), 1, "unused_import should appear once");
        assert!(unused_lines[0].contains("10 files"), "should show 10 files");
    }

    #[test]
    fn test_dedup_locations_listed() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        // deprecated_member_use has 3 occurrences — should list all locations
        let depr_line = result
            .output
            .lines()
            .find(|l| l.contains("deprecated_member_use"))
            .expect("should have deprecated_member_use line");
        assert!(depr_line.contains("3 files:"));
        assert!(depr_line.contains("lib/legacy.dart:22"));
    }

    #[test]
    fn test_stderr_appended() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "Some stderr content\n", 1);
        assert!(result.output.contains("[stderr] Some stderr content"));
    }

    #[test]
    fn test_exit_code_success() {
        let input = include_str!("../../fixtures/flutter_analyze_clean.txt");
        assert!(FlutterAnalyzeFilter.compress(input, "", 0).success);
        assert!(!FlutterAnalyzeFilter.compress(input, "", 1).success);
    }

    #[test]
    fn test_compression_ratio() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        assert!(
            result.output_tokens < result.input_tokens,
            "output ({}) should be smaller than input ({})",
            result.output_tokens,
            result.input_tokens
        );
    }

    #[test]
    fn test_column_stripped() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        // Should have "lib/bar.dart:24" but not the column "lib/bar.dart:24:5"
        assert!(result.output.contains("lib/bar.dart:24"));
        assert!(!result.output.contains("lib/bar.dart:24:5"));
    }

    #[test]
    fn test_parse_issue_line() {
        let line =
            "   info \u{2022} Unused import \u{2022} lib/unused.dart:1:8 \u{2022} unused_import";
        let issue = parse_issue_line(line).expect("should parse");
        assert_eq!(issue.severity, Severity::Info);
        assert_eq!(issue.message, "Unused import");
        assert_eq!(issue.location, "lib/unused.dart:1:8");
        assert_eq!(issue.rule, "unused_import");
    }

    #[test]
    fn test_parse_issue_line_malformed() {
        assert!(parse_issue_line("not a valid line").is_none());
        assert!(parse_issue_line("only \u{2022} two bullets").is_none());
        assert!(parse_issue_line("").is_none());
    }

    #[test]
    fn test_strip_column() {
        assert_eq!(strip_column("lib/bar.dart:24:5"), "lib/bar.dart:24");
        assert_eq!(strip_column("lib/bar.dart:24"), "lib/bar.dart:24");
        assert_eq!(strip_column("nodelim"), "nodelim");
    }

    // --- Snapshot tests (insta) ---

    #[test]
    fn snapshot_clean() {
        let input = include_str!("../../fixtures/flutter_analyze_clean.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_issues() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_errors_only() {
        let input = include_str!("../../fixtures/flutter_analyze_errors_only.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_warnings_infos() {
        let input = include_str!("../../fixtures/flutter_analyze_warnings_infos.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 0);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_single_issue() {
        let input = include_str!("../../fixtures/flutter_analyze_single_issue.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_many_issues() {
        let input = include_str!("../../fixtures/flutter_analyze_many_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "", 1);
        insta::assert_snapshot!(result.output);
    }

    #[test]
    fn snapshot_with_stderr() {
        let input = include_str!("../../fixtures/flutter_analyze_issues.txt");
        let result = FlutterAnalyzeFilter.compress(input, "Some stderr content\n", 1);
        insta::assert_snapshot!(result.output);
    }
}
