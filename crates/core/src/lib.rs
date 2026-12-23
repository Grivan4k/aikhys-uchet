//! Ядро программы учета «Ай Хыс»: база данных и правила предметной области.
//! Интерфейс (настольный и мобильный) обращается к базе только через этот крейт.

pub mod db;
pub mod error;
pub mod money;
pub mod rules;
pub mod validate;

pub use error::{AppError, Result};
