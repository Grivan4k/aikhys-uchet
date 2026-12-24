//! HTTP-сервис для мобильного помощника продавца. Только чтение: маршруты принимают GET,
//! на другие методы axum отвечает 405. Каждый запрос проверяется по коду подключения.

use crate::{today, AppState};
use aikhys_core::{items, reports, AppError};
use axum::extract::{Query, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

pub const PORT: u16 = 8765;

fn err(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": msg }))).into_response()
}

fn from_app(e: AppError) -> Response {
    match e {
        AppError::NotFound(_) => err(StatusCode::NOT_FOUND, "Изделие не найдено"),
        other => err(StatusCode::INTERNAL_SERVER_ERROR, &other.to_string()),
    }
}

async fn check_key(State(st): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    if req.method() == Method::OPTIONS {
        return next.run(req).await;
    }
    let expected = {
        let conn = st.db.lock().unwrap();
        crate::mobile_code(&conn).ok()
    };
    let given = req
        .headers()
        .get("x-key")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    match (expected, given) {
        (Some(e), Some(g)) if e == g => next.run(req).await,
        _ => err(StatusCode::UNAUTHORIZED, "Неверный код подключения"),
    }
}

async fn ping() -> Response {
    Json(json!({ "shop": "Ай Хыс", "ok": true })).into_response()
}

#[derive(Deserialize)]
struct ItemQuery {
    barcode: Option<String>,
    q: Option<String>,
}

async fn find_items(State(st): State<Arc<AppState>>, Query(q): Query<ItemQuery>) -> Response {
    let conn = st.db.lock().unwrap();
    if let Some(code) = q.barcode {
        return match items::by_barcode(&conn, &code) {
            Ok(card) => Json(card).into_response(),
            Err(e) => from_app(e),
        };
    }
    let text = q.q.unwrap_or_default();
    if text.trim().chars().count() < 2 {
        return err(StatusCode::BAD_REQUEST, "Введите не меньше двух букв");
    }
    let f = items::ItemFilter {
        query: text,
        ..Default::default()
    };
    match items::search(&conn, &f, 30) {
        Ok(list) => Json(list).into_response(),
        Err(e) => from_app(e),
    }
}

async fn sales_today(State(st): State<Arc<AppState>>) -> Response {
    let conn = st.db.lock().unwrap();
    match reports::day_sales(&conn, &today()) {
        Ok(d) => Json(d).into_response(),
        Err(e) => from_app(e),
    }
}

async fn stock(State(st): State<Arc<AppState>>) -> Response {
    let conn = st.db.lock().unwrap();
    match reports::stock(&conn) {
        Ok(s) => Json(s).into_response(),
        Err(e) => from_app(e),
    }
}

pub fn router(state: Arc<AppState>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET])
        .allow_headers([
            header::HeaderName::from_static("x-key"),
            header::CONTENT_TYPE,
        ]);
    Router::new()
        .route("/api/ping", get(ping))
        .route("/api/items", get(find_items))
        .route("/api/sales/today", get(sales_today))
        .route("/api/stock", get(stock))
        .layer(middleware::from_fn_with_state(state.clone(), check_key))
        .layer(cors)
        .with_state(state)
        .fallback(|| async { err(StatusCode::NOT_FOUND, "Нет такого адреса") })
        .layer(axum::middleware::map_response(
            |mut r: Response| async move {
                r.headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                r
            },
        ))
}

/// Запуск сервиса на всех адресах компьютера, чтобы телефон в той же сети Wi-Fi мог подключиться
pub async fn serve(state: Arc<AppState>) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", PORT)).await?;
    axum::serve(listener, router(state)).await
}

/// Адрес компьютера в локальной сети (пакеты при этом не отправляются)
pub fn local_addresses() -> Vec<String> {
    let s =
        std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.168.0.1:9").map(|_| s));
    match s.and_then(|s| s.local_addr()) {
        Ok(a) if !a.ip().is_unspecified() => vec![a.ip().to_string()],
        _ => vec!["127.0.0.1".into()],
    }
}
