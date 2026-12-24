//! Непроведенные документы, журнал с отбором по мастеру, восстановление из копии (ФТ-16, ФТ-17, П-10).
//! Изделия демо-базы: 1–3 Кызласова (25 %), 4–6 Чертыков (20 %), 7–9 Боргоякова (30 %).

use aikhys_core::docs::{self, PayoutIn, SaleIn, SaleLineIn};
use aikhys_core::items::{self, IntakeIn, IntakeLineIn, ItemFilter, JewelryIn, PreciousIn};
use aikhys_core::rules::ItemStatus;
use aikhys_core::{db, demo, drafts, reports};
use rusqlite::Connection;

const TODAY: &str = "2026-12-21";

fn base() -> Connection {
    let mut c = db::open_in_memory().unwrap();
    demo::fill(&mut c, TODAY).unwrap();
    c
}

fn sale(lines: &[(i64, i64)]) -> SaleIn {
    SaleIn {
        payment_method_id: 1,
        doc_date: format!("{TODAY} 17:00:00"),
        lines: lines
            .iter()
            .map(|&(item_id, quantity)| SaleLineIn { item_id, quantity })
            .collect(),
    }
}

fn available(c: &Connection, id: i64) -> i64 {
    items::card(c, id).unwrap().available
}

#[test]
fn sale_draft_keeps_stock_and_posts_under_same_number() {
    let mut c = base();
    let before = available(&c, 7);
    let d = drafts::save_sale(&mut c, 2, &sale(&[(7, 2)]), None).unwrap();
    assert_eq!(available(&c, 7), before, "черновик не меняет остаток");
    // черновик перезаписывается, номер сохраняется
    let d2 = drafts::save_sale(&mut c, 2, &sale(&[(7, 3), (9, 1)]), Some(d.id)).unwrap();
    assert_eq!(d2.number, d.number);
    assert_eq!(drafts::sale_lines(&c, d.id).unwrap(), vec![(7, 3), (9, 1)]);
    // в черновик можно записать и проданное изделие, но провести его нельзя
    drafts::save_sale(&mut c, 2, &sale(&[(1, 1)]), Some(d.id)).unwrap();
    let e = drafts::post_sale(&mut c, 2, &sale(&[(1, 1)]), Some(d.id)).unwrap_err();
    assert!(e.to_string().contains("Изделие уже продано"), "{e}");
    assert!(!drafts::is_posted(&c, "sale", d.id).unwrap());
    let p = drafts::post_sale(&mut c, 2, &sale(&[(7, 3)]), Some(d.id)).unwrap();
    assert_eq!(p.number, d.number);
    assert_eq!(available(&c, 7), before - 3);
    // проведенный документ нельзя перезаписать как черновик (П-10)
    assert!(drafts::save_sale(&mut c, 2, &sale(&[(7, 1)]), Some(d.id)).is_err());
}

#[test]
fn repost_after_unpost_checks_rules_again() {
    let mut c = base();
    let p = docs::post_sale(&mut c, 2, &sale(&[(5, 1)])).unwrap_err();
    assert!(p.to_string().contains("УИН"), "серьги без УИН не продаются");
    let p = docs::post_sale(&mut c, 2, &sale(&[(6, 1)])).unwrap();
    docs::unpost(&mut c, "sale", p.id).unwrap();
    assert_eq!(
        items::card(&c, 6).unwrap().status_id,
        ItemStatus::OnSale.id()
    );
    // пока продажа не проведена, нож продали другим документом
    docs::post_sale(&mut c, 2, &sale(&[(6, 1)])).unwrap();
    let e = drafts::repost(&mut c, "sale", p.id).unwrap_err();
    assert!(e.to_string().contains("Изделие уже продано"), "{e}");
    // проведенный документ провести повторно нельзя
    let e = drafts::repost(&mut c, "intake", 1).unwrap_err();
    assert!(e.to_string().contains("отмените проведение"), "{e}");
}

#[test]
fn repost_payout_respects_debt() {
    let mut c = base();
    let pay = |c: &mut Connection, amount: &str| {
        docs::post_payout(
            c,
            1,
            &PayoutIn {
                master_id: 2,
                amount: amount.into(),
                payout_method_id: 1,
                doc_date: TODAY.into(),
            },
        )
    };
    let p = pay(&mut c, "3 800").unwrap();
    docs::unpost(&mut c, "payout", p.id).unwrap();
    pay(&mut c, "1 000").unwrap(); // долг 2 800
    let e = drafts::repost(&mut c, "payout", p.id).unwrap_err();
    assert_eq!(e.to_string(), "Сумма больше долга 2 800,00 руб.");
}

#[test]
fn only_unposted_documents_are_deleted() {
    let mut c = base();
    let e = drafts::delete(&mut c, "sale", 1).unwrap_err();
    assert!(e.to_string().contains("отмените проведение"), "{e}");
    let d = drafts::save_sale(&mut c, 2, &sale(&[(8, 1)]), None).unwrap();
    drafts::delete(&mut c, "sale", d.id).unwrap();
    assert!(drafts::is_posted(&c, "sale", d.id).is_err());
    // по продаже 2 оформлен возврат: после отмены проведения удалить ее нельзя
    docs::post_customer_return(
        &mut c,
        2,
        &docs::CustomerReturnIn {
            doc_date: TODAY.into(),
            reason: "Брак".into(),
            lines: vec![docs::ReturnLineIn {
                sale_line_id: 2,
                quantity: 1,
            }],
        },
    )
    .unwrap();
    docs::unpost(&mut c, "customer_return", 1).unwrap();
    docs::unpost(&mut c, "sale", 2).unwrap();
    let e = drafts::delete(&mut c, "sale", 2).unwrap_err();
    assert!(e.to_string().contains("возврата"), "{e}");
}

fn ring(price: &str, uin: Option<&str>) -> IntakeLineIn {
    IntakeLineIn {
        name: "Кольцо «Тамга»".into(),
        category_id: 1,
        material_id: 1,
        price: price.into(),
        quantity: 1,
        description: None,
        jewelry: Some(JewelryIn {
            kind_id: 1,
            size: Some("17,5".into()),
            precious: Some(PreciousIn {
                metal_id: 1,
                fineness: 925,
                weight: "4,1".into(),
                uin: uin.map(Into::into),
            }),
            inserts: vec![],
        }),
    }
}

#[test]
fn intake_draft_is_edited_and_posted() {
    let mut c = base();
    let contract: i64 = c
        .query_row(
            "SELECT id FROM contract WHERE master_id = 2 AND is_active = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let doc = |price: &str| IntakeIn {
        contract_id: contract,
        doc_date: TODAY.into(),
        lines: vec![ring(price, Some("4719001000777"))],
    };
    let id = drafts::save_intake(&mut c, 2, &doc("3 900"), None).unwrap();
    let in_sale = |c: &Connection| {
        items::search(
            c,
            &ItemFilter {
                query: "тамга".into(),
                only_available: true,
                ..Default::default()
            },
            10,
        )
        .unwrap()
        .len()
    };
    assert_eq!(in_sale(&c), 0, "изделия непроведенного приема не продаются");
    drafts::save_intake(&mut c, 2, &doc("4 100"), Some(id)).unwrap();
    let (master, form) = drafts::intake_form(&c, id).unwrap();
    assert_eq!(master, 2);
    assert_eq!(form.lines.len(), 1);
    assert_eq!(form.lines[0].price, "4 100,00");
    let p = form.lines[0]
        .jewelry
        .as_ref()
        .unwrap()
        .precious
        .as_ref()
        .unwrap();
    assert_eq!((p.weight.as_str(), p.fineness), ("4,1", 925));
    drafts::repost(&mut c, "intake", id).unwrap();
    assert_eq!(in_sale(&c), 1);
}

#[test]
fn journal_filter_by_master() {
    let c = base();
    let all = reports::journal(&c, None, "2026-01-01", "2026-12-31", None).unwrap();
    let borg = reports::journal(&c, None, "2026-01-01", "2026-12-31", Some(3)).unwrap();
    assert!(borg.len() < all.len());
    let kinds: Vec<&str> = borg.iter().map(|r| r.kind.as_str()).collect();
    // прием, две продажи магнитов и брелоков и выплата Боргояковой
    assert!(
        kinds.contains(&"intake") && kinds.contains(&"payout"),
        "{kinds:?}"
    );
    assert_eq!(kinds.iter().filter(|k| **k == "sale").count(), 2);
}

#[test]
fn restore_from_backup() {
    let dir = std::env::temp_dir().join(format!("aikhys-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("copy.db");
    let _ = std::fs::remove_file(&copy);
    let mut c = base();
    db::backup(&c, &copy.to_string_lossy()).unwrap();
    docs::post_sale(&mut c, 2, &sale(&[(8, 1)])).unwrap();
    assert_eq!(available(&c, 8), 0);
    db::restore(&mut c, &copy.to_string_lossy()).unwrap();
    assert_eq!(available(&c, 8), 1, "после восстановления продажи нет");
    // посторонний файл не принимается, рабочая база не меняется
    let junk = dir.join("junk.db");
    std::fs::write(&junk, b"not a database").unwrap();
    assert!(db::restore(&mut c, &junk.to_string_lossy()).is_err());
    assert!(db::restore(&mut c, "/nonexistent/aikhys.db").is_err());
    assert_eq!(available(&c, 8), 1);
    std::fs::remove_dir_all(&dir).ok();
}
