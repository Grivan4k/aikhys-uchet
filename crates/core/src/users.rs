//! Пользователи и вход в программу. Пароли хранятся только в виде хеша Argon2.

use crate::error::{invalid, AppError, Result};
use crate::validate;
use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const ROLE_ADMIN: i64 = 1;
pub const ROLE_SELLER: i64 = 2;

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub id: i64,
    pub login: String,
    pub last_name: String,
    pub first_name: String,
    pub role_id: i64,
    pub role: String,
    pub is_active: bool,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role_id == ROLE_ADMIN
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserIn {
    pub login: String,
    pub password: String,
    pub last_name: String,
    pub first_name: String,
    pub role_id: i64,
}

pub fn hash_password(p: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(p.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Auth(format!("Не удалось сохранить пароль: {e}")))
}

fn verify(p: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(p.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

pub fn count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM app_user", [], |r| r.get(0))?)
}

pub fn create(conn: &Connection, u: &UserIn) -> Result<i64> {
    let login = validate::required(&u.login, "Логин", 30)?.to_lowercase();
    if !login
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
    {
        return invalid("Логин: латинские буквы, цифры, точка и подчеркивание");
    }
    validate::password(&u.password)?;
    let last = validate::required(&u.last_name, "Фамилия", 50)?;
    let first = validate::required(&u.first_name, "Имя", 50)?;
    if ![ROLE_ADMIN, ROLE_SELLER].contains(&u.role_id) {
        return invalid("Неизвестная роль");
    }
    let busy: Option<i64> = conn
        .query_row("SELECT id FROM app_user WHERE login = ?1", [&login], |r| {
            r.get(0)
        })
        .optional()?;
    if busy.is_some() {
        return invalid("Такой логин уже есть");
    }
    conn.execute(
        "INSERT INTO app_user (login, password_hash, last_name, first_name, role_id, is_active) VALUES (?1, ?2, ?3, ?4, ?5, 1)",
        params![login, hash_password(&u.password)?, last, first, u.role_id],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn set_password(conn: &Connection, id: i64, password: &str) -> Result<()> {
    validate::password(password)?;
    conn.execute(
        "UPDATE app_user SET password_hash = ?1 WHERE id = ?2",
        params![hash_password(password)?, id],
    )?;
    Ok(())
}

pub fn set_active(conn: &Connection, id: i64, active: bool) -> Result<()> {
    if !active {
        let admins: i64 = conn.query_row(
            "SELECT COUNT(*) FROM app_user WHERE role_id = 1 AND is_active = 1 AND id <> ?1",
            [id],
            |r| r.get(0),
        )?;
        let is_admin: i64 =
            conn.query_row("SELECT role_id FROM app_user WHERE id = ?1", [id], |r| {
                r.get(0)
            })?;
        if is_admin == ROLE_ADMIN && admins == 0 {
            return invalid("Нельзя отключить последнего администратора");
        }
    }
    conn.execute(
        "UPDATE app_user SET is_active = ?1 WHERE id = ?2",
        params![active as i64, id],
    )?;
    Ok(())
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<User> {
    Ok(User {
        id: r.get(0)?,
        login: r.get(1)?,
        last_name: r.get(2)?,
        first_name: r.get(3)?,
        role_id: r.get(4)?,
        role: r.get(5)?,
        is_active: r.get::<_, i64>(6)? == 1,
    })
}

const SELECT: &str =
    "SELECT u.id, u.login, u.last_name, u.first_name, u.role_id, r.name, u.is_active
    FROM app_user u JOIN user_role r ON r.id = u.role_id";

pub fn list(conn: &Connection) -> Result<Vec<User>> {
    let mut st = conn.prepare(&format!("{SELECT} ORDER BY u.last_name"))?;
    let rows = st.query_map([], row)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Проверка логина и пароля. Текст ошибки одинаковый, чтобы не подсказывать, что именно неверно.
pub fn login(conn: &Connection, login: &str, password: &str) -> Result<User> {
    let bad = || AppError::Auth("Неверный логин или пароль".into());
    let found: Option<(String, i64)> = conn
        .query_row(
            "SELECT password_hash, id FROM app_user WHERE login = ?1 AND is_active = 1",
            [login.trim().to_lowercase()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (hash, id) = found.ok_or_else(bad)?;
    if !verify(password, &hash) {
        return Err(bad());
    }
    Ok(conn.query_row(&format!("{SELECT} WHERE u.id = ?1"), [id], row)?)
}
