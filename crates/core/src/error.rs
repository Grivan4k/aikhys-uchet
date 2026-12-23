use serde::Serialize;

/// Ошибки, которые видит пользователь. Текст сообщения выводится в форме как есть.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Неверное значение в поле ввода
    #[error("{0}")]
    Validation(String),
    /// Нарушено правило предметной области (П-1 ... П-10)
    #[error("{0}")]
    Rule(String),
    #[error("{0} не найден(о)")]
    NotFound(&'static str),
    #[error("Недостаточно прав")]
    Forbidden,
    #[error("{0}")]
    Auth(String),
    #[error("Ошибка базы данных: {0}")]
    Db(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, AppError>;

pub fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(AppError::Validation(msg.into()))
}

pub fn rule<T>(msg: impl Into<String>) -> Result<T> {
    Err(AppError::Rule(msg.into()))
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
