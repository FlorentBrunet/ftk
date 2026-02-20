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

/// Create the commands table and index if they don't exist.
pub(crate) fn create_schema(conn: &Connection) -> Result<()> {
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
    Ok(())
}

/// Open (or create) the SQLite database.
pub fn open_db() -> Result<Connection> {
    let db_path = data_dir()?.join("history.db");
    let conn = Connection::open(&db_path)?;
    create_schema(&conn)?;
    Ok(conn)
}

/// Record a command execution to an existing connection.
pub(crate) fn record_to_conn(
    conn: &Connection,
    original_cmd: &str,
    ftk_cmd: &str,
    input_tokens: usize,
    output_tokens: usize,
    exec_time_ms: u64,
) -> Result<()> {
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

/// Record a command execution and its token savings.
pub fn record(
    original_cmd: &str,
    ftk_cmd: &str,
    input_tokens: usize,
    output_tokens: usize,
    exec_time_ms: u64,
) -> Result<()> {
    let conn = open_db()?;
    record_to_conn(
        &conn,
        original_cmd,
        ftk_cmd,
        input_tokens,
        output_tokens,
        exec_time_ms,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: create an in-memory DB with the schema initialized.
    fn test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        create_schema(&conn).unwrap();
        conn
    }

    #[test]
    fn test_schema_creation() {
        let conn = test_db();
        // Verify the commands table exists by querying its schema
        let count: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='commands'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_record_stores_row() {
        let conn = test_db();
        record_to_conn(&conn, "flutter test", "ftk flutter test", 1000, 200, 3500).unwrap();

        let (original_cmd, ftk_cmd, input, output, saved, pct, exec_ms): (
            String,
            String,
            i64,
            i64,
            i64,
            f64,
            i64,
        ) = conn
            .query_row(
                "SELECT original_cmd, ftk_cmd, input_tokens, output_tokens, saved_tokens, savings_pct, exec_time_ms FROM commands LIMIT 1",
                [],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                    ))
                },
            )
            .unwrap();

        assert_eq!(original_cmd, "flutter test");
        assert_eq!(ftk_cmd, "ftk flutter test");
        assert_eq!(input, 1000);
        assert_eq!(output, 200);
        assert_eq!(saved, 800);
        assert!((pct - 80.0).abs() < 0.01);
        assert_eq!(exec_ms, 3500);
    }

    #[test]
    fn test_saved_tokens_computation() {
        let conn = test_db();
        record_to_conn(&conn, "cmd", "ftk cmd", 1000, 200, 0).unwrap();

        let saved: i64 = conn
            .query_row("SELECT saved_tokens FROM commands LIMIT 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(saved, 800);
    }

    #[test]
    fn test_savings_pct_computation() {
        let conn = test_db();
        record_to_conn(&conn, "cmd", "ftk cmd", 1000, 200, 0).unwrap();

        let pct: f64 = conn
            .query_row("SELECT savings_pct FROM commands LIMIT 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!((pct - 80.0).abs() < 0.01);
    }

    #[test]
    fn test_zero_input_tokens() {
        let conn = test_db();
        record_to_conn(&conn, "cmd", "ftk cmd", 0, 0, 0).unwrap();

        let (saved, pct): (i64, f64) = conn
            .query_row(
                "SELECT saved_tokens, savings_pct FROM commands LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(saved, 0);
        assert!((pct - 0.0).abs() < 0.01);
    }

    #[test]
    fn test_output_larger_than_input() {
        let conn = test_db();
        // Passthrough scenario where stderr makes output larger
        record_to_conn(&conn, "cmd", "ftk cmd", 100, 300, 0).unwrap();

        let (saved, pct): (i64, f64) = conn
            .query_row(
                "SELECT saved_tokens, savings_pct FROM commands LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        // saturating_sub: 100 - 300 = 0
        assert_eq!(saved, 0);
        assert!((pct - 0.0).abs() < 0.01);
    }

    #[test]
    fn test_multiple_records() {
        let conn = test_db();
        record_to_conn(&conn, "cmd1", "ftk cmd1", 1000, 200, 100).unwrap();
        record_to_conn(&conn, "cmd2", "ftk cmd2", 500, 100, 200).unwrap();
        record_to_conn(&conn, "cmd3", "ftk cmd3", 800, 300, 150).unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM commands", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 3);
    }
}
