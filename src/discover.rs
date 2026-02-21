use std::collections::HashMap;
use std::io::BufRead;
use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;

use crate::categories::command_category;
use crate::filters::FilterRegistry;
use crate::output::Style;

// ---------------------------------------------------------------------------
// JSONL serde structs (minimal — only fields we need)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct TranscriptEntry {
    #[serde(rename = "type", default)]
    entry_type: String,
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Vec<ContentBlock>,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum ContentBlock {
    #[serde(rename = "tool_use")]
    ToolUse {
        #[serde(default)]
        name: String,
        #[serde(default)]
        input: ToolInput,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize, Default)]
struct ToolInput {
    #[serde(default)]
    command: String,
}

// ---------------------------------------------------------------------------
// Scan results
// ---------------------------------------------------------------------------

struct MissedCommand {
    category: String,
    has_filter: bool,
}

struct ScanResult {
    sessions_scanned: usize,
    total_commands: usize,
    missed: Vec<MissedCommand>,
}

struct CategoryStats {
    category: String,
    count: usize,
    has_filter: bool,
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Handle the `ftk discover` subcommand.
///
/// Scans Claude Code session transcripts for flutter/dart commands
/// that were not intercepted by FTK, estimating missed savings.
pub fn run(args: &[String]) -> Result<()> {
    let scan_all = args.iter().any(|a| a == "--all");
    let since_days = parse_since_days(args).unwrap_or(30);

    let files = collect_session_files(scan_all)?;
    let cutoff = Utc::now() - Duration::days(i64::from(since_days));

    let result = scan_sessions(&files, cutoff);

    let cfg = crate::config::load();
    let style = Style::new(cfg.display.colors);

    print!("{}", format_output(&result, since_days, &style));
    Ok(())
}

/// Parse `--since N` from args.
fn parse_since_days(args: &[String]) -> Option<u32> {
    args.windows(2)
        .find(|w| w[0] == "--since")
        .and_then(|w| w[1].parse().ok())
}

// ---------------------------------------------------------------------------
// File collection
// ---------------------------------------------------------------------------

fn claude_projects_dir() -> Result<PathBuf> {
    let home = dirs::home_dir().context("could not determine home directory")?;
    Ok(home.join(".claude").join("projects"))
}

fn current_project_dir() -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("could not determine current directory")?;
    let dir_name = cwd.to_string_lossy().replace('/', "-");
    claude_projects_dir().map(|d| d.join(dir_name))
}

fn collect_session_files(scan_all: bool) -> Result<Vec<PathBuf>> {
    let base = claude_projects_dir()?;
    if !base.exists() {
        return Ok(Vec::new());
    }

    let dirs: Vec<PathBuf> = if scan_all {
        std::fs::read_dir(&base)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect()
    } else {
        let proj = current_project_dir()?;
        if proj.exists() {
            vec![proj]
        } else {
            Vec::new()
        }
    };

    let mut files = Vec::new();
    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "jsonl") {
                    files.push(path);
                }
            }
        }
    }
    Ok(files)
}

// ---------------------------------------------------------------------------
// Scanning
// ---------------------------------------------------------------------------

fn scan_sessions(files: &[PathBuf], cutoff: DateTime<Utc>) -> ScanResult {
    let registry = FilterRegistry::new();
    let mut result = ScanResult {
        sessions_scanned: 0,
        total_commands: 0,
        missed: Vec::new(),
    };

    for file in files {
        // Skip files older than cutoff (mtime optimization)
        if let Ok(meta) = file.metadata() {
            if let Ok(modified) = meta.modified() {
                let mtime: DateTime<Utc> = modified.into();
                if mtime < cutoff {
                    continue;
                }
            }
        }

        result.sessions_scanned += 1;
        let Ok(reader) = std::fs::File::open(file).map(std::io::BufReader::new) else {
            continue;
        };

        for line in reader.lines() {
            let Ok(line) = line else { continue };
            scan_line(&line, cutoff, &registry, &mut result);
        }
    }

    result
}

fn scan_line(
    line: &str,
    cutoff: DateTime<Utc>,
    registry: &FilterRegistry,
    result: &mut ScanResult,
) {
    let Ok(entry) = serde_json::from_str::<TranscriptEntry>(line) else {
        return;
    };

    if entry.entry_type != "assistant" {
        return;
    }

    // Check timestamp cutoff (include entry if timestamp can't be parsed — conservative)
    if let Ok(ts) = DateTime::parse_from_rfc3339(&entry.timestamp) {
        if ts < cutoff {
            return;
        }
    }

    let Some(message) = entry.message else {
        return;
    };

    for block in &message.content {
        if let ContentBlock::ToolUse { name, input } = block {
            if name != "Bash" {
                continue;
            }

            let Some(flutter_cmd) = extract_flutter_dart_cmd(&input.command) else {
                continue;
            };

            result.total_commands += 1;

            let base = command_before_pipe(flutter_cmd);
            let parts: Vec<&str> = base.split_whitespace().collect();
            let has_filter = registry.find_filter(&parts).is_some();
            let category = command_category(base);

            result.missed.push(MissedCommand {
                category,
                has_filter,
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Command detection
// ---------------------------------------------------------------------------

/// Extract the flutter/dart portion of a command if it's a missed opportunity.
/// Returns None if the command is ftk-prefixed, not flutter/dart, or empty.
fn extract_flutter_dart_cmd(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return None;
    }

    // Skip if already using ftk
    if trimmed.starts_with("ftk ") || trimmed.contains("/ftk ") {
        return None;
    }

    let cmd = strip_env_prefix(trimmed);
    let first_word = cmd.split_whitespace().next()?;

    if first_word == "flutter" || first_word == "dart" {
        Some(cmd)
    } else {
        None
    }
}

/// Strip leading environment variable assignments from a command.
/// `"FOO=bar flutter test"` → `"flutter test"`
fn strip_env_prefix(cmd: &str) -> &str {
    let mut remaining = cmd;
    loop {
        let trimmed = remaining.trim_start();
        if let Some(eq_pos) = trimmed.find('=') {
            let before_eq = &trimmed[..eq_pos];
            if !before_eq.is_empty()
                && before_eq
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                && before_eq
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            {
                // Skip past the value (next whitespace)
                if let Some(space_pos) = trimmed.find(' ') {
                    remaining = &trimmed[space_pos..];
                    continue;
                }
            }
        }
        return remaining.trim_start();
    }
}

/// Extract the command portion before any pipe or chain operator.
fn command_before_pipe(cmd: &str) -> &str {
    cmd.split('|')
        .next()
        .unwrap_or(cmd)
        .split("&&")
        .next()
        .unwrap_or(cmd)
        .trim()
}

// ---------------------------------------------------------------------------
// Output formatting
// ---------------------------------------------------------------------------

fn format_output(result: &ScanResult, since_days: u32, style: &Style) -> String {
    let mut out = String::new();

    out.push_str(&style.bold("FTK Discover"));
    out.push('\n');
    out.push_str(&style.dim("═══════════════════════════════════════════════════════════"));
    out.push('\n');

    if result.sessions_scanned == 0 {
        out.push_str("\nNo Claude Code sessions found for this project.\n");
        out.push_str("Run some flutter/dart commands with Claude Code first.\n");
        return out;
    }

    out.push_str(&format!(
        "\nScanned: {} session{}, {} flutter/dart command{} (last {} day{})\n",
        result.sessions_scanned,
        if result.sessions_scanned != 1 {
            "s"
        } else {
            ""
        },
        result.total_commands,
        if result.total_commands != 1 { "s" } else { "" },
        since_days,
        if since_days != 1 { "s" } else { "" },
    ));

    if result.missed.is_empty() {
        out.push_str("\nNo missed flutter/dart commands found. FTK is catching everything!\n");
        return out;
    }

    let (optimizable, no_filter) = aggregate_by_category(&result.missed);

    if !optimizable.is_empty() {
        out.push_str(&format!(
            "\n{}\n",
            style.bold("Optimizable (FTK filter available):")
        ));
        for stat in &optimizable {
            out.push_str(&format!(
                "  {:<24} {} command{}\n",
                stat.category,
                style.green(&stat.count.to_string()),
                if stat.count != 1 { "s" } else { "" },
            ));
        }
    }

    if !no_filter.is_empty() {
        out.push_str(&format!("\n{}\n", style.bold("No filter yet:")));
        for stat in &no_filter {
            out.push_str(&format!(
                "  {:<24} {} command{}\n",
                stat.category,
                style.dim(&stat.count.to_string()),
                if stat.count != 1 { "s" } else { "" },
            ));
        }
    }

    let total_optimizable: usize = optimizable.iter().map(|s| s.count).sum();
    if total_optimizable > 0 {
        out.push_str(&format!(
            "\nTotal: {} command{} could have been optimized by FTK.\n",
            style.bold_green(&total_optimizable.to_string()),
            if total_optimizable != 1 { "s" } else { "" },
        ));
    }

    out.push_str(&format!(
        "\n{}\n",
        style.dim("Tip: run `ftk init --global` to install PATH shims.")
    ));

    out
}

fn aggregate_by_category(missed: &[MissedCommand]) -> (Vec<CategoryStats>, Vec<CategoryStats>) {
    let mut groups: HashMap<String, (usize, bool)> = HashMap::new();
    for cmd in missed {
        let entry = groups
            .entry(cmd.category.clone())
            .or_insert((0, cmd.has_filter));
        entry.0 += 1;
    }

    let mut optimizable: Vec<CategoryStats> = Vec::new();
    let mut no_filter: Vec<CategoryStats> = Vec::new();

    for (category, (count, has_filter)) in groups {
        let stat = CategoryStats {
            category,
            count,
            has_filter,
        };
        if has_filter {
            optimizable.push(stat);
        } else {
            no_filter.push(stat);
        }
    }

    optimizable.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.category.cmp(&b.category))
    });
    no_filter.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.category.cmp(&b.category))
    });

    (optimizable, no_filter)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // -- Serde parsing --

    #[test]
    fn test_parse_bash_tool_use() {
        let json = r#"{"type":"assistant","timestamp":"2026-02-15T10:00:00Z","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"flutter test"}}]}}"#;
        let entry: TranscriptEntry = serde_json::from_str(json).unwrap();
        assert_eq!(entry.entry_type, "assistant");
        let msg = entry.message.unwrap();
        assert_eq!(msg.content.len(), 1);
        if let ContentBlock::ToolUse { name, input } = &msg.content[0] {
            assert_eq!(name, "Bash");
            assert_eq!(input.command, "flutter test");
        } else {
            panic!("expected ToolUse");
        }
    }

    #[test]
    fn test_parse_text_block_skipped() {
        let json = r#"{"type":"assistant","timestamp":"2026-02-15T10:00:00Z","message":{"content":[{"type":"text","text":"hello"}]}}"#;
        let entry: TranscriptEntry = serde_json::from_str(json).unwrap();
        let msg = entry.message.unwrap();
        assert!(matches!(msg.content[0], ContentBlock::Other));
    }

    #[test]
    fn test_parse_malformed_skipped() {
        let result = serde_json::from_str::<TranscriptEntry>("not valid json");
        assert!(result.is_err());
    }

    // -- Command detection --

    #[test]
    fn test_detect_flutter_test() {
        assert_eq!(
            extract_flutter_dart_cmd("flutter test lib/foo.dart"),
            Some("flutter test lib/foo.dart")
        );
    }

    #[test]
    fn test_detect_dart_analyze() {
        assert_eq!(
            extract_flutter_dart_cmd("dart analyze"),
            Some("dart analyze")
        );
    }

    #[test]
    fn test_skip_ftk_prefixed() {
        assert_eq!(extract_flutter_dart_cmd("ftk flutter test"), None);
    }

    #[test]
    fn test_skip_non_flutter() {
        assert_eq!(extract_flutter_dart_cmd("git status"), None);
    }

    #[test]
    fn test_detect_env_prefix() {
        assert_eq!(
            extract_flutter_dart_cmd("FLUTTER_TEST=1 flutter test"),
            Some("flutter test")
        );
    }

    #[test]
    fn test_detect_empty() {
        assert_eq!(extract_flutter_dart_cmd(""), None);
    }

    #[test]
    fn test_command_before_pipe() {
        assert_eq!(
            command_before_pipe("flutter test 2>&1 | grep FAIL"),
            "flutter test 2>&1"
        );
        assert_eq!(
            command_before_pipe("flutter clean && flutter pub get"),
            "flutter clean"
        );
        assert_eq!(command_before_pipe("flutter test"), "flutter test");
    }

    #[test]
    fn test_strip_env_prefix_multiple() {
        assert_eq!(
            strip_env_prefix("FOO=bar BAZ=qux flutter test"),
            "flutter test"
        );
    }

    // -- Scan with fixtures --

    fn scan_fixture(fixture: &str) -> ScanResult {
        let registry = FilterRegistry::new();
        let cutoff = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut result = ScanResult {
            sessions_scanned: 1,
            total_commands: 0,
            missed: Vec::new(),
        };
        for line in fixture.lines() {
            scan_line(line, cutoff, &registry, &mut result);
        }
        result
    }

    #[test]
    fn test_scan_mixed() {
        let fixture = include_str!("../fixtures/discover_session_mixed.jsonl");
        let result = scan_fixture(fixture);
        // flutter test, flutter analyze, dart analyze, flutter create,
        // flutter test (piped), dart pub, flutter build = 7 missed
        // ftk flutter test is skipped, git status is skipped, Read is skipped
        assert_eq!(result.total_commands, 7);
        let optimizable: Vec<_> = result.missed.iter().filter(|m| m.has_filter).collect();
        let no_filter: Vec<_> = result.missed.iter().filter(|m| !m.has_filter).collect();
        assert!(!optimizable.is_empty());
        assert!(!no_filter.is_empty()); // flutter create has no filter
    }

    #[test]
    fn test_scan_empty() {
        let fixture = include_str!("../fixtures/discover_session_empty.jsonl");
        let result = scan_fixture(fixture);
        assert_eq!(result.total_commands, 0);
        assert!(result.missed.is_empty());
    }

    #[test]
    fn test_scan_all_intercepted() {
        let fixture = include_str!("../fixtures/discover_session_all_intercepted.jsonl");
        let result = scan_fixture(fixture);
        assert_eq!(result.total_commands, 0);
        assert!(result.missed.is_empty());
    }

    #[test]
    fn test_scan_timestamp_filtering() {
        // Use a cutoff that's after the fixture timestamps (2026-02-15)
        let registry = FilterRegistry::new();
        let cutoff = DateTime::parse_from_rfc3339("2026-02-16T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let fixture = include_str!("../fixtures/discover_session_mixed.jsonl");
        let mut result = ScanResult {
            sessions_scanned: 1,
            total_commands: 0,
            missed: Vec::new(),
        };
        for line in fixture.lines() {
            scan_line(line, cutoff, &registry, &mut result);
        }
        // All entries are from 2026-02-15 which is before the cutoff
        assert_eq!(result.total_commands, 0);
    }

    // -- Output formatting --

    #[test]
    fn test_format_no_sessions() {
        let result = ScanResult {
            sessions_scanned: 0,
            total_commands: 0,
            missed: Vec::new(),
        };
        let output = format_output(&result, 30, &Style::plain());
        assert!(output.contains("No Claude Code sessions found"));
    }

    #[test]
    fn test_format_no_missed() {
        let result = ScanResult {
            sessions_scanned: 3,
            total_commands: 0,
            missed: Vec::new(),
        };
        let output = format_output(&result, 30, &Style::plain());
        assert!(output.contains("Scanned: 3 sessions"));
        assert!(output.contains("catching everything"));
    }

    #[test]
    fn test_format_with_missed() {
        let result = ScanResult {
            sessions_scanned: 5,
            total_commands: 10,
            missed: vec![
                MissedCommand {
                    category: "flutter test".into(),
                    has_filter: true,
                },
                MissedCommand {
                    category: "flutter test".into(),
                    has_filter: true,
                },
                MissedCommand {
                    category: "flutter test".into(),
                    has_filter: true,
                },
                MissedCommand {
                    category: "dart analyze".into(),
                    has_filter: true,
                },
                MissedCommand {
                    category: "flutter create".into(),
                    has_filter: false,
                },
            ],
        };
        let output = format_output(&result, 30, &Style::plain());
        assert!(output.contains("Scanned: 5 sessions"));
        assert!(output.contains("flutter test"));
        assert!(output.contains("3 commands"));
        assert!(output.contains("dart analyze"));
        assert!(output.contains("flutter create"));
        assert!(output.contains("Optimizable"));
        assert!(output.contains("No filter yet"));
    }

    #[test]
    fn test_format_mixed_categories() {
        let result = ScanResult {
            sessions_scanned: 2,
            total_commands: 4,
            missed: vec![
                MissedCommand {
                    category: "flutter test".into(),
                    has_filter: true,
                },
                MissedCommand {
                    category: "flutter test".into(),
                    has_filter: true,
                },
                MissedCommand {
                    category: "flutter run".into(),
                    has_filter: false,
                },
                MissedCommand {
                    category: "flutter run".into(),
                    has_filter: false,
                },
            ],
        };
        let output = format_output(&result, 7, &Style::plain());
        assert!(output.contains("last 7 days"));
        assert!(output.contains("Optimizable"));
        assert!(output.contains("No filter yet"));
        assert!(output.contains("2 commands could have been optimized"));
    }

    // -- Snapshot tests --

    #[test]
    fn snapshot_mixed() {
        let fixture = include_str!("../fixtures/discover_session_mixed.jsonl");
        let result = scan_fixture(fixture);
        let output = format_output(&result, 30, &Style::plain());
        insta::assert_snapshot!(output);
    }

    #[test]
    fn snapshot_empty() {
        let result = ScanResult {
            sessions_scanned: 0,
            total_commands: 0,
            missed: Vec::new(),
        };
        let output = format_output(&result, 30, &Style::plain());
        insta::assert_snapshot!(output);
    }

    // -- parse_since_days --

    #[test]
    fn test_parse_since_days_present() {
        let args = vec!["--since".into(), "7".into()];
        assert_eq!(parse_since_days(&args), Some(7));
    }

    #[test]
    fn test_parse_since_days_missing() {
        let args: Vec<String> = vec!["--all".into()];
        assert_eq!(parse_since_days(&args), None);
    }
}
