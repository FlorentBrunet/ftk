use super::common;
use super::FilterResult;

/// Bullet separator used by the Dart SDK error formatter on Unix/macOS.
const BULLET_SEP: &str = " \u{2022} ";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub(super) fn label(&self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

#[derive(Debug)]
pub(super) struct AnalyzeIssue {
    pub(super) severity: Severity,
    pub(super) message: String,
    pub(super) location: String,
    pub(super) rule: String,
}

struct IssueGroup {
    severity: Severity,
    message: String,
    rule: String,
    locations: Vec<String>,
}

/// Shared compression pipeline for `flutter analyze` and `dart analyze`.
///
/// Both commands use the Dart SDK error formatter and produce identical output.
/// The only difference is the `command_prefix` used in the compressed summary.
pub(super) fn compress_analyze_output(
    stdout: &str,
    stderr: &str,
    exit_code: i32,
    command_prefix: &str,
) -> FilterResult {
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
            output.push_str(&format!("{}: ok\n", command_prefix));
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
        output.push_str(&format_summary(errors, warnings, infos, command_prefix));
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

pub(super) fn parse_issue_line(line: &str) -> Option<AnalyzeIssue> {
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
pub(super) fn strip_column(location: &str) -> String {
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

fn format_summary(errors: usize, warnings: usize, infos: usize, command_prefix: &str) -> String {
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
    format!("{}: {}", command_prefix, parts.join(", "))
}

fn group_issues(issues: &[AnalyzeIssue]) -> Vec<IssueGroup> {
    let mut groups: Vec<IssueGroup> = Vec::new();

    for issue in issues {
        let location = strip_column(&issue.location);

        if let Some(group) = groups.iter_mut().find(|g| {
            g.severity == issue.severity && g.rule == issue.rule && g.message == issue.message
        }) {
            if !group.locations.contains(&location) {
                group.locations.push(location);
            }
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
}
