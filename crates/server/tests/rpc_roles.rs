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
