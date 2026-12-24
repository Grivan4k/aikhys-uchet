//! Прием на комиссию, изделия, украшения, изменение цены.

use crate::error::{invalid, rule, AppError, Result};
use crate::rules::{self, ItemStatus, SaleCheck};
use crate::{money, validate};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

/// Остаток изделия с учетом проведенных документов. Таблица изделия должна иметь псевдоним i.
pub const AVAIL_SQL: &str = "(i.quantity
  - COALESCE((SELECT SUM(sl.quantity) FROM sale_line sl JOIN sale s ON s.id = sl.sale_id
              WHERE s.is_posted = 1 AND sl.item_id = i.id), 0)
  + COALESCE((SELECT SUM(rl.quantity) FROM customer_return_line rl JOIN customer_return r ON r.id = rl.return_id
              JOIN sale_line sl ON sl.id = rl.sale_line_id WHERE r.is_posted = 1 AND sl.item_id = i.id), 0)
  - COALESCE((SELECT SUM(ml.quantity) FROM master_return_line ml JOIN master_return m ON m.id = ml.return_id
              WHERE m.is_posted = 1 AND ml.item_id = i.id), 0)
  - COALESCE((SELECT SUM(w.quantity) FROM write_off w WHERE w.is_posted = 1 AND w.item_id = i.id), 0))";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PreciousIn {
    pub metal_id: i64,
    pub fineness: i64,
    /// масса в граммах текстом: «6,8»
    pub weight: String,
    pub uin: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct InsertIn {
    pub insert_kind_id: i64,
    pub quantity: i64,
    pub weight: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct JewelryIn {
    pub kind_id: i64,
    pub size: Option<String>,
    pub precious: Option<PreciousIn>,
    #[serde(default)]
    pub inserts: Vec<InsertIn>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IntakeLineIn {
    pub name: String,
    pub category_id: i64,
    pub material_id: i64,
    pub price: String,
    pub quantity: i64,
    pub description: Option<String>,
    pub jewelry: Option<JewelryIn>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IntakeIn {
    pub contract_id: i64,
    pub doc_date: String,
    pub lines: Vec<IntakeLineIn>,
}

pub fn next_id(conn: &Connection, table: &str) -> Result<i64> {
    Ok(conn.query_row(
        &format!("SELECT COALESCE(MAX(id), 0) + 1 FROM {table}"),
        [],
        |r| r.get(0),
    )?)
}

/// Создает документ приема со строками-изделиями (документ не проведен)
pub fn create_intake(conn: &mut Connection, user_id: i64, d: &IntakeIn) -> Result<i64> {
    let date = validate::date(&d.doc_date)?;
    if d.lines.is_empty() {
        return invalid("Добавьте хотя бы одно изделие");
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
    let id = next_id(&tx, "intake")?;
    tx.execute(
        "INSERT INTO intake (id, number, doc_date, contract_id, user_id, is_posted) VALUES (?1, ?2, ?3, ?4, ?5, 0)",
        params![id, format!("ПР-{id:06}"), date, d.contract_id, user_id],
    )?;
    for (n, line) in d.lines.iter().enumerate() {
        insert_line(&tx, id, n as i64 + 1, line).map_err(|e| match e {
            AppError::Validation(m) => AppError::Validation(format!("Строка {}: {m}", n + 1)),
            other => other,
        })?;
    }
    tx.commit()?;
    Ok(id)
}

pub(crate) fn insert_line(
    tx: &Transaction,
    intake_id: i64,
    line_no: i64,
    l: &IntakeLineIn,
) -> Result<i64> {
    let name = validate::required(&l.name, "Наименование", 100)?;
    let price = money::parse_price(&l.price)?;
    let qty = validate::quantity(l.quantity)?;
    let descr = validate::optional(l.description.as_deref(), "Описание", 255)?;
    let item_id = next_id(tx, "item")?;
    tx.execute(
        "INSERT INTO item (id, intake_id, line_no, inventory_no, name, category_id, material_id, price_kop, quantity, status_id, description)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10)",
        params![item_id, intake_id, line_no, format!("{item_id:06}"), name, l.category_id, l.material_id, price, qty, descr],
    )?;
    if let Some(j) = &l.jewelry {
        let size = validate::optional(j.size.as_deref(), "Размер", 10)?;
        tx.execute(
            "INSERT INTO jewelry (item_id, kind_id, size) VALUES (?1, ?2, ?3)",
            params![item_id, j.kind_id, size],
        )?;
        if let Some(p) = &j.precious {
            let fin = validate::fineness(p.fineness)?;
            let mg = money::parse_grams(&p.weight)?;
            let uin = validate::uin(p.uin.as_deref())?;
            tx.execute(
                "INSERT INTO precious_info (item_id, metal_id, fineness, weight_mg, uin) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![item_id, p.metal_id, fin, mg, uin],
            )?;
        }
        for (k, ins) in j.inserts.iter().enumerate() {
            let q = validate::quantity(ins.quantity)?;
            let w = match ins.weight.as_deref().map(str::trim) {
                None | Some("") => None,
                Some(t) => Some(money::parse_grams(t)?),
            };
            tx.execute(
                "INSERT INTO jewelry_insert (item_id, line_no, insert_kind_id, quantity, weight_mg) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![item_id, k as i64 + 1, ins.insert_kind_id, q, w],
            )?;
        }
    }
    Ok(item_id)
}

pub fn post_intake(conn: &Connection, id: i64) -> Result<()> {
    let n = conn.execute("UPDATE intake SET is_posted = 1 WHERE id = ?1", [id])?;
    if n == 0 {
        return Err(AppError::NotFound("Документ приема"));
    }
    Ok(())
}

/// Отмена проведения приема возможна, если по изделиям не было других документов
pub fn unpost_intake(conn: &Connection, id: i64) -> Result<()> {
    let moved: i64 = conn.query_row(
        "SELECT COUNT(*) FROM item i WHERE i.intake_id = ?1 AND (
            EXISTS (SELECT 1 FROM sale_line WHERE item_id = i.id) OR
            EXISTS (SELECT 1 FROM master_return_line WHERE item_id = i.id) OR
            EXISTS (SELECT 1 FROM write_off WHERE item_id = i.id) OR
            EXISTS (SELECT 1 FROM price_change WHERE item_id = i.id))",
        [id],
        |r| r.get(0),
    )?;
    if moved > 0 {
        return rule("По изделиям этого приема уже есть документы, отменить проведение нельзя");
    }
    conn.execute("UPDATE intake SET is_posted = 0 WHERE id = ?1", [id])?;
    Ok(())
}

// ---------- изделие ----------

#[derive(Debug, Clone, Serialize)]
pub struct InsertRow {
    pub kind: String,
    pub quantity: i64,
    pub weight_mg: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemCard {
    pub id: i64,
    pub inventory_no: String,
    pub name: String,
    pub category: String,
    pub material: String,
    pub price_kop: i64,
    pub price: String,
    pub quantity: i64,
    pub available: i64,
    pub status_id: i64,
    pub status: String,
    pub description: Option<String>,
    pub master_id: i64,
    pub master: String,
    pub commission_bp: i64,
    pub intake_number: String,
    pub intake_date: String,
    pub intake_posted: bool,
    pub jewelry_kind: Option<String>,
    pub size: Option<String>,
    pub metal: Option<String>,
    pub fineness: Option<i64>,
    pub weight_mg: Option<i64>,
    pub uin: Option<String>,
    pub is_precious: bool,
    pub inserts: Vec<InsertRow>,
}

impl ItemCard {
    pub fn sale_check(&self) -> SaleCheck {
        SaleCheck {
            status: ItemStatus::from_id(self.status_id),
            intake_posted: self.intake_posted,
            available: self.available,
            is_precious: self.is_precious,
            has_uin: self.uin.is_some(),
        }
    }
}

fn card_select() -> String {
    format!(
        "SELECT i.id, i.inventory_no, i.name, c.name, mt.name, i.price_kop, i.quantity, {AVAIL_SQL}, i.status_id,
            CASE WHEN ik.is_posted = 1 THEN st.name ELSE 'Прием не проведен' END,
            i.description, ms.id, ms.last_name, ms.first_name, ms.middle_name, ct.commission_bp, ik.number, ik.doc_date, ik.is_posted,
            jk.name, j.size, me.name, p.fineness, p.weight_mg, p.uin, p.item_id
         FROM item i
         JOIN category c ON c.id = i.category_id JOIN material mt ON mt.id = i.material_id
         JOIN item_status st ON st.id = i.status_id
         JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id JOIN master ms ON ms.id = ct.master_id
         LEFT JOIN jewelry j ON j.item_id = i.id LEFT JOIN jewelry_kind jk ON jk.id = j.kind_id
         LEFT JOIN precious_info p ON p.item_id = i.id LEFT JOIN metal me ON me.id = p.metal_id"
    )
}

fn card_row(r: &rusqlite::Row) -> rusqlite::Result<ItemCard> {
    let price: i64 = r.get(5)?;
    let last: String = r.get(12)?;
    let first: String = r.get(13)?;
    let middle: Option<String> = r.get(14)?;
    Ok(ItemCard {
        id: r.get(0)?,
        inventory_no: r.get(1)?,
        name: r.get(2)?,
        category: r.get(3)?,
        material: r.get(4)?,
        price_kop: price,
        price: money::format_rub(price),
        quantity: r.get(6)?,
        available: r.get(7)?,
        status_id: r.get(8)?,
        status: r.get(9)?,
        description: r.get(10)?,
        master_id: r.get(11)?,
        master: crate::masters::short_name(&last, &first, middle.as_deref()),
        commission_bp: r.get(15)?,
        intake_number: r.get(16)?,
        intake_date: r.get(17)?,
        intake_posted: r.get::<_, i64>(18)? == 1,
        jewelry_kind: r.get(19)?,
        size: r.get(20)?,
        metal: r.get(21)?,
        fineness: r.get(22)?,
        weight_mg: r.get(23)?,
        uin: r.get(24)?,
        is_precious: r.get::<_, Option<i64>>(25)?.is_some(),
        inserts: vec![],
    })
}

fn load_inserts(conn: &Connection, card: &mut ItemCard) -> Result<()> {
    let mut st = conn.prepare(
        "SELECT k.name, ji.quantity, ji.weight_mg FROM jewelry_insert ji JOIN insert_kind k ON k.id = ji.insert_kind_id
         WHERE ji.item_id = ?1 ORDER BY ji.line_no",
    )?;
    let rows = st.query_map([card.id], |r| {
        Ok(InsertRow {
            kind: r.get(0)?,
            quantity: r.get(1)?,
            weight_mg: r.get(2)?,
        })
    })?;
    card.inserts = rows.collect::<std::result::Result<_, _>>()?;
    Ok(())
}

pub fn card(conn: &Connection, id: i64) -> Result<ItemCard> {
    let mut c = conn
        .query_row(
            &format!("{} WHERE i.id = ?1", card_select()),
            [id],
            card_row,
        )
        .optional()?
        .ok_or(AppError::NotFound("Изделие"))?;
    load_inserts(conn, &mut c)?;
    Ok(c)
}

/// Поиск по штрихкоду (он же инвентарный номер)
pub fn by_barcode(conn: &Connection, code: &str) -> Result<ItemCard> {
    let code = code.trim();
    let id: Option<i64> = conn
        .query_row("SELECT id FROM item WHERE inventory_no = ?1", [code], |r| {
            r.get(0)
        })
        .optional()?;
    card(conn, id.ok_or(AppError::NotFound("Изделие"))?)
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ItemFilter {
    #[serde(default)]
    pub query: String,
    pub status_id: Option<i64>,
    pub master_id: Option<i64>,
    pub category_id: Option<i64>,
    #[serde(default)]
    pub only_available: bool,
}

pub fn search(conn: &Connection, f: &ItemFilter, limit: i64) -> Result<Vec<ItemCard>> {
    let q = format!("%{}%", f.query.trim().to_lowercase());
    let sql = format!(
        "{} WHERE (lower_ru(i.name) LIKE ?1 OR i.inventory_no LIKE ?1)
           AND (?2 IS NULL OR i.status_id = ?2) AND (?3 IS NULL OR ms.id = ?3) AND (?4 IS NULL OR i.category_id = ?4)
           AND (?5 = 0 OR ({AVAIL_SQL} > 0 AND ik.is_posted = 1))
         ORDER BY i.id DESC LIMIT ?6",
        card_select()
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(
        params![
            q,
            f.status_id,
            f.master_id,
            f.category_id,
            f.only_available as i64,
            limit
        ],
        card_row,
    )?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Пересчет состояния изделия после проведения или отмены проведения документа
pub fn refresh_status(conn: &Connection, item_id: i64) -> Result<ItemStatus> {
    let (avail, mret, woff): (i64, i64, i64) = conn.query_row(
        &format!(
            "SELECT {AVAIL_SQL},
               COALESCE((SELECT SUM(ml.quantity) FROM master_return_line ml JOIN master_return m ON m.id = ml.return_id
                         WHERE m.is_posted = 1 AND ml.item_id = i.id), 0),
               COALESCE((SELECT SUM(w.quantity) FROM write_off w WHERE w.is_posted = 1 AND w.item_id = i.id), 0)
             FROM item i WHERE i.id = ?1"
        ),
        [item_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let st = rules::status_from_movements(avail, mret, woff);
    conn.execute(
        "UPDATE item SET status_id = ?1 WHERE id = ?2",
        params![st.id(), item_id],
    )?;
    Ok(st)
}

/// Изменение цены по заявлению мастера (П-6): прежняя цена сохраняется в истории
pub fn change_price(
    conn: &mut Connection,
    user_id: i64,
    item_id: i64,
    new_price: &str,
    reason: &str,
    date: &str,
) -> Result<()> {
    let price = money::parse_price(new_price)?;
    let reason = validate::required(reason, "Основание", 100)?;
    let date = validate::date(date)?;
    let c = card(conn, item_id)?;
    if c.status_id != ItemStatus::OnSale.id() {
        return rule("Цену можно изменить только у изделия в продаже");
    }
    if c.price_kop == price {
        return invalid("Новая цена совпадает с текущей");
    }
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO price_change (item_id, doc_date, old_price_kop, new_price_kop, reason, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![item_id, date, c.price_kop, price, reason, user_id],
    )?;
    tx.execute(
        "UPDATE item SET price_kop = ?1 WHERE id = ?2",
        params![price, item_id],
    )?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceChange {
    pub doc_date: String,
    pub old_price: String,
    pub new_price: String,
    pub reason: String,
}

pub fn price_history(conn: &Connection, item_id: i64) -> Result<Vec<PriceChange>> {
    let mut st = conn.prepare(
        "SELECT doc_date, old_price_kop, new_price_kop, reason FROM price_change WHERE item_id = ?1 ORDER BY id",
    )?;
    let rows = st.query_map([item_id], |r| {
        Ok(PriceChange {
            doc_date: r.get(0)?,
            old_price: money::format_rub(r.get(1)?),
            new_price: money::format_rub(r.get(2)?),
            reason: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Указать или исправить УИН у изделия из драгоценного металла
pub fn set_uin(conn: &Connection, item_id: i64, uin: &str) -> Result<()> {
    let v = validate::uin(Some(uin))?.ok_or_else(|| AppError::Validation("Введите УИН".into()))?;
    let n = conn.execute(
        "UPDATE precious_info SET uin = ?1 WHERE item_id = ?2",
        params![v, item_id],
    )?;
    if n == 0 {
        return rule("Изделие не из драгоценного металла");
    }
    Ok(())
}
