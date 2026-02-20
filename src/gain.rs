use std::collections::HashMap;

use anyhow::Result;

use crate::output::{self, Style};

const HISTORY_LIMIT: usize = 20;

/// Handle the `ftk gain` subcommand.
///
/// Displays token savings analytics from the SQLite history.
/// `--history` shows recent command entries instead of the summary.
pub fn run(args: &[String]) -> Result<()> {
    let show_history = args.iter().any(|a| a == "--history");
    let cfg = crate::config::load();
    let conn = crate::tracking::open_db()?;

    let history_days = cfg.tracking.history_days;

    // Fetch all rows within the configured time window
    let mut stmt = conn.prepare(
        "SELECT original_cmd, input_tokens, output_tokens, saved_tokens, savings_pct, exec_time_ms, timestamp
         FROM commands
         WHERE timestamp >= datetime('now', ?1)
         ORDER BY timestamp DESC",
    )?;

    let days_param = format!("-{} days", history_days);

    if show_history {
        let entries: Vec<HistoryEntry> = stmt
            .query_map([&days_param], |row| {
                Ok(HistoryEntry {
                    timestamp: row.get(6)?,
                    command: row.get(0)?,
                    input_tokens: row.get(1)?,
                    output_tokens: row.get(2)?,
                    savings_pct: row.get(4)?,
                })
            })?
            .filter_map(|r| r.ok())
            .take(HISTORY_LIMIT)
            .collect();

        let style = Style::new(cfg.display.colors);
        print!("{}", format_history(&entries, &style));
    } else {
        // Collect all rows for summary + breakdown
        let rows: Vec<CommandRow> = stmt
            .query_map([&days_param], |row| {
                Ok(CommandRow {
                    original_cmd: row.get(0)?,
                    input_tokens: row.get(1)?,
                    output_tokens: row.get(2)?,
                    saved_tokens: row.get(3)?,
                    savings_pct: row.get(4)?,
                    exec_time_ms: row.get(5)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();

        if rows.is_empty() {
            println!("FTK Token Savings");
            println!("═══════════════════════════════");
            println!("No commands recorded yet.");
            println!("Run some flutter/dart commands through ftk to see savings.");
            return Ok(());
        }

        let style = Style::new(cfg.display.colors);
        let summary = compute_summary(&rows);
        let breakdown = compute_breakdown(&rows);

        print!("{}", format_summary(&summary, &style));
        let table = format_breakdown(&breakdown, &style);
        if !table.is_empty() {
            print!("\n{}", table);
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Data structures
// ---------------------------------------------------------------------------

/// Raw row from the commands table.
struct CommandRow {
    original_cmd: String,
    input_tokens: i64,
    output_tokens: i64,
    saved_tokens: i64,
    savings_pct: f64,
    exec_time_ms: i64,
}

/// Aggregated totals for the summary block.
struct GainSummary {
    total_commands: i64,
    total_input: i64,
    total_output: i64,
    total_saved: i64,
}

/// Per-command-category aggregated stats.
struct CommandStats {
    category: String,
    count: i64,
    total_saved: i64,
    avg_pct: f64,
    avg_time_ms: i64,
}

/// Single history entry for `--history` mode.
struct HistoryEntry {
    timestamp: String,
    command: String,
    input_tokens: i64,
    output_tokens: i64,
    savings_pct: f64,
}

// ---------------------------------------------------------------------------
// Computation
// ---------------------------------------------------------------------------

fn compute_summary(rows: &[CommandRow]) -> GainSummary {
    let mut summary = GainSummary {
        total_commands: rows.len() as i64,
        total_input: 0,
        total_output: 0,
        total_saved: 0,
    };
    for row in rows {
        summary.total_input += row.input_tokens;
        summary.total_output += row.output_tokens;
        summary.total_saved += row.saved_tokens;
    }
    summary
}

fn compute_breakdown(rows: &[CommandRow]) -> Vec<CommandStats> {
    // (count, total_saved, total_input, total_time_ms)
    let mut groups: HashMap<String, (i64, i64, i64, i64)> = HashMap::new();

    for row in rows {
        let cat = command_category(&row.original_cmd);
        let entry = groups.entry(cat).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += row.saved_tokens;
        entry.2 += row.input_tokens;
        entry.3 += row.exec_time_ms;
    }

    let mut stats: Vec<CommandStats> = groups
        .into_iter()
        .map(
            |(category, (count, total_saved, total_input, sum_time))| CommandStats {
                category,
                count,
                total_saved,
                // Weighted average: actual savings ratio over total input
                avg_pct: if total_input > 0 {
                    (total_saved as f64 / total_input as f64) * 100.0
                } else {
                    0.0
                },
                avg_time_ms: if count > 0 { sum_time / count } else { 0 },
            },
        )
        .collect();

    stats.sort_by(|a, b| b.total_saved.cmp(&a.total_saved));
    stats
}

// ---------------------------------------------------------------------------
// Command grouping
// ---------------------------------------------------------------------------

/// Extract a display category from the full original command string.
///
/// Groups build_runner variants under a single "build_runner" label.
/// Other commands use their first two words (e.g., "flutter test").
fn command_category(cmd: &str) -> String {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    match parts.as_slice() {
        // build_runner variants → unified label
        ["dart", "run", "build_runner", ..] => "build_runner".into(),
        ["dart", "pub", "run", "build_runner", ..] => "build_runner".into(),
        ["flutter", "pub", "run", "build_runner", ..] => "build_runner".into(),
        // Standard: first 2 words
        [tool, sub, ..] => format!("{} {}", tool, sub),
        [single] => (*single).to_string(),
        [] => "unknown".into(),
    }
}

// ---------------------------------------------------------------------------
// Formatting
// ---------------------------------------------------------------------------

fn format_summary(summary: &GainSummary, style: &Style) -> String {
    let pct = if summary.total_input > 0 {
        (summary.total_saved as f64 / summary.total_input as f64) * 100.0
    } else {
        0.0
    };

    let saved_line = format!("{} ({:.1}%)", format_tokens(summary.total_saved), pct);

    format!(
        "{}\n{}\nTotal commands:  {}\nInput tokens:    {}\nOutput tokens:   {}\nTokens saved:    {}\n",
        style.bold("FTK Token Savings"),
        style.dim("═══════════════════════════════════════════════════════════"),
        summary.total_commands,
        format_tokens(summary.total_input),
        format_tokens(summary.total_output),
        style.bold_green(&saved_line),
    )
}

fn format_breakdown(stats: &[CommandStats], style: &Style) -> String {
    if stats.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    out.push_str(&style.bold("Command              Count    Saved   Avg%  Avg time"));
    out.push('\n');
    out.push_str(&style.dim("──────────────────── ───── ──────── ────── ─────────"));
    out.push('\n');

    for s in stats {
        let pct_str = format!("{:>5.1}%", s.avg_pct);
        let pct_colored = style.pct_color(s.avg_pct, &pct_str);
        out.push_str(&format!(
            "{:<20} {:>5} {:>8} {} {:>9}\n",
            truncate(&s.category, 20),
            s.count,
            format_tokens(s.total_saved),
            pct_colored,
            output::format_duration(s.avg_time_ms as u64),
        ));
    }

    out
}

fn format_history(entries: &[HistoryEntry], style: &Style) -> String {
    if entries.is_empty() {
        return format!(
            "{}\n{}\nNo commands recorded yet.\nRun some flutter/dart commands through ftk to see savings.\n",
            style.bold("FTK Command History"),
            style.dim("═══════════════════════════════════════════════════════════"),
        );
    }

    let title = format!("FTK Command History (last {})", entries.len());
    let mut out = format!(
        "{}\n{}\n",
        style.bold(&title),
        style.dim("═══════════════════════════════════════════════════════════"),
    );

    out.push_str(&style.bold("Date        Command                    Input → Output  Saved"));
    out.push('\n');
    out.push_str(&style.dim("─────────── ──────────────────────── ─────── ─ ─────── ──────"));
    out.push('\n');

    for e in entries {
        let ts_short = format_timestamp(&e.timestamp);
        let pct_str = format!("{:>5.1}%", e.savings_pct);
        let pct_colored = style.pct_color(e.savings_pct, &pct_str);
        out.push_str(&format!(
            "{}  {:<24} {:>7} → {:<7} {}\n",
            ts_short,
            truncate(&e.command, 24),
            format_number(e.input_tokens),
            format_number(e.output_tokens),
            pct_colored,
        ));
    }

    out
}

/// Format a timestamp from "YYYY-MM-DD HH:MM:SS" to "MM-DD HH:MM".
fn format_timestamp(ts: &str) -> String {
    // Expected format: "2026-02-20 14:32:00"
    if ts.len() >= 16 {
        format!("{} {}", &ts[5..10], &ts[11..16])
    } else {
        ts.to_string()
    }
}

/// Truncate a string to max_len characters, adding "..." if truncated.
/// Uses char count (not byte count) to avoid panics on multi-byte chars.
fn truncate(s: &str, max_len: usize) -> String {
    let char_count = s.chars().count();
    if char_count <= max_len {
        s.to_string()
    } else if max_len <= 3 {
        s.chars().take(max_len).collect()
    } else {
        let truncated: String = s.chars().take(max_len - 3).collect();
        format!("{}...", truncated)
    }
}

/// Format a token count with thousand separators for history display.
fn format_number(n: i64) -> String {
    if n < 0 {
        return "0".to_string();
    }
    if n < 1_000 {
        return n.to_string();
    }
    // Simple thousand separator: split into groups of 3
    let s = n.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    result.chars().rev().collect()
}

fn format_tokens(n: i64) -> String {
    if n < 0 {
        return "0".to_string();
    }
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // -- command_category --

    #[test]
    fn test_command_category_flutter_test() {
        assert_eq!(
            command_category("flutter test lib/foo_test.dart"),
            "flutter test"
        );
    }

    #[test]
    fn test_command_category_build_runner_dart_run() {
        assert_eq!(
            command_category("dart run build_runner build --delete-conflicting-outputs"),
            "build_runner"
        );
    }

    #[test]
    fn test_command_category_build_runner_dart_pub_run() {
        assert_eq!(
            command_category("dart pub run build_runner build"),
            "build_runner"
        );
    }

    #[test]
    fn test_command_category_build_runner_flutter_pub_run() {
        assert_eq!(
            command_category("flutter pub run build_runner build"),
            "build_runner"
        );
    }

    #[test]
    fn test_command_category_single_word() {
        assert_eq!(command_category("flutter"), "flutter");
    }

    #[test]
    fn test_command_category_empty() {
        assert_eq!(command_category(""), "unknown");
    }

    // -- format_tokens --

    #[test]
    fn test_format_tokens_zero() {
        assert_eq!(format_tokens(0), "0");
    }

    #[test]
    fn test_format_tokens_small() {
        assert_eq!(format_tokens(42), "42");
    }

    #[test]
    fn test_format_tokens_thousands() {
        assert_eq!(format_tokens(12_340), "12.3K");
    }

    #[test]
    fn test_format_tokens_millions() {
        assert_eq!(format_tokens(1_500_000), "1.5M");
    }

    #[test]
    fn test_format_tokens_negative() {
        assert_eq!(format_tokens(-100), "0");
    }

    // -- format_number --

    #[test]
    fn test_format_number_small() {
        assert_eq!(format_number(42), "42");
    }

    #[test]
    fn test_format_number_thousands() {
        assert_eq!(format_number(12_340), "12,340");
    }

    #[test]
    fn test_format_number_large() {
        assert_eq!(format_number(1_234_567), "1,234,567");
    }

    // -- format_timestamp --

    #[test]
    fn test_format_timestamp() {
        assert_eq!(format_timestamp("2026-02-20 14:32:00"), "02-20 14:32");
    }

    #[test]
    fn test_format_timestamp_short() {
        assert_eq!(format_timestamp("bad"), "bad");
    }

    // -- truncate --

    #[test]
    fn test_truncate_fits() {
        assert_eq!(truncate("flutter test", 20), "flutter test");
    }

    #[test]
    fn test_truncate_too_long() {
        assert_eq!(
            truncate("a very long command name here", 20),
            "a very long comma..."
        );
    }

    // -- format_summary --

    #[test]
    fn test_format_summary_basic() {
        let summary = GainSummary {
            total_commands: 42,
            total_input: 156_200,
            total_output: 23_400,
            total_saved: 132_800,
        };
        let output = format_summary(&summary, &Style::plain());
        assert!(output.contains("Total commands:  42"));
        assert!(output.contains("Input tokens:    156.2K"));
        assert!(output.contains("Output tokens:   23.4K"));
        assert!(output.contains("Tokens saved:    132.8K (85.0%)"));
    }

    #[test]
    fn test_format_summary_zero_input() {
        let summary = GainSummary {
            total_commands: 0,
            total_input: 0,
            total_output: 0,
            total_saved: 0,
        };
        let output = format_summary(&summary, &Style::plain());
        assert!(output.contains("(0.0%)"));
    }

    // -- format_breakdown --

    #[test]
    fn test_format_breakdown_empty() {
        assert_eq!(format_breakdown(&[], &Style::plain()), "");
    }

    #[test]
    fn test_format_breakdown_single() {
        let stats = vec![CommandStats {
            category: "flutter test".into(),
            count: 10,
            total_saved: 52_300,
            avg_pct: 82.4,
            avg_time_ms: 4200,
        }];
        let output = format_breakdown(&stats, &Style::plain());
        assert!(output.contains("flutter test"));
        assert!(output.contains("10"));
        assert!(output.contains("52.3K"));
        assert!(output.contains("82.4%"));
        assert!(output.contains("4.2s"));
    }

    #[test]
    fn test_format_breakdown_multiple_sorted() {
        let stats = vec![
            CommandStats {
                category: "flutter test".into(),
                count: 10,
                total_saved: 50_000,
                avg_pct: 80.0,
                avg_time_ms: 4000,
            },
            CommandStats {
                category: "flutter analyze".into(),
                count: 5,
                total_saved: 20_000,
                avg_pct: 90.0,
                avg_time_ms: 1500,
            },
        ];
        let output = format_breakdown(&stats, &Style::plain());
        let test_pos = output.find("flutter test").unwrap();
        let analyze_pos = output.find("flutter analyze").unwrap();
        // flutter test appears first (higher total_saved)
        assert!(test_pos < analyze_pos);
    }

    // -- format_history --

    #[test]
    fn test_format_history_empty() {
        let output = format_history(&[], &Style::plain());
        assert!(output.contains("No commands recorded yet."));
    }

    #[test]
    fn test_format_history_entries() {
        let entries = vec![
            HistoryEntry {
                timestamp: "2026-02-20 14:32:00".into(),
                command: "flutter test".into(),
                input_tokens: 12_340,
                output_tokens: 2_168,
                savings_pct: 82.4,
            },
            HistoryEntry {
                timestamp: "2026-02-20 14:30:00".into(),
                command: "flutter analyze".into(),
                input_tokens: 4_520,
                output_tokens: 397,
                savings_pct: 91.2,
            },
        ];
        let output = format_history(&entries, &Style::plain());
        assert!(output.contains("last 2"));
        assert!(output.contains("Date"));
        assert!(output.contains("Command"));
        assert!(output.contains("02-20 14:32"));
        assert!(output.contains("flutter test"));
        assert!(output.contains("12,340"));
        assert!(output.contains("2,168"));
        assert!(output.contains("82.4%"));
        assert!(output.contains("flutter analyze"));
    }

    // -- compute_breakdown --

    #[test]
    fn test_compute_breakdown_groups_correctly() {
        let rows = vec![
            CommandRow {
                original_cmd: "flutter test lib/a.dart".into(),
                input_tokens: 1000,
                output_tokens: 200,
                saved_tokens: 800,
                savings_pct: 80.0,
                exec_time_ms: 2000,
            },
            CommandRow {
                original_cmd: "flutter test lib/b.dart".into(),
                input_tokens: 2000,
                output_tokens: 400,
                saved_tokens: 1600,
                savings_pct: 80.0,
                exec_time_ms: 3000,
            },
            CommandRow {
                original_cmd: "flutter analyze".into(),
                input_tokens: 500,
                output_tokens: 100,
                saved_tokens: 400,
                savings_pct: 80.0,
                exec_time_ms: 1000,
            },
        ];
        let breakdown = compute_breakdown(&rows);
        assert_eq!(breakdown.len(), 2);
        // flutter test should be first (higher total_saved)
        assert_eq!(breakdown[0].category, "flutter test");
        assert_eq!(breakdown[0].count, 2);
        assert_eq!(breakdown[0].total_saved, 2400);
        assert_eq!(breakdown[1].category, "flutter analyze");
        assert_eq!(breakdown[1].count, 1);
    }

    // -- colored output --

    #[test]
    fn test_format_summary_with_colors() {
        let style = Style::colored();
        let summary = GainSummary {
            total_commands: 5,
            total_input: 10_000,
            total_output: 2_000,
            total_saved: 8_000,
        };
        let output = format_summary(&summary, &style);
        // Title should be bold
        assert!(output.contains("\x1b[1m"));
        // Saved line should be bold green
        assert!(output.contains("\x1b[1;32m"));
        // Content still present
        assert!(output.contains("Total commands:  5"));
    }

    #[test]
    fn test_format_breakdown_with_colors() {
        let style = Style::colored();
        let stats = vec![CommandStats {
            category: "flutter test".into(),
            count: 10,
            total_saved: 52_300,
            avg_pct: 82.4,
            avg_time_ms: 4200,
        }];
        let output = format_breakdown(&stats, &style);
        // Avg% ≥70% → green
        assert!(output.contains("\x1b[32m"));
        assert!(output.contains("flutter test"));
    }
}
