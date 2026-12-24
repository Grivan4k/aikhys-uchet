//! Общая часть настольного приложения: состояние, команды интерфейса с проверкой прав
//! и HTTP-сервис только для чтения, к которому подключается мобильное приложение.

pub mod mobile;
pub mod rpc;

use aikhys_core::rules::LoginGuard;
use aikhys_core::users::User;
use rusqlite::Connection;
use std::sync::Mutex;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub user: Mutex<Option<User>>,
    pub guard: Mutex<LoginGuard>,
    /// путь к файлу базы, нужен для резервной копии
    pub db_path: String,
}

impl AppState {
    pub fn new(conn: Connection, db_path: &str) -> AppState {
        AppState {
            db: Mutex::new(conn),
            user: Mutex::new(None),
            guard: Mutex::new(LoginGuard::default()),
            db_path: db_path.into(),
        }
    }
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Код подключения мобильного приложения: создается при первом запуске
pub fn mobile_code(conn: &Connection) -> aikhys_core::Result<String> {
    if let Some(c) = aikhys_core::refs::setting(conn, "mobile_code")? {
        return Ok(c);
    }
    let code = new_code();
    aikhys_core::refs::set_setting(conn, "mobile_code", &code)?;
    Ok(code)
}

pub fn new_code() -> String {
    use rand_core::{OsRng, RngCore};
    format!("{:04}", OsRng.next_u32() % 10_000)
}
