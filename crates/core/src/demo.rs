//! Демонстрационные данные для показа программы и ручного тестирования.
//! В рабочую базу не загружаются: только по ключу запуска --demo.

use crate::docs::{self, PayoutIn, SaleIn, SaleLineIn};
use crate::error::Result;
use crate::items::{self, InsertIn, IntakeIn, IntakeLineIn, JewelryIn, PreciousIn};
use crate::masters::{self, ContractIn, MasterIn};
use crate::{refs, users};
use rusqlite::Connection;

pub const ADMIN_LOGIN: &str = "admin";
pub const SELLER_LOGIN: &str = "seller";
pub const DEMO_PASSWORD: &str = "demo1234";

fn line(
    name: &str,
    cat: i64,
    mat: i64,
    price: &str,
    qty: i64,
    j: Option<JewelryIn>,
) -> IntakeLineIn {
    IntakeLineIn {
        name: name.into(),
        category_id: cat,
        material_id: mat,
        price: price.into(),
        quantity: qty,
        description: None,
        jewelry: j,
    }
}

pub fn fill(conn: &mut Connection, today: &str) -> Result<()> {
    let admin = users::create(
        conn,
        &users::UserIn {
            login: ADMIN_LOGIN.into(),
            password: DEMO_PASSWORD.into(),
            last_name: "Майнагашева".into(),
            first_name: "Ольга".into(),
            role_id: users::ROLE_ADMIN,
        },
    )?;
    let seller = users::create(
        conn,
        &users::UserIn {
            login: SELLER_LOGIN.into(),
            password: DEMO_PASSWORD.into(),
            last_name: "Тодышева".into(),
            first_name: "Лидия".into(),
            role_id: users::ROLE_SELLER,
        },
    )?;
    let cat = |n: &str| refs::add(conn, "category", n);
    let c_jew = cat("Украшения")?;
    let c_felt = cat("Изделия из войлока")?;
    let c_horn = cat("Изделия из рога и кости")?;
    let c_souv = cat("Сувениры")?;
    let mat = |n: &str| refs::add(conn, "material", n);
    let m_silver = mat("Серебро")?;
    let m_felt = mat("Войлок")?;
    let m_horn = mat("Рог марала")?;
    let m_bead = mat("Бисер")?;
    let m_wood = mat("Дерево")?;
    let turq = refs::add(conn, "insert_kind", "Бирюза")?;
    let _ = refs::add(conn, "insert_kind", "Сердолик")?;
    let coral = refs::add(conn, "insert_kind", "Коралл")?;

    let mi = |l: &str, f: &str, m: &str, st: i64| MasterIn {
        last_name: l.into(),
        first_name: f.into(),
        middle_name: Some(m.into()),
        phone: "+7 913 000-00-00".into(),
        inn: None,
        status_id: st,
        payout_method_id: 2,
        note: None,
    };
    let kyz = masters::create(conn, &mi("Кызласова", "Елена", "Петровна", 2))?;
    let cher = masters::create(conn, &mi("Чертыков", "Аркадий", "Иванович", 1))?;
    let borg = masters::create(conn, &mi("Боргоякова", "Надежда", "Семеновна", 1))?;
    let ct = |c: &mut Connection, m: i64, n: &str, p: &str| {
        masters::add_contract(
            c,
            &ContractIn {
                master_id: m,
                number: n.into(),
                signed_on: "2026-09-02".into(),
                commission: p.into(),
            },
        )
    };
    let k_kyz = ct(conn, kyz, "9", "25")?;
    let k_cher = ct(conn, cher, "17", "20")?;
    let k_borg = ct(conn, borg, "21", "30")?;

    let silver = |kind: i64, w: &str, uin: Option<&str>, inserts: Vec<InsertIn>| JewelryIn {
        kind_id: kind,
        size: None,
        precious: Some(PreciousIn {
            metal_id: 1,
            fineness: 925,
            weight: w.into(),
            uin: uin.map(String::from),
        }),
        inserts,
    };
    let i1 = items::create_intake(
        conn,
        seller,
        &IntakeIn {
            contract_id: k_kyz,
            doc_date: "2026-09-10".into(),
            lines: vec![
                line("Войлочная сумка «Тайга»", c_felt, m_felt, "3 200", 1, None),
                line(
                    "Шапка войлочная с орнаментом",
                    c_felt,
                    m_felt,
                    "2 600",
                    1,
                    None,
                ),
                line("Тапочки войлочные", c_felt, m_felt, "1 900", 2, None),
            ],
        },
    )?;
    let i2 = items::create_intake(
        conn,
        seller,
        &IntakeIn {
            contract_id: k_cher,
            doc_date: "2026-12-15".into(),
            lines: vec![
                line(
                    "Подвеска «Ворон»",
                    c_jew,
                    m_silver,
                    "4 750",
                    1,
                    Some(silver(3, "6,8", Some("4719001000123"), vec![])),
                ),
                line(
                    "Серьги «Солнце»",
                    c_jew,
                    m_silver,
                    "5 300",
                    1,
                    Some(silver(
                        2,
                        "7,2",
                        None,
                        vec![InsertIn {
                            insert_kind_id: turq,
                            quantity: 2,
                            weight: Some("0,9".into()),
                        }],
                    )),
                ),
                line("Нож с рукоятью из рога", c_horn, m_horn, "7 900", 1, None),
            ],
        },
    )?;
    let i3 = items::create_intake(
        conn,
        seller,
        &IntakeIn {
            contract_id: k_borg,
            doc_date: "2026-12-01".into(),
            lines: vec![
                line("Магнит «Хурээ»", c_souv, m_wood, "180", 20, None),
                line(
                    "Браслет из бисера «Степь»",
                    c_jew,
                    m_bead,
                    "950",
                    1,
                    Some(JewelryIn {
                        kind_id: 4,
                        size: Some("18".into()),
                        precious: None,
                        inserts: vec![InsertIn {
                            insert_kind_id: coral,
                            quantity: 6,
                            weight: None,
                        }],
                    }),
                ),
                line("Брелок «Конь»", c_souv, m_wood, "250", 10, None),
            ],
        },
    )?;
    for i in [i1, i2, i3] {
        items::post_intake(conn, i)?;
    }
    let sale = |c: &mut Connection, d: &str, pm: i64, l: Vec<(i64, i64)>| {
        docs::post_sale(
            c,
            seller,
            &SaleIn {
                payment_method_id: pm,
                doc_date: d.into(),
                lines: l
                    .into_iter()
                    .map(|(item_id, quantity)| SaleLineIn { item_id, quantity })
                    .collect(),
            },
        )
    };
    // изделия: 1-3 Кызласова, 4-6 Чертыков, 7-9 Боргоякова
    sale(conn, "2026-12-05 12:10:00", 2, vec![(2, 1)])?;
    sale(conn, "2026-12-12 15:40:00", 1, vec![(7, 6), (9, 4)])?;
    sale(conn, &format!("{today} 11:05:00"), 1, vec![(7, 2)])?;
    sale(conn, &format!("{today} 16:42:00"), 2, vec![(1, 1), (4, 1)])?;
    docs::post_payout(
        conn,
        admin,
        &PayoutIn {
            master_id: borg,
            amount: "1 000".into(),
            payout_method_id: 2,
            doc_date: "2026-12-14".into(),
        },
    )?;
    refs::set_setting(conn, "mobile_code", "4826")?;
    Ok(())
}
