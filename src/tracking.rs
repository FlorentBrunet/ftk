use anyhow::Result;
use rusqlite::Connection;

/// Get the path to the FTK data directory, creating it if needed.
fn data_dir() -> Result<std::path::PathBuf> {
    let dir = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("ftk");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Open (or create) the SQLite database.
pub fn open_db() -> Result<Connection> {
    let db_path = data_dir()?.join("history.db");
    let conn = Connection::open(&db_path)?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS commands (
            id INTEGER PRIMARY KEY,
            timestamp TEXT NOT NULL,
            original_cmd TEXT NOT NULL,
            ftk_cmd TEXT NOT NULL,
            input_tokens INTEGER NOT NULL,
            output_tokens INTEGER NOT NULL,
            saved_tokens INTEGER NOT NULL,
            savings_pct REAL NOT NULL,
            exec_time_ms INTEGER DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_timestamp ON commands(timestamp);",
    )?;

    Ok(conn)
}

/// Record a command execution and its token savings.
pub fn record(
    original_cmd: &str,
    ftk_cmd: &str,
    input_tokens: usize,
    output_tokens: usize,
    exec_time_ms: u64,
) -> Result<()> {
    let conn = open_db()?;
    let saved = input_tokens.saturating_sub(output_tokens);
    let pct = if input_tokens > 0 {
        (saved as f64 / input_tokens as f64) * 100.0
    } else {
        0.0
    };

    conn.execute(
        "INSERT INTO commands (timestamp, original_cmd, ftk_cmd, input_tokens, output_tokens, saved_tokens, savings_pct, exec_time_ms)
         VALUES (datetime('now'), ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            original_cmd,
            ftk_cmd,
            input_tokens as i64,
            output_tokens as i64,
            saved as i64,
            pct,
            exec_time_ms as i64,
        ],
    )?;

    Ok(())
}
