//! Мобильный помощник продавца. Вся логика в интерфейсе (ui/app.js): он обращается
//! к HTTP-сервису настольного приложения. Rust-часть подключает только сканер штрихкодов.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
    builder
        .run(tauri::generate_context!())
        .expect("не удалось запустить приложение");
}
