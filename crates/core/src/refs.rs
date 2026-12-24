//! Классификаторы, справочники категорий, материалов, вставок и настройки.

use crate::error::Result;
use crate::validate;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Ref {
    pub id: i64,
    pub name: String,
}

const TABLES: &[&str] = &[
    "master_status",
    "payout_method",
    "user_role",
    "item_status",
    "payment_method",
    "jewelry_kind",
    "metal",
    "category",
    "material",
    "insert_kind",
];

pub fn list(conn: &Connection, table: &str) -> Result<Vec<Ref>> {
    if !TABLES.contains(&table) {
        return Err(crate::AppError::NotFound("Справочник"));
    }
    let order = if ["category", "material", "insert_kind"].contains(&table) {
        "name"
    } else {
        "id"
    };
    let mut st = conn.prepare(&format!("SELECT id, name FROM {table} ORDER BY {order}"))?;
    let rows = st.query_map([], |r| {
        Ok(Ref {
            id: r.get(0)?,
            name: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Добавление в редактируемый справочник (категории, материалы, виды вставок)
pub fn add(conn: &Connection, table: &str, name: &str) -> Result<i64> {
    if !["category", "material", "insert_kind"].contains(&table) {
        return Err(crate::AppError::Forbidden);
    }
    let name = validate::required(name, "Наименование", 60)?;
    let exists: Option<i64> = conn
        .query_row(
            &format!("SELECT id FROM {table} WHERE lower_ru(name) = lower_ru(?1)"),
            [&name],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_some() {
        return crate::error::invalid("Такая запись уже есть");
    }
    conn.execute(&format!("INSERT INTO {table} (name) VALUES (?1)"), [&name])?;
    Ok(conn.last_insert_rowid())
}

pub fn setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM app_setting WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO app_setting (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// Число дней, после которого изделие попадает в напоминание «долго в продаже»
pub fn stale_days(conn: &Connection) -> Result<i64> {
    Ok(setting(conn, "stale_days")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(90))
}
