//! Правила предметной области (таблица 4 отчета). Функции не обращаются к базе:
//! они получают нужные значения и возвращают Ok или текст отказа.

use crate::error::{rule, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemStatus {
    OnSale = 1,
    Sold = 2,
    ReturnedToMaster = 3,
    WrittenOff = 4,
}

impl ItemStatus {
    pub fn from_id(id: i64) -> ItemStatus {
        match id {
            2 => ItemStatus::Sold,
            3 => ItemStatus::ReturnedToMaster,
            4 => ItemStatus::WrittenOff,
            _ => ItemStatus::OnSale,
        }
    }
    pub fn id(self) -> i64 {
        self as i64
    }
}

/// Сведения об изделии, нужные для проверки перед продажей
#[derive(Debug, Clone)]
pub struct SaleCheck {
    pub status: ItemStatus,
    pub intake_posted: bool,
    pub available: i64,
    pub is_precious: bool,
    pub has_uin: bool,
}

/// П-3, П-4, П-5: можно ли продать qty единиц изделия
pub fn check_sale(c: &SaleCheck, qty: i64) -> Result<()> {
    if !c.intake_posted {
        return rule("Документ приема изделия не проведен");
    }
    match c.status {
        ItemStatus::Sold => return rule("Изделие уже продано"),
        ItemStatus::ReturnedToMaster => return rule("Изделие возвращено мастеру"),
        ItemStatus::WrittenOff => return rule("Изделие списано"),
        ItemStatus::OnSale => {}
    }
    if qty <= 0 {
        return rule("Количество должно быть больше нуля");
    }
    if qty > c.available {
        return rule(format!("В наличии {} шт.", c.available));
    }
    if c.is_precious && !c.has_uin {
        return rule("Не указан УИН ГИИС ДМДК");
    }
    Ok(())
}

/// П-8: выплата не больше задолженности
pub fn check_payout(amount_kop: i64, debt_kop: i64) -> Result<()> {
    if amount_kop <= 0 {
        return rule("Сумма должна быть больше нуля");
    }
    if amount_kop > debt_kop {
        return rule(format!(
            "Сумма больше долга {} руб.",
            crate::money::format_rub(debt_kop.max(0))
        ));
    }
    Ok(())
}

/// П-9: вернуть можно не больше, чем продано за вычетом прежних возвратов
pub fn check_customer_return(sold: i64, already_returned: i64, qty: i64) -> Result<()> {
    if qty <= 0 {
        return rule("Количество должно быть больше нуля");
    }
    if qty > sold - already_returned {
        return rule("Возвращается больше, чем продано");
    }
    Ok(())
}

/// П-7: мастеру возвращаются только непроданные изделия этого мастера
pub fn check_master_return(
    status: ItemStatus,
    same_master: bool,
    available: i64,
    qty: i64,
) -> Result<()> {
    if !same_master {
        return rule("Изделие принято от другого мастера");
    }
    if qty <= 0 {
        return rule("Количество должно быть больше нуля");
    }
    if status == ItemStatus::Sold || available == 0 {
        return rule("Изделие продано");
    }
    if qty > available {
        return rule(format!("В наличии {} шт.", available));
    }
    Ok(())
}

/// Состояние изделия по остатку и движениям (используется после проведения и отмены проведения)
pub fn status_from_movements(available: i64, master_returned: i64, written_off: i64) -> ItemStatus {
    if available > 0 {
        ItemStatus::OnSale
    } else if written_off > 0 {
        ItemStatus::WrittenOff
    } else if master_returned > 0 {
        ItemStatus::ReturnedToMaster
    } else {
        ItemStatus::Sold
    }
}

/// Защита от подбора пароля: после 5 неудачных попыток вход закрыт на 30 секунд (ТН-9)
#[derive(Debug, Default)]
pub struct LoginGuard {
    failures: u32,
    locked_until: u64,
}

impl LoginGuard {
    pub const MAX_FAILURES: u32 = 5;
    pub const LOCK_SECONDS: u64 = 30;

    pub fn check(&self, now: u64) -> Result<()> {
        if now < self.locked_until {
            return Err(crate::error::AppError::Auth(format!(
                "Вход заблокирован, повторите через {} с",
                self.locked_until - now
            )));
        }
        Ok(())
    }

    pub fn failed(&mut self, now: u64) {
        self.failures += 1;
        if self.failures >= Self::MAX_FAILURES {
            self.locked_until = now + Self::LOCK_SECONDS;
            self.failures = 0;
        }
    }

    pub fn succeeded(&mut self) {
        self.failures = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_sale(available: i64) -> SaleCheck {
        SaleCheck {
            status: ItemStatus::OnSale,
            intake_posted: true,
            available,
            is_precious: false,
            has_uin: false,
        }
    }

    // ТН-4: продажа изделия в разных состояниях
    #[test]
    fn tn4_sale_states() {
        assert!(check_sale(&on_sale(1), 1).is_ok());
        for st in [
            ItemStatus::Sold,
            ItemStatus::ReturnedToMaster,
            ItemStatus::WrittenOff,
        ] {
            let c = SaleCheck {
                status: st,
                ..on_sale(1)
            };
            assert!(check_sale(&c, 1).is_err());
        }
        assert!(check_sale(&on_sale(2), 0).is_err());
        assert!(check_sale(&on_sale(2), 2).is_ok());
        let e = check_sale(&on_sale(2), 3).unwrap_err().to_string();
        assert_eq!(e, "В наличии 2 шт.");
        let draft = SaleCheck {
            intake_posted: false,
            ..on_sale(1)
        };
        assert!(check_sale(&draft, 1).is_err());
    }

    // ТН-5: драгоценный металл без УИН
    #[test]
    fn tn5_precious_without_uin() {
        let c = SaleCheck {
            is_precious: true,
            has_uin: false,
            ..on_sale(1)
        };
        assert_eq!(
            check_sale(&c, 1).unwrap_err().to_string(),
            "Не указан УИН ГИИС ДМДК"
        );
        let c = SaleCheck {
            is_precious: true,
            has_uin: true,
            ..on_sale(1)
        };
        assert!(check_sale(&c, 1).is_ok());
    }

    // ТН-7: выплата при долге 2 400,00
    #[test]
    fn tn7_payout() {
        let debt = 240_000;
        assert!(check_payout(0, debt).is_err());
        assert!(check_payout(1, debt).is_ok());
        assert!(check_payout(100_000, debt).is_ok());
        assert!(check_payout(240_000, debt).is_ok());
        assert_eq!(
            check_payout(240_001, debt).unwrap_err().to_string(),
            "Сумма больше долга 2 400,00 руб."
        );
    }

    // ТН-8: возвраты
    #[test]
    fn tn8_returns() {
        assert!(check_customer_return(2, 0, 1).is_ok());
        assert!(check_customer_return(2, 0, 3).is_err());
        assert!(check_customer_return(2, 1, 2).is_err());
        assert!(check_master_return(ItemStatus::OnSale, true, 1, 1).is_ok());
        assert!(check_master_return(ItemStatus::Sold, true, 0, 1).is_err());
        assert!(check_master_return(ItemStatus::OnSale, false, 1, 1).is_err());
    }

    #[test]
    fn status_after_movements() {
        assert_eq!(status_from_movements(1, 0, 0), ItemStatus::OnSale);
        assert_eq!(status_from_movements(0, 0, 0), ItemStatus::Sold);
        assert_eq!(status_from_movements(0, 1, 0), ItemStatus::ReturnedToMaster);
        assert_eq!(status_from_movements(0, 0, 1), ItemStatus::WrittenOff);
    }

    // ТН-9: блокировка после пяти неудачных попыток
    #[test]
    fn tn9_login_guard() {
        let mut g = LoginGuard::default();
        for _ in 0..4 {
            g.failed(100);
        }
        assert!(g.check(100).is_ok());
        g.failed(100);
        assert!(g.check(100).is_err());
        assert!(g.check(129).is_err());
        assert!(g.check(130).is_ok());
    }
}
