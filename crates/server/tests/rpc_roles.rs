//! ТН-9: права пользователей проверяются в командах, а не только в меню

use aikhys_server::{rpc, AppState};
use serde_json::json;

fn state() -> AppState {
    let mut c = aikhys_core::db::open_in_memory().unwrap();
    aikhys_core::demo::fill(&mut c, "2026-12-21").unwrap();
    AppState::new(c, ":memory:")
}

#[test]
fn seller_cannot_pay_out() {
    let st = state();
    assert!(rpc::call(&st, "masters.list", json!({}))
        .unwrap_err()
        .contains("Войдите"));
    rpc::call(
        &st,
        "auth.login",
        json!({"login": "seller", "password": "demo1234"}),
    )
    .unwrap();
    assert!(rpc::call(&st, "masters.list", json!({})).is_ok());
    let e = rpc::call(
        &st,
        "payout.post",
        json!({"master_id": 1, "amount": "100", "payout_method_id": 1, "doc_date": ""}),
    )
    .unwrap_err();
    assert_eq!(e, "Недостаточно прав");
    assert_eq!(
        rpc::call(&st, "users.list", json!({})).unwrap_err(),
        "Недостаточно прав"
    );
    rpc::call(&st, "auth.logout", json!({})).unwrap();
    rpc::call(
        &st,
        "auth.login",
        json!({"login": "admin", "password": "demo1234"}),
    )
    .unwrap();
    assert!(rpc::call(
        &st,
        "payout.post",
        json!({"master_id": 1, "amount": "100", "payout_method_id": 1, "doc_date": ""})
    )
    .is_ok());
}

#[test]
fn five_wrong_passwords_lock_login() {
    let st = state();
    for _ in 0..5 {
        assert!(rpc::call(
            &st,
            "auth.login",
            json!({"login": "seller", "password": "badbadbad"})
        )
        .is_err());
    }
    let e = rpc::call(
        &st,
        "auth.login",
        json!({"login": "seller", "password": "demo1234"}),
    )
    .unwrap_err();
    assert!(e.contains("заблокирован"), "{e}");
}

#[test]
fn admin_is_created_only_once() {
    let st = AppState::new(aikhys_core::db::open_in_memory().unwrap(), ":memory:");
    assert_eq!(
        rpc::call(&st, "setup.needed", json!({})).unwrap(),
        json!(true)
    );
    let u = json!({"login": "boss", "password": "12345678", "last_name": "А", "first_name": "Б", "role_id": 2});
    rpc::call(&st, "setup.create_admin", u.clone()).unwrap();
    assert_eq!(
        rpc::call(&st, "setup.create_admin", u).unwrap_err(),
        "Недостаточно прав"
    );
    let me = rpc::call(
        &st,
        "auth.login",
        json!({"login": "boss", "password": "12345678"}),
    )
    .unwrap();
    assert_eq!(me["role_id"], 1, "первый пользователь всегда администратор");
}

#[test]
fn seller_keeps_drafts_but_not_admin_documents() {
    let st = state();
    rpc::call(
        &st,
        "auth.login",
        json!({"login": "seller", "password": "demo1234"}),
    )
    .unwrap();
    // продавец записывает продажу без проведения, открывает и удаляет ее
    let d = rpc::call(
        &st,
        "sale.save",
        json!({"payment_method_id": 1, "lines": [{"item_id": 8, "quantity": 1}]}),
    )
    .unwrap();
    let id = d["id"].as_i64().unwrap();
    assert_eq!(d["posted"], json!(false));
    let f = rpc::call(&st, "sale.form", json!({"id": id})).unwrap();
    assert_eq!(f["lines"][0]["item_id"], 8);
    rpc::call(&st, "docs.delete", json!({"kind": "sale", "id": id})).unwrap();
    // выплаты и восстановление базы – только администратор
    assert_eq!(
        rpc::call(&st, "docs.repost", json!({"kind": "payout", "id": 1})).unwrap_err(),
        "Недостаточно прав"
    );
    assert_eq!(
        rpc::call(&st, "backup.restore", json!({"path": "/tmp/x.db"})).unwrap_err(),
        "Недостаточно прав"
    );
}
