//! Мастера (комитенты) и договоры комиссии.

use crate::error::{invalid, AppError, Result};
use crate::{money, validate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct MasterIn {
    pub last_name: String,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub phone: String,
    pub inn: Option<String>,
    pub status_id: i64,
    pub payout_method_id: i64,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Master {
    pub id: i64,
    pub last_name: String,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub short_name: String,
    pub phone: String,
    pub inn: Option<String>,
    pub status_id: i64,
    pub status: String,
    pub payout_method_id: i64,
    pub is_archived: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Contract {
    pub id: i64,
    pub master_id: i64,
    pub number: String,
    pub signed_on: String,
    pub commission_bp: i64,
    pub commission: String,
    pub is_active: bool,
}

/// «Кызласова Е. П.»
pub fn short_name(last: &str, first: &str, middle: Option<&str>) -> String {
    let init = |s: &str| {
        s.chars()
            .next()
            .map(|c| format!("{c}."))
            .unwrap_or_default()
    };
    match middle {
        Some(m) if !m.is_empty() => format!("{} {} {}", last, init(first), init(m)),
        _ => format!("{} {}", last, init(first)),
    }
}

fn check(m: &MasterIn) -> Result<MasterIn> {
    Ok(MasterIn {
        last_name: validate::required(&m.last_name, "Фамилия", 50)?,
        first_name: validate::required(&m.first_name, "Имя", 50)?,
        middle_name: validate::optional(m.middle_name.as_deref(), "Отчество", 50)?,
        phone: validate::required(&m.phone, "Телефон", 20)?,
        inn: validate::inn(m.inn.as_deref())?,
        status_id: m.status_id,
        payout_method_id: m.payout_method_id,
        note: validate::optional(m.note.as_deref(), "Примечание", 255)?,
    })
}

pub fn create(conn: &Connection, m: &MasterIn) -> Result<i64> {
    let m = check(m)?;
    conn.execute(
        "INSERT INTO master (last_name, first_name, middle_name, phone, inn, status_id, payout_method_id, is_archived, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)",
        params![m.last_name, m.first_name, m.middle_name, m.phone, m.inn, m.status_id, m.payout_method_id, m.note],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update(conn: &Connection, id: i64, m: &MasterIn) -> Result<()> {
    let m = check(m)?;
    let n = conn.execute(
        "UPDATE master SET last_name = ?1, first_name = ?2, middle_name = ?3, phone = ?4, inn = ?5,
         status_id = ?6, payout_method_id = ?7, note = ?8 WHERE id = ?9",
        params![
            m.last_name,
            m.first_name,
            m.middle_name,
            m.phone,
            m.inn,
            m.status_id,
            m.payout_method_id,
            m.note,
            id
        ],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("Мастер"));
    }
    Ok(())
}

pub fn set_archived(conn: &Connection, id: i64, archived: bool) -> Result<()> {
    conn.execute(
        "UPDATE master SET is_archived = ?1 WHERE id = ?2",
        params![archived as i64, id],
    )?;
    Ok(())
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Master> {
    let last: String = r.get(1)?;
    let first: String = r.get(2)?;
    let middle: Option<String> = r.get(3)?;
    Ok(Master {
        id: r.get(0)?,
        short_name: short_name(&last, &first, middle.as_deref()),
        last_name: last,
        first_name: first,
        middle_name: middle,
        phone: r.get(4)?,
        inn: r.get(5)?,
        status_id: r.get(6)?,
        status: r.get(7)?,
        payout_method_id: r.get(8)?,
        is_archived: r.get::<_, i64>(9)? == 1,
        note: r.get(10)?,
    })
}

const SELECT: &str = "SELECT m.id, m.last_name, m.first_name, m.middle_name, m.phone, m.inn, m.status_id, s.name,
    m.payout_method_id, m.is_archived, m.note FROM master m JOIN master_status s ON s.id = m.status_id";

pub fn get(conn: &Connection, id: i64) -> Result<Master> {
    conn.query_row(&format!("{SELECT} WHERE m.id = ?1"), [id], row)
        .optional()?
        .ok_or(AppError::NotFound("Мастер"))
}

/// Список мастеров с поиском по фамилии или телефону
pub fn list(conn: &Connection, query: &str, with_archived: bool) -> Result<Vec<Master>> {
    let q = format!("%{}%", query.trim().to_lowercase());
    let sql = format!(
        "{SELECT} WHERE (lower_ru(m.last_name) LIKE ?1 OR m.phone LIKE ?1) AND (?2 = 1 OR m.is_archived = 0)
         ORDER BY m.last_name, m.first_name"
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(params![q, with_archived as i64], row)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

// ---------- договоры ----------

#[derive(Debug, Clone, Deserialize)]
pub struct ContractIn {
    pub master_id: i64,
    pub number: String,
    pub signed_on: String,
    /// процент текстом, как ввел пользователь: «25», «12,5»
    pub commission: String,
}

/// Новый договор становится действующим, прежние договоры мастера – недействующими
pub fn add_contract(conn: &mut Connection, c: &ContractIn) -> Result<i64> {
    let number = validate::required(&c.number, "Номер договора", 20)?;
    let signed = validate::date(&c.signed_on)?;
    let bp = money::parse_percent(&c.commission)?;
    get(conn, c.master_id)?;
    let busy: Option<i64> = conn
        .query_row(
            "SELECT id FROM contract WHERE number = ?1",
            [&number],
            |r| r.get(0),
        )
        .optional()?;
    if busy.is_some() {
        return invalid("Договор с таким номером уже есть");
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE contract SET is_active = 0 WHERE master_id = ?1",
        [c.master_id],
    )?;
    tx.execute(
        "INSERT INTO contract (master_id, number, signed_on, commission_bp, is_active) VALUES (?1, ?2, ?3, ?4, 1)",
        params![c.master_id, number, signed, bp],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

fn crow(r: &rusqlite::Row) -> rusqlite::Result<Contract> {
    let bp: i64 = r.get(4)?;
    Ok(Contract {
        id: r.get(0)?,
        master_id: r.get(1)?,
        number: r.get(2)?,
        signed_on: r.get(3)?,
        commission_bp: bp,
        commission: money::format_percent(bp),
        is_active: r.get::<_, i64>(5)? == 1,
    })
}

pub fn contracts(conn: &Connection, master_id: i64) -> Result<Vec<Contract>> {
    let mut st = conn.prepare(
        "SELECT id, master_id, number, signed_on, commission_bp, is_active FROM contract WHERE master_id = ?1 ORDER BY signed_on DESC, id DESC",
    )?;
    let rows = st.query_map([master_id], crow)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn active_contract(conn: &Connection, master_id: i64) -> Result<Option<Contract>> {
    Ok(conn
        .query_row(
            "SELECT id, master_id, number, signed_on, commission_bp, is_active FROM contract WHERE master_id = ?1 AND is_active = 1",
            [master_id],
            crow,
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    pub fn sample() -> MasterIn {
        MasterIn {
            last_name: "Кызласова".into(),
            first_name: "Елена".into(),
            middle_name: Some("Петровна".into()),
            phone: "+7 913 000-12-34".into(),
            inn: Some("190100000000".into()),
            status_id: 2,
            payout_method_id: 2,
            note: None,
        }
    }

    #[test]
    fn create_and_find_master() {
        let c = db::open_in_memory().unwrap();
        let id = create(&c, &sample()).unwrap();
        let m = get(&c, id).unwrap();
        assert_eq!(m.short_name, "Кызласова Е. П.");
        assert_eq!(m.status, "Самозанятый");
        assert_eq!(list(&c, "кызл", false).unwrap().len(), 1);
    }

    #[test]
    fn master_validation() {
        let c = db::open_in_memory().unwrap();
        let mut m = sample();
        m.inn = Some("123".into());
        assert!(create(&c, &m).is_err());
        let mut m = sample();
        m.last_name = " ".into();
        assert!(create(&c, &m).is_err());
    }

    #[test]
    fn new_contract_replaces_old() {
        let mut c = db::open_in_memory().unwrap();
        let id = create(&c, &sample()).unwrap();
        let ci = |n: &str, p: &str| ContractIn {
            master_id: id,
            number: n.into(),
            signed_on: "2026-01-10".into(),
            commission: p.into(),
        };
        add_contract(&mut c, &ci("3", "30")).unwrap();
        add_contract(&mut c, &ci("9", "25")).unwrap();
        let act = active_contract(&c, id).unwrap().unwrap();
        assert_eq!(act.number, "9");
        assert_eq!(act.commission_bp, 2500);
        assert_eq!(contracts(&c, id).unwrap().len(), 2);
        assert!(
            add_contract(&mut c, &ci("9", "20")).is_err(),
            "номер договора уникален"
        );
        assert!(
            add_contract(&mut c, &ci("10", "101")).is_err(),
            "процент больше 100"
        );
    }
}
