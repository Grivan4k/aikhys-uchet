//! Запуск интерфейса настольного приложения в обычном браузере – для разработки,
//! снимков экрана и проверки форм без сборки Tauri.
//! cargo run -p aikhys-server --bin aikhys-devweb -- <база.db> <каталог ui> [--demo]

use aikhys_server::{mobile, rpc, AppState};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tower_http::services::ServeDir;

#[derive(Deserialize)]
struct Call {
    method: String,
    #[serde(default)]
    args: Value,
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let db_path = args.get(1).cloned().unwrap_or_else(|| "dev.db".into());
    let ui = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "apps/desktop/ui".into());
    let fresh = !std::path::Path::new(&db_path).exists();
    let mut conn = aikhys_core::db::open(&db_path).expect("база данных");
    if fresh && args.iter().any(|a| a == "--demo") {
        aikhys_core::demo::fill(&mut conn, &aikhys_server::today()).expect("демо-данные");
    }
    let state = Arc::new(AppState::new(conn, &db_path));
    let st = state.clone();
    tokio::spawn(mobile::serve(state.clone()));
    let app = Router::new()
        .route(
            "/rpc",
            post(move |Json(c): Json<Call>| {
                let st = st.clone();
                async move {
                    match rpc::call(&st, &c.method, c.args) {
                        Ok(v) => Json(json!({ "ok": v })),
                        Err(e) => Json(json!({ "error": e })),
                    }
                }
            }),
        )
        .fallback_service(ServeDir::new(ui));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .unwrap();
    println!(
        "http://127.0.0.1:8080  (мобильный сервис на порту {})",
        mobile::PORT
    );
    axum::serve(listener, app).await.unwrap();
}
