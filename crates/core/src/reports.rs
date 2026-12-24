//! Отчеты: задолженность перед мастерами, отчет комиссионера, остатки, продажи за день,
//! напоминания и журнал документов.

use crate::docs;
use crate::error::Result;
use crate::items::AVAIL_SQL;
use crate::masters::short_name;
use crate::money::format_rub;
use crate::refs;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DebtRow {
    pub master_id: i64,
    pub master: String,
    pub sold_qty: i64,
    pub revenue_kop: i64,
    pub commission_kop: i64,
    pub accrued_kop: i64,
    pub paid_kop: i64,
    pub debt_kop: i64,
}

/// Задолженность перед мастерами: движение за период и долг на конец периода
pub fn debts(conn: &Connection, from: &str, to: &str) -> Result<Vec<DebtRow>> {
    let mut st = conn.prepare(
        "SELECT id, last_name, first_name, middle_name FROM master ORDER BY last_name, first_name",
    )?;
    let masters: Vec<(i64, String)> = st
        .query_map([], |r| {
            let m: Option<String> = r.get(3)?;
            Ok((
                r.get(0)?,
                short_name(
                    &r.get::<_, String>(1)?,
                    &r.get::<_, String>(2)?,
                    m.as_deref(),
                ),
            ))
        })?
        .collect::<std::result::Result<_, _>>()?;
    let mut out = vec![];
    for (id, name) in masters {
        let (qty, rev, comm, accrued, paid) = docs::master_totals(conn, id, from, to)?;
        let debt = docs::debt(conn, id, to)?;
        if qty == 0 && paid == 0 && debt == 0 && accrued == 0 {
            continue;
        }
        out.push(DebtRow {
            master_id: id,
            master: name,
            sold_qty: qty,
            revenue_kop: rev,
            commission_kop: comm,
            accrued_kop: accrued,
            paid_kop: paid,
            debt_kop: debt,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize)]
pub struct CommissionLine {
    pub date: String,
    pub document: String,
    pub inventory_no: String,
    pub name: String,
    pub quantity: i64,
    pub price: String,
    pub sum: String,
    pub commission: String,
    pub master_amount: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommissionReport {
    pub master: String,
    pub from: String,
    pub to: String,
    pub debt_start: String,
    pub lines: Vec<CommissionLine>,
    pub revenue: String,
    pub commission: String,
    pub accrued: String,
    pub paid: String,
    pub debt_end: String,
}

/// Отчет комиссионера мастеру за период (ФТ-12)
pub fn commission_report(
    conn: &Connection,
    master_id: i64,
    from: &str,
    to: &str,
) -> Result<CommissionReport> {
    let m = crate::masters::get(conn, master_id)?;
    let mut lines = vec![];
    let mut st = conn.prepare(
        "SELECT substr(s.doc_date, 1, 10), s.number, i.inventory_no, i.name, sl.quantity, sl.price_kop, sl.commission_bp
         FROM sale_line sl JOIN sale s ON s.id = sl.sale_id JOIN item i ON i.id = sl.item_id
         JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id
         WHERE s.is_posted = 1 AND ct.master_id = ?1 AND substr(s.doc_date, 1, 10) BETWEEN ?2 AND ?3
         UNION ALL
         SELECT r.doc_date, r.number, i.inventory_no, i.name || ' (возврат)', -rl.quantity, sl.price_kop, sl.commission_bp
         FROM customer_return_line rl JOIN customer_return r ON r.id = rl.return_id JOIN sale_line sl ON sl.id = rl.sale_line_id
         JOIN item i ON i.id = sl.item_id JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id
         WHERE r.is_posted = 1 AND ct.master_id = ?1 AND r.doc_date BETWEEN ?2 AND ?3
         UNION ALL
         SELECT w.doc_date, w.number, i.inventory_no, i.name || ' (списание, возмещение мастеру)', w.quantity, i.price_kop, 0
         FROM write_off w JOIN item i ON i.id = w.item_id JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id
         WHERE w.is_posted = 1 AND ct.master_id = ?1 AND w.doc_date BETWEEN ?2 AND ?3
         ORDER BY 1, 2",
    )?;
    let rows = st.query_map(params![master_id, from, to], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, i64>(6)?,
        ))
    })?;
    for row in rows {
        let (date, doc, inv, name, qty, price, bp) = row?;
        let (c, k) = if qty >= 0 {
            (
                crate::money::commission(price, qty, bp),
                crate::money::master_amount(price, qty, bp),
            )
        } else {
            (
                -crate::money::commission(price, -qty, bp),
                -crate::money::master_amount(price, -qty, bp),
            )
        };
        lines.push(CommissionLine {
            date,
            document: doc,
            inventory_no: inv,
            name,
            quantity: qty,
            price: format_rub(price),
            sum: format_rub(price * qty),
            commission: format_rub(c),
            master_amount: format_rub(k),
        });
    }
    let (_, rev, comm, accrued, paid) = docs::master_totals(conn, master_id, from, to)?;
    let prev: String = conn.query_row("SELECT date(?1, '-1 day')", [from], |r| r.get(0))?;
    let start = docs::debt(conn, master_id, &prev)?;
    Ok(CommissionReport {
        master: format!(
            "{} {} {}",
            m.last_name,
            m.first_name,
            m.middle_name.clone().unwrap_or_default()
        )
        .trim()
        .to_string(),
        from: from.into(),
        to: to.into(),
        debt_start: format_rub(start),
        lines,
        revenue: format_rub(rev),
        commission: format_rub(comm),
        accrued: format_rub(accrued),
        paid: format_rub(paid),
        debt_end: format_rub(docs::debt(conn, master_id, to)?),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct StockRow {
    pub category: String,
    pub items: i64,
    pub pieces: i64,
    pub sum: String,
}

/// Остатки по категориям (ФТ-13, ФТ-20)
pub fn stock(conn: &Connection) -> Result<Vec<StockRow>> {
    let mut st = conn.prepare(&format!(
        "SELECT c.name, COUNT(*), SUM(a), SUM(a * price_kop) FROM
           (SELECT i.category_id, i.price_kop, {AVAIL_SQL} AS a FROM item i JOIN intake ik ON ik.id = i.intake_id WHERE ik.is_posted = 1) t
         JOIN category c ON c.id = t.category_id WHERE a > 0 GROUP BY c.name ORDER BY c.name"
    ))?;
    let rows = st.query_map([], |r| {
        Ok(StockRow {
            category: r.get(0)?,
            items: r.get(1)?,
            pieces: r.get(2)?,
            sum: format_rub(r.get(3)?),
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[derive(Debug, Clone, Serialize)]
pub struct StockMasterRow {
    pub master_id: i64,
    pub master: String,
    pub items: i64,
    pub pieces: i64,
    pub sum: String,
}

/// Остатки по мастерам (ФТ-13)
pub fn stock_by_master(conn: &Connection) -> Result<Vec<StockMasterRow>> {
    let mut st = conn.prepare(&format!(
        "SELECT ms.id, ms.last_name || ' ' || substr(ms.first_name, 1, 1) || '. ' || COALESCE(substr(ms.middle_name, 1, 1) || '.', ''),
                COUNT(*), SUM(a), SUM(a * price_kop) FROM
           (SELECT ct.master_id, i.price_kop, {AVAIL_SQL} AS a FROM item i JOIN intake ik ON ik.id = i.intake_id
              JOIN contract ct ON ct.id = ik.contract_id WHERE ik.is_posted = 1) t
         JOIN master ms ON ms.id = t.master_id WHERE a > 0 GROUP BY ms.id ORDER BY ms.last_name, ms.first_name"
    ))?;
    let rows = st.query_map([], |r| {
        Ok(StockMasterRow {
            master_id: r.get(0)?,
            master: r.get(1)?,
            items: r.get(2)?,
            pieces: r.get(3)?,
            sum: format_rub(r.get(4)?),
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[derive(Debug, Clone, Serialize)]
pub struct DaySaleRow {
    /// дата продажи ГГГГ-ММ-ДД
    pub day: String,
    pub time: String,
    pub number: String,
    pub item: String,
    pub quantity: i64,
    pub sum_kop: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DaySales {
    pub date: String,
    /// конец периода; для продаж за день совпадает с date
    pub to: String,
    pub checks: i64,
    pub total_kop: i64,
    pub cash_kop: i64,
    pub card_kop: i64,
    pub rows: Vec<DaySaleRow>,
}

/// Продажи за день (ФТ-20)
pub fn day_sales(conn: &Connection, date: &str) -> Result<DaySales> {
    sales(conn, date, date)
}

/// Продажи за период (ФТ-13)
pub fn sales(conn: &Connection, from: &str, to: &str) -> Result<DaySales> {
    let mut st = conn.prepare(
        "SELECT substr(s.doc_date, 1, 10), substr(s.doc_date, 12, 5), s.number, i.name, sl.quantity, sl.price_kop * sl.quantity, s.payment_method_id
         FROM sale s JOIN sale_line sl ON sl.sale_id = s.id JOIN item i ON i.id = sl.item_id
         WHERE s.is_posted = 1 AND substr(s.doc_date, 1, 10) BETWEEN ?1 AND ?2 ORDER BY s.doc_date DESC, sl.line_no",
    )?;
    let mut d = DaySales {
        date: from.into(),
        to: to.into(),
        checks: 0,
        total_kop: 0,
        cash_kop: 0,
        card_kop: 0,
        rows: vec![],
    };
    let mut seen = std::collections::HashSet::new();
    let rows = st.query_map([from, to], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, i64>(6)?,
        ))
    })?;
    for row in rows {
        let (day, time, number, item, qty, sum, pm) = row?;
        if seen.insert(number.clone()) {
            d.checks += 1;
        }
        d.total_kop += sum;
        if pm == 1 {
            d.cash_kop += sum
        } else {
            d.card_kop += sum
        }
        d.rows.push(DaySaleRow {
            day,
            time,
            number,
            item,
            quantity: qty,
            sum_kop: sum,
        });
    }
    Ok(d)
}

#[derive(Debug, Clone, Serialize)]
pub struct Reminders {
    pub without_uin: i64,
    pub stale_items: i64,
    pub stale_days: i64,
    pub masters_with_debt: i64,
    pub debt_total: String,
}

/// Напоминания для главного окна (ФТ-14)
pub fn reminders(conn: &Connection, today: &str) -> Result<Reminders> {
    let without_uin: i64 = conn.query_row(
        "SELECT COUNT(*) FROM precious_info p JOIN item i ON i.id = p.item_id JOIN intake ik ON ik.id = i.intake_id
         WHERE p.uin IS NULL AND i.status_id = 1 AND ik.is_posted = 1",
        [],
        |r| r.get(0),
    )?;
    let days = refs::stale_days(conn)?;
    let stale: i64 = conn.query_row(
        "SELECT COUNT(*) FROM item i JOIN intake ik ON ik.id = i.intake_id
         WHERE i.status_id = 1 AND ik.is_posted = 1 AND julianday(?1) - julianday(ik.doc_date) > ?2",
        params![today, days],
        |r| r.get(0),
    )?;
    let mut st = conn.prepare("SELECT id FROM master")?;
    let ids: Vec<i64> = st
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let (mut n, mut total) = (0, 0);
    for id in ids {
        let d = docs::debt(conn, id, today)?;
        if d > 0 {
            n += 1;
            total += d;
        }
    }
    Ok(Reminders {
        without_uin,
        stale_items: stale,
        stale_days: days,
        masters_with_debt: n,
        debt_total: format_rub(total),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct JournalRow {
    pub kind: String,
    pub kind_name: String,
    pub id: i64,
    pub number: String,
    pub date: String,
    pub posted: bool,
    pub info: String,
}

/// Журнал документов с отбором по виду, периоду и мастеру (ФТ-16).
/// В продаже, возврате от покупателя и списании мастер определяется по изделиям документа.
pub fn journal(
    conn: &Connection,
    kind: Option<&str>,
    from: &str,
    to: &str,
    master_id: Option<i64>,
) -> Result<Vec<JournalRow>> {
    let sql = "SELECT k, kn, id, number, d, is_posted, info FROM (
      SELECT 'intake' k, 'Прием на комиссию' kn, ik.id, ik.number, ik.doc_date d, ik.is_posted,
             ms.last_name || ' ' || substr(ms.first_name, 1, 1) || '.' info, ',' || ct.master_id || ',' mids
        FROM intake ik JOIN contract ct ON ct.id = ik.contract_id JOIN master ms ON ms.id = ct.master_id
      UNION ALL SELECT 'sale', 'Продажа', s.id, s.number, s.doc_date, s.is_posted,
             (SELECT COUNT(*) FROM sale_line WHERE sale_id = s.id) || ' поз.',
             (SELECT ',' || group_concat(DISTINCT ct.master_id) || ',' FROM sale_line sl JOIN item i ON i.id = sl.item_id
                JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id WHERE sl.sale_id = s.id)
        FROM sale s
      UNION ALL SELECT 'customer_return', 'Возврат от покупателя', r.id, r.number, r.doc_date, r.is_posted, r.reason,
             (SELECT ',' || group_concat(DISTINCT ct.master_id) || ',' FROM customer_return_line rl JOIN sale_line sl ON sl.id = rl.sale_line_id
                JOIN item i ON i.id = sl.item_id JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id
               WHERE rl.return_id = r.id)
        FROM customer_return r
      UNION ALL SELECT 'master_return', 'Возврат мастеру', m.id, m.number, m.doc_date, m.is_posted,
             ms.last_name || ' ' || substr(ms.first_name, 1, 1) || '.', ',' || m.master_id || ','
        FROM master_return m JOIN master ms ON ms.id = m.master_id
      UNION ALL SELECT 'write_off', 'Списание', w.id, w.number, w.doc_date, w.is_posted, w.reason, ',' || ct.master_id || ','
        FROM write_off w JOIN item i ON i.id = w.item_id JOIN intake ik ON ik.id = i.intake_id JOIN contract ct ON ct.id = ik.contract_id
      UNION ALL SELECT 'payout', 'Выплата мастеру', p.id, p.number, p.doc_date, p.is_posted,
             ms.last_name || ' ' || substr(ms.first_name, 1, 1) || '.', ',' || p.master_id || ','
        FROM payout p JOIN master ms ON ms.id = p.master_id
    ) WHERE (?1 IS NULL OR k = ?1) AND substr(d, 1, 10) BETWEEN ?2 AND ?3
        AND (?4 IS NULL OR instr(COALESCE(mids, ''), ',' || ?4 || ',') > 0)
      ORDER BY d DESC, number DESC";
    let mut st = conn.prepare(sql)?;
    let rows = st.query_map(params![kind, from, to, master_id], |r| {
        Ok(JournalRow {
            kind: r.get(0)?,
            kind_name: r.get(1)?,
            id: r.get(2)?,
            number: r.get(3)?,
            date: r.get(4)?,
            posted: r.get::<_, i64>(5)? == 1,
            info: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}
