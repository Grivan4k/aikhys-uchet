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

/// Восстановление базы из резервной копии. Копия проверяется до того, как рабочая база будет изменена:
/// это должна быть база программы с той же версией схемы.
pub fn restore(conn: &mut Connection, src: &str) -> crate::Result<()> {
    use crate::error::invalid;
    if !std::path::Path::new(src).is_file() {
        return invalid("Файл резервной копии не найден");
    }
    let check = || -> rusqlite::Result<(i32, i64, String)> {
        let c = Connection::open_with_flags(src, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let ver: i32 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let tables: i64 = c.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('item', 'master', 'sale', 'app_user')",
            [],
            |r| r.get(0),
        )?;
        let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        Ok((ver, tables, ok))
    };
    match check() {
        Ok((ver, 4, ok)) if ver == SCHEMA_VERSION && ok == "ok" => {}
        Ok((ver, 4, _)) if ver != SCHEMA_VERSION => {
            return invalid("Копия сделана другой версией программы");
        }
        _ => return invalid("Файл не является резервной копией базы программы или поврежден"),
    }
    conn.restore(
        rusqlite::DatabaseName::Main,
        src,
        None::<fn(rusqlite::backup::Progress)>,
    )?;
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
