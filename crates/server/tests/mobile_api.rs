//! ТН-10: HTTP-сервис мобильного приложения

use aikhys_server::{mobile, AppState};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use std::sync::Arc;
use tower::ServiceExt;

fn app() -> axum::Router {
    let mut c = aikhys_core::db::open_in_memory().unwrap();
    aikhys_core::demo::fill(&mut c, "2026-12-21").unwrap();
    mobile::router(Arc::new(AppState::new(c, ":memory:")))
}

async fn send(method: &str, uri: &str, key: Option<&str>) -> (StatusCode, serde_json::Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(k) = key {
        b = b.header("x-key", k);
    }
    let resp = app().oneshot(b.body(Body::empty()).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

#[tokio::test]
async fn item_by_barcode_with_right_code() {
    let (s, v) = send("GET", "/api/items?barcode=000004", Some("4826")).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["name"], "Подвеска «Ворон»");
    assert_eq!(v["master"], "Чертыков А. И.");
}

#[tokio::test]
async fn unknown_barcode_is_404() {
    let (s, v) = send("GET", "/api/items?barcode=999999", Some("4826")).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert_eq!(v["error"], "Изделие не найдено");
}

#[tokio::test]
async fn wrong_or_missing_code_is_401() {
    assert_eq!(
        send("GET", "/api/items?barcode=000004", Some("0000"))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send("GET", "/api/items?barcode=000004", None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn changing_methods_are_405() {
    for m in ["POST", "PUT", "DELETE"] {
        assert_eq!(
            send(m, "/api/items", Some("4826")).await.0,
            StatusCode::METHOD_NOT_ALLOWED,
            "{m}"
        );
    }
}

#[tokio::test]
async fn search_stock_and_day() {
    let (s, v) = send(
        "GET",
        "/api/items?q=%D0%B2%D0%BE%D1%80%D0%BE%D0%BD",
        Some("4826"),
    )
    .await; // «ворон»
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert_eq!(
        send("GET", "/api/stock", Some("4826")).await.0,
        StatusCode::OK
    );
    assert_eq!(
        send("GET", "/api/sales/today", Some("4826")).await.0,
        StatusCode::OK
    );
}
