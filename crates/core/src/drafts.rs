//! Непроведенные документы: черновики продажи и приема, повторное проведение
//! документа после отмены проведения и удаление непроведенных документов.
//! Непроведенный документ не меняет остатки и задолженность (они считаются только по проведенным).

use crate::docs::{self, Posted, SaleIn};
use crate::error::{invalid, rule, AppError, Result};
use crate::items::{self, next_id, InsertIn, IntakeIn, IntakeLineIn, JewelryIn, PreciousIn};
use crate::{money, rules, validate};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

const KINDS: [&str; 6] = [
    "intake",
    "sale",
    "customer_return",
    "master_return",
    "write_off",
    "payout",
];

fn table(kind: &str) -> Result<&'static str> {
    KINDS
        .iter()
        .find(|k| **k == kind)
        .copied()
        .ok_or_else(|| AppError::Validation("Неизвестный вид документа".into()))
}

/// Проведен ли документ; ошибка, если документа нет
pub fn is_posted(conn: &Connection, kind: &str, id: i64) -> Result<bool> {
    let t = table(kind)?;
    let v: Option<i64> = conn
        .query_row(
            &format!("SELECT is_posted FROM {t} WHERE id = ?1"),
            [id],
            |r| r.get(0),
        )
        .optional()?;
    v.map(|p| p == 1).ok_or(AppError::NotFound("Документ"))
}

fn must_be_unposted(conn: &Connection, kind: &str, id: i64) -> Result<()> {
    if is_posted(conn, kind, id)? {
        return rule("Документ проведен, сначала отмените проведение");
    }
    Ok(())
}

/// Строки продажи: одно изделие могло быть отсканировано несколько раз
fn merge(lines: &[docs::SaleLineIn]) -> Result<Vec<(i64, i64)>> {
    let mut merged: Vec<(i64, i64)> = vec![];
    for l in lines {
        validate::quantity(l.quantity)?;
        match merged.iter_mut().find(|(id, _)| *id == l.item_id) {
            Some((_, q)) => *q += l.quantity,
            None => merged.push((l.item_id, l.quantity)),
        }
    }
    Ok(merged)
}

fn sale_has_returns(tx: &Connection, sale_id: i64) -> Result<bool> {
    let n: i64 = tx.query_row(
        "SELECT COUNT(*) FROM customer_return_line rl JOIN sale_line sl ON sl.id = rl.sale_line_id WHERE sl.sale_id = ?1",
        [sale_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

// ---------- продажа ----------

/// Записывает продажу без проведения. Если id задан, перезаписывает черновик с тем же номером.
/// Правила продажи здесь не проверяются: они проверяются при проведении.
pub fn save_sale(
    conn: &mut Connection,
    user_id: i64,
    s: &SaleIn,
    id: Option<i64>,
) -> Result<Posted> {
    if s.lines.is_empty() {
        return invalid("В продаже нет ни одного изделия");
    }
    let merged = merge(&s.lines)?;
    let tx = conn.transaction()?;
    let (id, number) = replace_sale_header(&tx, user_id, s, id, 0)?;
    for (n, (item_id, qty)) in merged.iter().enumerate() {
        let item = items::card(&tx, *item_id)?;
        tx.execute(
            "INSERT INTO sale_line (sale_id, line_no, item_id, quantity, price_kop, commission_bp) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, n as i64 + 1, item_id, qty, item.price_kop, item.commission_bp],
        )?;
    }
    tx.commit()?;
    Ok(Posted { id, number })
}

/// Шапка продажи: новая или на месте черновика (номер черновика сохраняется)
fn replace_sale_header(
    tx: &Transaction,
    user_id: i64,
    s: &SaleIn,
    draft: Option<i64>,
    posted: i64,
) -> Result<(i64, String)> {
    let (id, number) = match draft {
        Some(id) => {
            must_be_unposted(tx, "sale", id)?;
            if sale_has_returns(tx, id)? {
                return rule("По продаже есть документы возврата, изменить ее нельзя");
            }
            let number: String =
                tx.query_row("SELECT number FROM sale WHERE id = ?1", [id], |r| r.get(0))?;
            tx.execute("DELETE FROM sale_line WHERE sale_id = ?1", [id])?;
            tx.execute("DELETE FROM sale WHERE id = ?1", [id])?;
            (id, number)
        }
        None => {
            let id = next_id(tx, "sale")?;
            (id, format!("П-{id:06}"))
        }
    };
    tx.execute(
        "INSERT INTO sale (id, number, doc_date, payment_method_id, user_id, is_posted) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, number, s.doc_date, s.payment_method_id, user_id, posted],
    )?;
    Ok((id, number))
}

/// Проводит продажу из формы. Если продажа была записана черновиком, она проводится под тем же номером.
pub fn post_sale(
    conn: &mut Connection,
    user_id: i64,
    s: &SaleIn,
    draft: Option<i64>,
) -> Result<Posted> {
    match draft {
        None => docs::post_sale(conn, user_id, s),
        Some(id) => {
            if s.lines.is_empty() {
                return invalid("В продаже нет ни одного изделия");
            }
            let merged = merge(&s.lines)?;
            let tx = conn.transaction()?;
            let (id, number) = replace_sale_header(&tx, user_id, s, Some(id), 1)?;
            for (n, (item_id, qty)) in merged.iter().enumerate() {
                let item = items::card(&tx, *item_id)?;
                rules::check_sale(&item.sale_check(), *qty).map_err(|e| {
                    AppError::Rule(format!("{} «{}»: {e}", item.inventory_no, item.name))
                })?;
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
    }
}

/// Строки черновика продажи для открытия в форме: (изделие, количество)
pub fn sale_lines(conn: &Connection, id: i64) -> Result<Vec<(i64, i64)>> {
    let mut st = conn
        .prepare("SELECT item_id, quantity FROM sale_line WHERE sale_id = ?1 ORDER BY line_no")?;
    let v = st
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(v)
}

// ---------- прием ----------

fn intake_items(conn: &Connection, id: i64) -> Result<Vec<i64>> {
    let mut st = conn.prepare("SELECT id FROM item WHERE intake_id = ?1 ORDER BY line_no")?;
    let v = st
        .query_map([id], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(v)
}

/// Есть ли у изделий приема другие документы (продажа, возврат мастеру, списание, изменение цены)
fn intake_items_used(conn: &Connection, id: i64) -> Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM item i WHERE i.intake_id = ?1 AND (
            EXISTS (SELECT 1 FROM sale_line WHERE item_id = i.id) OR
            EXISTS (SELECT 1 FROM master_return_line WHERE item_id = i.id) OR
            EXISTS (SELECT 1 FROM write_off WHERE item_id = i.id) OR
            EXISTS (SELECT 1 FROM price_change WHERE item_id = i.id))",
        [id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn delete_intake_items(tx: &Transaction, id: i64) -> Result<()> {
    for it in intake_items(tx, id)? {
        tx.execute("DELETE FROM jewelry_insert WHERE item_id = ?1", [it])?;
        tx.execute("DELETE FROM precious_info WHERE item_id = ?1", [it])?;
        tx.execute("DELETE FROM jewelry WHERE item_id = ?1", [it])?;
        tx.execute("DELETE FROM item WHERE id = ?1", [it])?;
    }
    Ok(())
}

/// Записывает прием без проведения. Если id задан, перезаписывает черновик с тем же номером.
pub fn save_intake(
    conn: &mut Connection,
    user_id: i64,
    d: &IntakeIn,
    id: Option<i64>,
) -> Result<i64> {
    let Some(id) = id else {
        return items::create_intake(conn, user_id, d);
    };
    let date = validate::date(&d.doc_date)?;
    if d.lines.is_empty() {
        return invalid("Добавьте хотя бы одно изделие");
    }
    must_be_unposted(conn, "intake", id)?;
    if intake_items_used(conn, id)? {
        return rule("По изделиям этого приема уже есть документы, изменить его нельзя");
    }
    let active: Option<i64> = conn
        .query_row(
            "SELECT is_active FROM contract WHERE id = ?1",
            [d.contract_id],
            |r| r.get(0),
        )
        .optional()?;
    match active {
        None => return Err(AppError::NotFound("Договор")),
        Some(0) => return rule("Договор не действует, оформите новый"),
        _ => {}
    }
    let tx = conn.transaction()?;
    delete_intake_items(&tx, id)?;
    tx.execute(
        "UPDATE intake SET doc_date = ?2, contract_id = ?3, user_id = ?4 WHERE id = ?1",
        params![id, date, d.contract_id, user_id],
    )?;
    for (n, line) in d.lines.iter().enumerate() {
        items::insert_line(&tx, id, n as i64 + 1, line).map_err(|e| match e {
            AppError::Validation(m) => AppError::Validation(format!("Строка {}: {m}", n + 1)),
            other => other,
        })?;
    }
    tx.commit()?;
    Ok(id)
}

/// Черновик приема в том виде, в каком его заполняет форма
pub fn intake_form(conn: &Connection, id: i64) -> Result<(i64, IntakeIn)> {
    let (date, contract_id, master_id): (String, i64, i64) = conn.query_row(
        "SELECT ik.doc_date, ik.contract_id, ct.master_id FROM intake ik JOIN contract ct ON ct.id = ik.contract_id WHERE ik.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut lines = vec![];
    for it in intake_items(conn, id)? {
        let (name, cat, mat, price, qty, descr): (String, i64, i64, i64, i64, Option<String>) = conn.query_row(
            "SELECT name, category_id, material_id, price_kop, quantity, description FROM item WHERE id = ?1",
            [it],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )?;
        let jewelry = conn
            .query_row(
                "SELECT kind_id, size FROM jewelry WHERE item_id = ?1",
                [it],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()?
            .map(|(kind_id, size)| -> Result<JewelryIn> {
                let precious = conn
                    .query_row(
                        "SELECT metal_id, fineness, weight_mg, uin FROM precious_info WHERE item_id = ?1",
                        [it],
                        |r| {
                            Ok(PreciousIn {
                                metal_id: r.get(0)?,
                                fineness: r.get(1)?,
                                weight: money::format_grams(r.get(2)?),
                                uin: r.get(3)?,
                            })
                        },
                    )
                    .optional()?;
                let mut st = conn.prepare(
                    "SELECT insert_kind_id, quantity, weight_mg FROM jewelry_insert WHERE item_id = ?1 ORDER BY line_no",
                )?;
                let inserts = st
                    .query_map([it], |r| {
                        Ok(InsertIn {
                            insert_kind_id: r.get(0)?,
                            quantity: r.get(1)?,
                            weight: r.get::<_, Option<i64>>(2)?.map(money::format_grams),
                        })
                    })?
                    .collect::<std::result::Result<_, _>>()?;
                Ok(JewelryIn { kind_id, size, precious, inserts })
            })
            .transpose()?;
        lines.push(IntakeLineIn {
            name,
            category_id: cat,
            material_id: mat,
            price: money::format_rub(price),
            quantity: qty,
            description: descr,
            jewelry,
        });
    }
    Ok((
        master_id,
        IntakeIn {
            contract_id,
            doc_date: date,
            lines,
        },
    ))
}

// ---------- повторное проведение и удаление ----------

/// Проводит записанный или отмененный документ с теми же проверками, что и при первом проведении
pub fn repost(conn: &mut Connection, kind: &str, id: i64) -> Result<()> {
    must_be_unposted(conn, kind, id)?;
    let tx = conn.transaction()?;
    let mut affected: Vec<i64> = vec![];
    match kind {
        "intake" => {
            let active: i64 = tx.query_row(
                "SELECT ct.is_active FROM intake ik JOIN contract ct ON ct.id = ik.contract_id WHERE ik.id = ?1",
                [id],
                |r| r.get(0),
            )?;
            if active == 0 {
                return rule("Договор приема больше не действует");
            }
        }
        "sale" => {
            for (item_id, qty) in sale_lines(&tx, id)? {
                let item = items::card(&tx, item_id)?;
                rules::check_sale(&item.sale_check(), qty).map_err(|e| {
                    AppError::Rule(format!("{} «{}»: {e}", item.inventory_no, item.name))
                })?;
                affected.push(item_id);
            }
        }
        "customer_return" => {
            let mut st = tx.prepare(
                "SELECT rl.sale_line_id, rl.quantity, sl.quantity, sl.item_id, s.is_posted,
                        COALESCE((SELECT SUM(x.quantity) FROM customer_return_line x JOIN customer_return r ON r.id = x.return_id
                                  WHERE r.is_posted = 1 AND x.sale_line_id = rl.sale_line_id), 0)
                 FROM customer_return_line rl JOIN sale_line sl ON sl.id = rl.sale_line_id JOIN sale s ON s.id = sl.sale_id
                 WHERE rl.return_id = ?1",
            )?;
            let rows: Vec<(i64, i64, i64, i64, i64, i64)> = st
                .query_map([id], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                })?
                .collect::<std::result::Result<_, _>>()?;
            drop(st);
            for (_, qty, sold, item_id, sale_posted, returned) in rows {
                if sale_posted == 0 {
                    return rule("Продажа не проведена");
                }
                rules::check_customer_return(sold, returned, qty)?;
                affected.push(item_id);
            }
        }
        "master_return" => {
            let master_id: i64 = tx.query_row(
                "SELECT master_id FROM master_return WHERE id = ?1",
                [id],
                |r| r.get(0),
            )?;
            let mut st = tx
                .prepare("SELECT item_id, quantity FROM master_return_line WHERE return_id = ?1")?;
            let rows: Vec<(i64, i64)> = st
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<_, _>>()?;
            drop(st);
            for (item_id, qty) in rows {
                let c = items::card(&tx, item_id)?;
                rules::check_master_return(
                    rules::ItemStatus::from_id(c.status_id),
                    c.master_id == master_id,
                    c.available,
                    qty,
                )
                .map_err(|e| AppError::Rule(format!("{}: {e}", c.inventory_no)))?;
                affected.push(item_id);
            }
        }
        "write_off" => {
            let (item_id, qty): (i64, i64) = tx.query_row(
                "SELECT item_id, quantity FROM write_off WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let c = items::card(&tx, item_id)?;
            if c.status_id != rules::ItemStatus::OnSale.id() || c.available == 0 {
                return rule("Списать можно только изделие в продаже");
            }
            if qty > c.available {
                return rule(format!("В наличии {} шт.", c.available));
            }
            affected.push(item_id);
        }
        "payout" => {
            let (master_id, amount): (i64, i64) = tx.query_row(
                "SELECT master_id, amount_kop FROM payout WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            rules::check_payout(amount, docs::debt(&tx, master_id, "9999-12-31")?)?;
        }
        _ => return invalid("Неизвестный вид документа"),
    }
    let t = table(kind)?;
    tx.execute(&format!("UPDATE {t} SET is_posted = 1 WHERE id = ?1"), [id])?;
    for it in affected {
        items::refresh_status(&tx, it)?;
    }
    tx.commit()?;
    Ok(())
}

/// Удаляет непроведенный документ. Проведенный документ удалить нельзя (правило П-10).
pub fn delete(conn: &mut Connection, kind: &str, id: i64) -> Result<()> {
    must_be_unposted(conn, kind, id)?;
    let tx = conn.transaction()?;
    match kind {
        "intake" => {
            if intake_items_used(&tx, id)? {
                return rule("По изделиям этого приема есть документы, удалить его нельзя");
            }
            delete_intake_items(&tx, id)?;
            tx.execute("DELETE FROM intake WHERE id = ?1", [id])?;
        }
        "sale" => {
            if sale_has_returns(&tx, id)? {
                return rule("По продаже есть документы возврата, удалить ее нельзя");
            }
            tx.execute("DELETE FROM sale_line WHERE sale_id = ?1", [id])?;
            tx.execute("DELETE FROM sale WHERE id = ?1", [id])?;
        }
        "customer_return" => {
            tx.execute(
                "DELETE FROM customer_return_line WHERE return_id = ?1",
                [id],
            )?;
            tx.execute("DELETE FROM customer_return WHERE id = ?1", [id])?;
        }
        "master_return" => {
            tx.execute("DELETE FROM master_return_line WHERE return_id = ?1", [id])?;
            tx.execute("DELETE FROM master_return WHERE id = ?1", [id])?;
        }
        "write_off" | "payout" => {
            let t = table(kind)?;
            tx.execute(&format!("DELETE FROM {t} WHERE id = ?1"), [id])?;
        }
        _ => return invalid("Неизвестный вид документа"),
    }
    tx.commit()?;
    Ok(())
}
