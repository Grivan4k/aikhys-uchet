use rusqlite::functions::FunctionFlags;
use rusqlite::Connection;

/// Схема базы. Файл копируется из docs/db/schema.sql.
const INIT_SQL: &str = include_str!("../migrations/001_init.sql");

/// Номер версии схемы хранится в PRAGMA user_version.
pub const SCHEMA_VERSION: i32 = 1;

/// Резервная копия базы в файл (VACUUM INTO делает согласованную копию без остановки работы)
pub fn backup(conn: &Connection, path: &str) -> rusqlite::Result<()> {
    conn.execute("VACUUM INTO ?1", [path])?;
    Ok(())
}

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    prepare(&conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> rusqlite::Result<Connection> {
    let conn = Connection::open_in_memory()?;
    prepare(&conn)?;
    Ok(conn)
}

fn prepare(conn: &Connection) -> rusqlite::Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    // встроенная lower() в SQLite меняет регистр только у латиницы, для поиска по-русски нужна своя
    conn.create_scalar_function(
        "lower_ru",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| Ok(ctx.get::<Option<String>>(0)?.map(|s| s.to_lowercase())),
    )?;
    conn.pragma_update(None, "journal_mode", "WAL").ok();
    let ver: i32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if ver < SCHEMA_VERSION {
        conn.execute_batch(INIT_SQL)?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_creates_all_tables() {
        let c = open_in_memory().unwrap();
        let n: i64 = c
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 28);
    }

    #[test]
    fn item_statuses_are_seeded() {
        let c = open_in_memory().unwrap();
        let name: String = c
            .query_row("SELECT name FROM item_status WHERE id = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(name, "В продаже");
    }

    #[test]
    fn foreign_keys_are_on() {
        let c = open_in_memory().unwrap();
        let r = c.execute(
            "INSERT INTO contract (master_id, number, signed_on, commission_bp, is_active) VALUES (99, '1', '2026-12-01', 2500, 1)",
            [],
        );
        assert!(r.is_err());
    }
}
