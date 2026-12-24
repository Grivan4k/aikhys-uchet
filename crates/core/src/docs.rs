//! Документы движения изделий и расчетов: продажа, возвраты, списание, выплата.
//! Каждый документ проводится в одной транзакции: при любой ошибке база остается прежней.

use crate::error::{invalid, rule, AppError, Result};
use crate::items::{self, next_id};
use crate::{money, rules, validate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct SaleLineIn {
    pub item_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaleIn {
    pub payment_method_id: i64,
    /// дата и время «ГГГГ-ММ-ДД ЧЧ:ММ:СС»
    pub doc_date: String,
    pub lines: Vec<SaleLineIn>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Posted {
    pub id: i64,
    pub number: String,
}

/// Строка продажи с расчетом по формулам (1) и (2) – для показа в форме до проведения
#[derive(Debug, Clone, Serialize)]
pub struct SalePreview {
    pub item: items::ItemCard,
    pub quantity: i64,
    pub sum_kop: i64,
    pub commission_kop: i64,
    pub master_kop: i64,
}

pub fn preview_line(conn: &Connection, item_id: i64, qty: i64) -> Result<SalePreview> {
    let item = items::card(conn, item_id)?;
    rules::check_sale(&item.sale_check(), qty)?;
    let bp = item.commission_bp;
    Ok(SalePreview {
        sum_kop: item.price_kop * qty,
        commission_kop: money::commission(item.price_kop, qty, bp),
        master_kop: money::master_amount(item.price_kop, qty, bp),
        quantity: qty,
        item,
    })
}

pub fn post_sale(conn: &mut Connection, user_id: i64, s: &SaleIn) -> Result<Posted> {
    if s.lines.is_empty() {
        return invalid("В продаже нет ни одного изделия");
    }
    if s.doc_date.len() < 10 {
        return invalid("Неверная дата");
    }
    validate::date(&s.doc_date[..10])?;
    // одно изделие могло быть отсканировано несколько раз – складываем количество
    let mut merged: Vec<(i64, i64)> = vec![];
    for l in &s.lines {
        match merged.iter_mut().find(|(id, _)| *id == l.item_id) {
            Some((_, q)) => *q += l.quantity,
            None => merged.push((l.item_id, l.quantity)),
        }
    }
    let tx = conn.transaction()?;
    let id = next_id(&tx, "sale")?;
    let number = format!("П-{id:06}");
    tx.execute(
        "INSERT INTO sale (id, number, doc_date, payment_method_id, user_id, is_posted) \
         VALUES (?1, ?2, ?3, ?4, ?5, 1)",
        params![id, number, s.doc_date, s.payment_method_id, user_id],
    )?;
    for (n, (item_id, qty)) in merged.iter().enumerate() {
        let item = items::card(&tx, *item_id)?;
        // правила П-3 – П-5; при ошибке транзакция не фиксируется
        rules::check_sale(&item.sale_check(), *qty)
            .map_err(|e| AppError::Rule(format!("{} «{}»: {e}", item.inventory_no, item.name)))?;
        tx.execute(
            "INSERT INTO sale_line (sale_id, line_no, item_id, quantity, price_kop, commission_bp) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, n as i64 + 1, item_id, qty, item.price_kop, item.commission_bp],
        )?;
        items::refresh_status(&tx, *item_id)?;
    }
    tx.commit()?;
    Ok(Posted { id, number })
}

fn sale_items(conn: &Connection, sale_id: i64) -> Result<Vec<i64>> {
    let mut st = conn.prepare("SELECT item_id FROM sale_line WHERE sale_id = ?1")?;
    let rows = st.query_map([sale_id], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Отмена проведения продажи. Нельзя, если по продаже оформлен возврат.
pub fn unpost_sale(conn: &mut Connection, sale_id: i64) -> Result<()> {
    let returns: i64 = conn.query_row(
        "SELECT COUNT(*) FROM customer_return_line rl JOIN customer_return r ON r.id = rl.return_id
         JOIN sale_line sl ON sl.id = rl.sale_line_id WHERE r.is_posted = 1 AND sl.sale_id = ?1",
        [sale_id],
        |r| r.get(0),
    )?;
    if returns > 0 {
        return rule("По продаже оформлен возврат, сначала отмените проведение возврата");
    }
    let tx = conn.transaction()?;
    tx.execute("UPDATE sale SET is_posted = 0 WHERE id = ?1", [sale_id])?;
    for it in sale_items(&tx, sale_id)? {
        items::refresh_status(&tx, it)?;
    }
    tx.commit()?;
    Ok(())
}

// ---------- возврат от покупателя ----------

#[derive(Debug, Clone, Deserialize)]
pub struct ReturnLineIn {
    pub sale_line_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CustomerReturnIn {
    pub doc_date: String,
    pub reason: String,
    pub lines: Vec<ReturnLineIn>,
}

pub fn post_customer_return(
    conn: &mut Connection,
    user_id: i64,
    d: &CustomerReturnIn,
) -> Result<Posted> {
    let date = validate::date(&d.doc_date)?;
    let reason = validate::required(&d.reason, "Причина возврата", 100)?;
    if d.lines.is_empty() {
        return invalid("Нет строк для возврата");
    }
    let tx = conn.transaction()?;
    let id = next_id(&tx, "customer_return")?;
    let number = format!("ВП-{id:06}");
    tx.execute(
        "INSERT INTO customer_return (id, number, doc_date, reason, user_id, is_posted) VALUES (?1, ?2, ?3, ?4, ?5, 1)",
        params![id, number, date, reason, user_id],
    )?;
    for (n, l) in d.lines.iter().enumerate() {
        let (sold, item_id, posted): (i64, i64, i64) = tx
            .query_row(
                "SELECT sl.quantity, sl.item_id, s.is_posted FROM sale_line sl JOIN sale s ON s.id = sl.sale_id WHERE sl.id = ?1",
                [l.sale_line_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or(AppError::NotFound("Строка продажи"))?;
        if posted == 0 {
            return rule("Продажа не проведена");
        }
        let returned: i64 = tx.query_row(
            "SELECT COALESCE(SUM(rl.quantity), 0) FROM customer_return_line rl JOIN customer_return r ON r.id = rl.return_id
             WHERE r.is_posted = 1 AND rl.sale_line_id = ?1",
            [l.sale_line_id],
            |r| r.get(0),
        )?;
        rules::check_customer_return(sold, returned, l.quantity)?;
        tx.execute(
            "INSERT INTO customer_return_line (return_id, line_no, sale_line_id, quantity) VALUES (?1, ?2, ?3, ?4)",
            params![id, n as i64 + 1, l.sale_line_id, l.quantity],
        )?;
        items::refresh_status(&tx, item_id)?;
    }
    tx.commit()?;
    Ok(Posted { id, number })
}

// ---------- возврат мастеру ----------

#[derive(Debug, Clone, Deserialize)]
pub struct MasterReturnIn {
    pub master_id: i64,
    pub doc_date: String,
    pub lines: Vec<SaleLineIn>,
}

pub fn post_master_return(
    conn: &mut Connection,
    user_id: i64,
    d: &MasterReturnIn,
) -> Result<Posted> {
    let date = validate::date(&d.doc_date)?;
    if d.lines.is_empty() {
        return invalid("Нет изделий для возврата");
    }
    let tx = conn.transaction()?;
    let id = next_id(&tx, "master_return")?;
    let number = format!("ВМ-{id:06}");
    tx.execute(
        "INSERT INTO master_return (id, number, doc_date, master_id, user_id, is_posted) VALUES (?1, ?2, ?3, ?4, ?5, 1)",
        params![id, number, date, d.master_id, user_id],
    )?;
    for (n, l) in d.lines.iter().enumerate() {
        let c = items::card(&tx, l.item_id)?;
        rules::check_master_return(
            rules::ItemStatus::from_id(c.status_id),
            c.master_id == d.master_id,
            c.available,
            l.quantity,
        )
        .map_err(|e| AppError::Rule(format!("{}: {e}", c.inventory_no)))?;
        tx.execute(
            "INSERT INTO master_return_line (return_id, line_no, item_id, quantity) VALUES (?1, ?2, ?3, ?4)",
            params![id, n as i64 + 1, l.item_id, l.quantity],
        )?;
        items::refresh_status(&tx, l.item_id)?;
    }
    tx.commit()?;
    Ok(Posted { id, number })
}

// ---------- списание ----------

#[derive(Debug, Clone, Deserialize)]
pub struct WriteOffIn {
    pub item_id: i64,
    pub quantity: i64,
    pub reason: String,
    pub doc_date: String,
}

/// Списание при утрате или порче: магазин возмещает мастеру цену изделия
pub fn post_write_off(conn: &mut Connection, user_id: i64, d: &WriteOffIn) -> Result<Posted> {
    let date = validate::date(&d.doc_date)?;
    let reason = validate::required(&d.reason, "Причина", 100)?;
    let c = items::card(conn, d.item_id)?;
    if c.status_id != rules::ItemStatus::OnSale.id() || c.available == 0 {
        return rule("Списать можно только изделие в продаже");
    }
    validate::quantity(d.quantity)?;
    if d.quantity > c.available {
        return rule(format!("В наличии {} шт.", c.available));
    }
    let tx = conn.transaction()?;
    let id = next_id(&tx, "write_off")?;
    let number = format!("С-{id:06}");
    tx.execute(
        "INSERT INTO write_off (id, number, doc_date, item_id, quantity, reason, user_id, is_posted) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
        params![id, number, date, d.item_id, d.quantity, reason, user_id],
    )?;
    items::refresh_status(&tx, d.item_id)?;
    tx.commit()?;
    Ok(Posted { id, number })
}

// ---------- задолженность и выплаты ----------

/// Начисления мастеру по проведенным документам до даты включительно.
/// Возвращает (продано шт., выручка, вознаграждение, начислено мастеру, выплачено).
pub fn master_totals(
    conn: &Connection,
    master_id: i64,
    from: &str,
    to: &str,
) -> Result<(i64, i64, i64, i64, i64)> {
    let sales: (i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(sl.quantity), 0), COALESCE(SUM(sl.price_kop * sl.quantity), 0),
                COALESCE(SUM((sl.price_kop * sl.quantity * sl.commission_bp + 5000) / 10000), 0)
         FROM sale_line sl JOIN sale s ON s.id = sl.sale_id JOIN item i ON i.id = sl.item_id
         JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id
         WHERE s.is_posted = 1 AND ct.master_id = ?1 AND substr(s.doc_date, 1, 10) BETWEEN ?2 AND ?3",
        params![master_id, from, to],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let returns: (i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(rl.quantity), 0), COALESCE(SUM(sl.price_kop * rl.quantity), 0),
                COALESCE(SUM((sl.price_kop * rl.quantity * sl.commission_bp + 5000) / 10000), 0)
         FROM customer_return_line rl JOIN customer_return r ON r.id = rl.return_id JOIN sale_line sl ON sl.id = rl.sale_line_id
         JOIN item i ON i.id = sl.item_id JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id
         WHERE r.is_posted = 1 AND ct.master_id = ?1 AND r.doc_date BETWEEN ?2 AND ?3",
        params![master_id, from, to],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let written_off: i64 = conn.query_row(
        "SELECT COALESCE(SUM(i.price_kop * w.quantity), 0) FROM write_off w JOIN item i ON i.id = w.item_id
         JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id
         WHERE w.is_posted = 1 AND ct.master_id = ?1 AND w.doc_date BETWEEN ?2 AND ?3",
        params![master_id, from, to],
        |r| r.get(0),
    )?;
    let paid: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_kop), 0) FROM payout WHERE is_posted = 1 AND master_id = ?1 AND doc_date BETWEEN ?2 AND ?3",
        params![master_id, from, to],
        |r| r.get(0),
    )?;
    let qty = sales.0 - returns.0;
    let revenue = sales.1 - returns.1;
    let comm = sales.2 - returns.2;
    let accrued = revenue - comm + written_off;
    Ok((qty, revenue, comm, accrued, paid))
}

/// Задолженность магазина перед мастером на дату
pub fn debt(conn: &Connection, master_id: i64, on: &str) -> Result<i64> {
    let (_, _, _, accrued, paid) = master_totals(conn, master_id, "0000-01-01", on)?;
    Ok(accrued - paid)
}

#[derive(Debug, Clone, Deserialize)]
pub struct PayoutIn {
    pub master_id: i64,
    pub amount: String,
    pub payout_method_id: i64,
    pub doc_date: String,
}

pub fn post_payout(conn: &mut Connection, user_id: i64, d: &PayoutIn) -> Result<Posted> {
    let date = validate::date(&d.doc_date)?;
    let amount = money::parse_rub(&d.amount)
        .map_err(|_| AppError::Rule("Сумма должна быть больше нуля".into()))?;
    let tx = conn.transaction()?;
    rules::check_payout(amount, debt(&tx, d.master_id, "9999-12-31")?)?;
    let id = next_id(&tx, "payout")?;
    let number = format!("В-{id:06}");
    tx.execute(
        "INSERT INTO payout (id, number, doc_date, master_id, amount_kop, payout_method_id, user_id, is_posted)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
        params![id, number, date, d.master_id, amount, d.payout_method_id, user_id],
    )?;
    tx.commit()?;
    Ok(Posted { id, number })
}

/// Отмена проведения возврата, списания, выплаты (по виду документа)
pub fn unpost(conn: &mut Connection, kind: &str, id: i64) -> Result<()> {
    match kind {
        "sale" => return unpost_sale(conn, id),
        "intake" => return items::unpost_intake(conn, id),
        _ => {}
    }
    let table = match kind {
        "customer_return" => "customer_return",
        "master_return" => "master_return",
        "write_off" => "write_off",
        "payout" => "payout",
        _ => return invalid("Неизвестный вид документа"),
    };
    let tx = conn.transaction()?;
    tx.execute(
        &format!("UPDATE {table} SET is_posted = 0 WHERE id = ?1"),
        [id],
    )?;
    let affected: Vec<i64> = match kind {
        "customer_return" => {
            let mut st = tx.prepare("SELECT sl.item_id FROM customer_return_line rl JOIN sale_line sl ON sl.id = rl.sale_line_id WHERE rl.return_id = ?1")?;
            let v = st
                .query_map([id], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            v
        }
        "master_return" => {
            let mut st =
                tx.prepare("SELECT item_id FROM master_return_line WHERE return_id = ?1")?;
            let v = st
                .query_map([id], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            v
        }
        "write_off" => {
            vec![
                tx.query_row("SELECT item_id FROM write_off WHERE id = ?1", [id], |r| {
                    r.get(0)
                })?,
            ]
        }
        _ => vec![],
    };
    for it in affected {
        items::refresh_status(&tx, it)?;
    }
    if kind == "customer_return" {
        // отмена возврата покупателя снова уменьшает остаток – он не может стать отрицательным
        let neg: i64 = tx.query_row(
            &format!("SELECT COUNT(*) FROM item i WHERE {} < 0", items::AVAIL_SQL),
            [],
            |r| r.get(0),
        )?;
        if neg > 0 {
            return rule("Изделие уже продано повторно, отменить возврат нельзя");
        }
    }
    tx.commit()?;
    Ok(())
}
