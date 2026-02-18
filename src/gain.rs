use anyhow::Result;

/// Handle the `ftk gain` subcommand.
///
/// Displays token savings analytics from the SQLite history.
pub fn run(args: &[String]) -> Result<()> {
    let _show_history = args.iter().any(|a| a == "--history");

    let conn = crate::tracking::open_db()?;

    let total: i64 = conn
        .query_row("SELECT COUNT(*) FROM commands", [], |row| row.get(0))
        .unwrap_or(0);

    if total == 0 {
        println!("FTK Token Savings");
        println!("═══════════════════════════════");
        println!("No commands recorded yet.");
        println!("Run some flutter/dart commands through ftk to see savings.");
        return Ok(());
    }

    // TODO: full analytics display with per-command breakdown, ASCII graphs, etc.
    let (input_sum, output_sum, saved_sum): (i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(input_tokens),0), COALESCE(SUM(output_tokens),0), COALESCE(SUM(saved_tokens),0) FROM commands",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;

    let pct = if input_sum > 0 {
        (saved_sum as f64 / input_sum as f64) * 100.0
    } else {
        0.0
    };

    println!("FTK Token Savings");
    println!("═══════════════════════════════");
    println!("Total commands:  {}", total);
    println!("Input tokens:    {}", format_tokens(input_sum));
    println!("Output tokens:   {}", format_tokens(output_sum));
    println!(
        "Tokens saved:    {} ({:.1}%)",
        format_tokens(saved_sum),
        pct
    );

    Ok(())
}

fn format_tokens(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
