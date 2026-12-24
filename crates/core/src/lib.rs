//! Ядро программы учета «Ай Хыс»: база данных и правила предметной области.
//! Интерфейс (настольный и мобильный) обращается к базе только через этот крейт.

pub mod db;
pub mod demo;
pub mod docs;
pub mod drafts;
pub mod error;
pub mod items;
pub mod masters;
pub mod money;
pub mod refs;
pub mod reports;
pub mod rules;
pub mod users;
pub mod validate;

pub use error::{AppError, Result};
