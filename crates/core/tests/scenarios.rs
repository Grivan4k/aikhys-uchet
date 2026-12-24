//! Проверка документов на демонстрационной базе (тестовые наборы ТН-4 – ТН-9).
//! Изделия демо-базы: 1–3 Кызласова (25 %), 4–6 Чертыков (20 %), 7–9 Боргоякова (30 %).

use aikhys_core::docs::{
    self, CustomerReturnIn, MasterReturnIn, PayoutIn, ReturnLineIn, SaleIn, SaleLineIn, WriteOffIn,
};
use aikhys_core::rules::ItemStatus;
use aikhys_core::{db, demo, items, reports, users};
use rusqlite::Connection;

const TODAY: &str = "2026-12-21";

fn base() -> Connection {
    let mut c = db::open_in_memory().unwrap();
    demo::fill(&mut c, TODAY).unwrap();
    c
}

fn sell(c: &mut Connection, lines: &[(i64, i64)]) -> aikhys_core::Result<docs::Posted> {
    docs::post_sale(
        c,
        2,
        &SaleIn {
            payment_method_id: 1,
            doc_date: format!("{TODAY} 17:00:00"),
            lines: lines
                .iter()
                .map(|&(item_id, quantity)| SaleLineIn { item_id, quantity })
                .collect(),
        },
    )
}

fn debt(c: &Connection, master: i64) -> i64 {
    docs::debt(c, master, "9999-12-31").unwrap()
}

#[test]
fn demo_debts_match_manual_calculation() {
    let c = base();
    assert_eq!(debt(&c, 1), 435_000); // 3200 + 2600 = 5800, вознаграждение 25 % = 1450
    assert_eq!(debt(&c, 2), 380_000); // 4750 - 20 %
    assert_eq!(debt(&c, 3), 70_800); // 8 магнитов и 4 брелока: 2440 - 732 - выплата 1000
}

#[test]
fn tn4_sold_item_and_quantity_above_stock() {
    let mut c = base();
    let e = sell(&mut c, &[(1, 1)]).unwrap_err().to_string();
    assert!(e.contains("Изделие уже продано"), "{e}");
    // магнитов принято 20, продано 8, остаток 12
    assert!(sell(&mut c, &[(7, 13)])
        .unwrap_err()
        .to_string()
        .contains("В наличии 12 шт."));
    sell(&mut c, &[(7, 12)]).unwrap();
    assert_eq!(items::card(&c, 7).unwrap().status_id, ItemStatus::Sold.id());
}

#[test]
fn tn5_uin_required_for_precious_metal() {
    let mut c = base();
    let e = sell(&mut c, &[(5, 1)]).unwrap_err().to_string();
    assert!(e.contains("Не указан УИН"), "{e}");
    assert!(items::set_uin(&c, 5, "12 34").is_err());
    items::set_uin(&c, 5, "4719001000456").unwrap();
    sell(&mut c, &[(5, 1)]).unwrap();
    // для бижутерии УИН не нужен
    sell(&mut c, &[(8, 1)]).unwrap();
    assert!(items::set_uin(&c, 8, "1").is_err());
}

#[test]
fn sale_is_atomic() {
    let mut c = base();
    // вторая строка нарушает правило – первая тоже не должна провестись
    assert!(sell(&mut c, &[(3, 1), (1, 1)]).is_err());
    assert_eq!(items::card(&c, 3).unwrap().available, 2);
    assert_eq!(debt(&c, 1), 435_000);
}

#[test]
fn repeated_scan_adds_quantity() {
    let mut c = base();
    sell(&mut c, &[(9, 1), (9, 1), (9, 1)]).unwrap();
    assert_eq!(items::card(&c, 9).unwrap().available, 3);
}

#[test]
fn tn7_payout_limit() {
    let mut c = base();
    let p = |c: &mut Connection, a: &str| {
        docs::post_payout(
            c,
            1,
            &PayoutIn {
                master_id: 1,
                amount: a.into(),
                payout_method_id: 2,
                doc_date: TODAY.into(),
            },
        )
    };
    assert!(p(&mut c, "0").is_err());
    assert!(p(&mut c, "4 350,01")
        .unwrap_err()
        .to_string()
        .contains("больше долга 4 350,00"));
    p(&mut c, "4 350").unwrap();
    assert_eq!(debt(&c, 1), 0);
}

#[test]
fn tn8_customer_return() {
    let mut c = base();
    // продажа № 2: строка 1 – 6 магнитов по 180 руб.
    let line_id: i64 = c
        .query_row(
            "SELECT id FROM sale_line WHERE sale_id = 2 AND line_no = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let ret = |c: &mut Connection, q: i64| {
        docs::post_customer_return(
            c,
            2,
            &CustomerReturnIn {
                doc_date: TODAY.into(),
                reason: "Брак".into(),
                lines: vec![ReturnLineIn {
                    sale_line_id: line_id,
                    quantity: q,
                }],
            },
        )
    };
    assert!(ret(&mut c, 7)
        .unwrap_err()
        .to_string()
        .contains("больше, чем продано"));
    ret(&mut c, 1).unwrap();
    assert_eq!(items::card(&c, 7).unwrap().available, 13);
    assert_eq!(debt(&c, 3), 70_800 - 12_600); // К одного магнита: 180 - 54
    assert!(ret(&mut c, 6).is_err(), "вернуть можно еще 5");
    ret(&mut c, 5).unwrap();
    // продажу с возвратом нельзя отменить
    assert!(docs::unpost(&mut c, "sale", 2).is_err());
}

#[test]
fn tn8_master_return() {
    let mut c = base();
    let r = |c: &mut Connection, m: i64, item: i64| {
        docs::post_master_return(
            c,
            1,
            &MasterReturnIn {
                master_id: m,
                doc_date: TODAY.into(),
                lines: vec![SaleLineIn {
                    item_id: item,
                    quantity: 1,
                }],
            },
        )
    };
    assert!(r(&mut c, 2, 4).unwrap_err().to_string().contains("продано"));
    assert!(r(&mut c, 1, 6)
        .unwrap_err()
        .to_string()
        .contains("другого мастера"));
    r(&mut c, 2, 6).unwrap();
    assert_eq!(
        items::card(&c, 6).unwrap().status_id,
        ItemStatus::ReturnedToMaster.id()
    );
    assert!(sell(&mut c, &[(6, 1)])
        .unwrap_err()
        .to_string()
        .contains("возвращено мастеру"));
}

#[test]
fn write_off_compensates_master() {
    let mut c = base();
    docs::post_write_off(
        &mut c,
        1,
        &WriteOffIn {
            item_id: 3,
            quantity: 1,
            reason: "Порча".into(),
            doc_date: TODAY.into(),
        },
    )
    .unwrap();
    assert_eq!(debt(&c, 1), 435_000 + 190_000);
    let card = items::card(&c, 3).unwrap();
    assert_eq!(
        (card.available, card.status_id),
        (1, ItemStatus::OnSale.id())
    );
    docs::post_write_off(
        &mut c,
        1,
        &WriteOffIn {
            item_id: 3,
            quantity: 1,
            reason: "Порча".into(),
            doc_date: TODAY.into(),
        },
    )
    .unwrap();
    assert_eq!(
        items::card(&c, 3).unwrap().status_id,
        ItemStatus::WrittenOff.id()
    );
    // в отчете комиссионера списание видно отдельными строками, сумма строк равна начисленному
    let r = reports::commission_report(&c, 1, "2026-12-01", TODAY).unwrap();
    let wo: Vec<_> = r
        .lines
        .iter()
        .filter(|l| l.name.contains("списание"))
        .collect();
    assert_eq!(wo.len(), 2);
    assert_eq!(wo[0].master_amount, "1 900,00");
    let kop = |t: &str| aikhys_core::money::parse_rub(t).unwrap();
    let sum: i64 = r.lines.iter().map(|l| kop(&l.master_amount)).sum();
    assert_eq!(sum, kop(&r.accrued));
}

#[test]
fn unpost_sale_returns_item() {
    let mut c = base();
    let s = sell(&mut c, &[(6, 1)]).unwrap();
    assert_eq!(items::card(&c, 6).unwrap().status_id, ItemStatus::Sold.id());
    docs::unpost(&mut c, "sale", s.id).unwrap();
    assert_eq!(
        items::card(&c, 6).unwrap().status_id,
        ItemStatus::OnSale.id()
    );
    assert_eq!(debt(&c, 2), 380_000);
}

#[test]
fn price_change_keeps_history() {
    let mut c = base();
    items::change_price(&mut c, 2, 6, "8 200", "Заявление от 21.12.2026", TODAY).unwrap();
    let card = items::card(&c, 6).unwrap();
    assert_eq!(card.price_kop, 820_000);
    let h = items::price_history(&c, 6).unwrap();
    assert_eq!(
        (h[0].old_price.as_str(), h[0].new_price.as_str()),
        ("7 900,00", "8 200,00")
    );
    assert!(
        items::change_price(&mut c, 2, 1, "100", "Заявление", TODAY).is_err(),
        "у проданного изделия цену не меняют"
    );
    // продажа идет по новой цене
    sell(&mut c, &[(6, 1)]).unwrap();
    assert_eq!(debt(&c, 2), 380_000 + 656_000);
}

#[test]
fn reports_on_demo_base() {
    let c = base();
    let day = reports::day_sales(&c, TODAY).unwrap();
    assert_eq!(
        (day.checks, day.total_kop, day.cash_kop, day.card_kop),
        (2, 831_000, 36_000, 795_000)
    );
    let r = reports::reminders(&c, TODAY).unwrap();
    assert_eq!((r.without_uin, r.masters_with_debt), (1, 3));
    assert_eq!(r.debt_total, "8 858,00");
    let d = reports::debts(&c, "2026-12-01", "2026-12-31").unwrap();
    assert_eq!(d.len(), 3);
    let rep = reports::commission_report(&c, 3, "2026-12-01", "2026-12-31").unwrap();
    assert_eq!(
        (
            rep.revenue.as_str(),
            rep.commission.as_str(),
            rep.paid.as_str(),
            rep.debt_end.as_str()
        ),
        ("2 440,00", "732,00", "1 000,00", "708,00")
    );
    assert_eq!(rep.debt_start, "0,00");
    let j = reports::journal(&c, None, "2026-01-01", "2026-12-31", None).unwrap();
    assert_eq!(j.len(), 3 + 4 + 1);
    assert!(!reports::stock(&c).unwrap().is_empty());
}

#[test]
fn tn9_login() {
    let c = base();
    assert!(users::login(&c, "seller", demo::DEMO_PASSWORD).is_ok());
    let e = users::login(&c, "seller", "wrong-pass")
        .unwrap_err()
        .to_string();
    let e2 = users::login(&c, "nobody", "wrong-pass")
        .unwrap_err()
        .to_string();
    assert_eq!(e, e2, "сообщение не подсказывает, что именно неверно");
    assert!(users::create(
        &c,
        &users::UserIn {
            login: "new".into(),
            password: "1234567".into(),
            last_name: "А".into(),
            first_name: "Б".into(),
            role_id: 2
        }
    )
    .is_err());
    assert!(
        users::set_active(&c, 1, false).is_err(),
        "последний администратор"
    );
}

#[test]
fn sales_for_period_and_stock_by_master() {
    let c = base();
    // декабрь: 05.12 шапка 2600, 12.12 магниты 6 × 180 и брелоки 4 × 250, сегодня магниты 2 × 180, сумка 3200 и подвеска 4750
    let dec = reports::sales(&c, "2026-12-01", TODAY).unwrap();
    assert_eq!(dec.checks, 4);
    assert_eq!(
        dec.total_kop,
        260_000 + 108_000 + 100_000 + 36_000 + 320_000 + 475_000
    );
    let mid = reports::sales(&c, "2026-12-10", "2026-12-15").unwrap();
    assert_eq!((mid.checks, mid.total_kop), (1, 208_000));
    assert_eq!(reports::day_sales(&c, TODAY).unwrap().checks, 2);
    let by_master = reports::stock_by_master(&c).unwrap();
    let kyz = by_master
        .iter()
        .find(|r| r.master.starts_with("Кызласова"))
        .unwrap();
    // у Кызласовой в продаже только тапочки: 2 пары по 1900
    assert_eq!(
        (kyz.items, kyz.pieces, kyz.sum.as_str()),
        (1, 2, "3 800,00")
    );
    let total: i64 = by_master.iter().map(|r| r.pieces).sum();
    let by_cat: i64 = reports::stock(&c).unwrap().iter().map(|r| r.pieces).sum();
    assert_eq!(
        total, by_cat,
        "остатки по мастерам и по категориям сходятся"
    );
}
