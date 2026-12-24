// Окно Windows-версии без консоли
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use aikhys_server::{mobile, rpc, AppState};
use serde_json::Value;
use std::sync::Arc;
use tauri::Manager;

/// Все обращения окна к данным идут через одну команду, права проверяются в aikhys_server::rpc
#[tauri::command(async)]
fn rpc(
    state: tauri::State<'_, Arc<AppState>>,
    method: String,
    args: Value,
) -> Result<Value, String> {
    rpc::call(&state, &method, args)
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // база лежит в папке данных пользователя; путь можно задать переменной AIKHYS_DB
            let path = match std::env::var("AIKHYS_DB") {
                Ok(p) => std::path::PathBuf::from(p),
                Err(_) => {
                    let dir = app.path().app_data_dir()?;
                    std::fs::create_dir_all(&dir)?;
                    dir.join("aikhys.db")
                }
            };
            let fresh = !path.exists();
            let mut conn = aikhys_core::db::open(&path.to_string_lossy())?;
            if fresh && std::env::args().any(|a| a == "--demo") {
                aikhys_core::demo::fill(&mut conn, &aikhys_server::today())?;
            }
            let state = Arc::new(AppState::new(conn, &path.to_string_lossy()));
            app.manage(state.clone());
            tauri::async_runtime::spawn(async move {
                if let Err(e) = mobile::serve(state).await {
                    eprintln!("HTTP-сервис для телефона не запущен: {e}");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![rpc])
        .run(tauri::generate_context!())
        .expect("не удалось запустить приложение");
}
