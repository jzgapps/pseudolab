//! PseudoLab — app de escritorio (Tauri 2).
//!
//! La UI es la misma que la web (`site/rust/index.html` + `site/app/...`)
//! y el motor es el mismo WASM de `web-rust/js`. Aquí solo se añaden los
//! comandos de archivo (diálogos nativos con `rfd`), que el bridge
//! `rust/js/tauri-bridge.js` expone como `window.pseudolab` (misma API que
//! la app Electron).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
struct OpenedFile {
    name: String,
    content: String,
    file_path: Option<String>,
}

#[derive(Serialize)]
struct SavedFile {
    name: String,
    file_path: Option<String>,
}

fn nombre_de(path: &PathBuf, fallback: &str) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| fallback.to_string())
}

/// Diálogo Abrir (.psc/.txt) + lectura UTF-8. Devuelve `null` si cancela.
#[tauri::command]
fn open_psc() -> Option<OpenedFile> {
    let path = rfd::FileDialog::new()
        .add_filter("Pseudocódigo PSeInt", &["psc", "txt"])
        .pick_file()?;
    let content = std::fs::read_to_string(&path).ok()?;
    Some(OpenedFile {
        name: nombre_de(&path, "sin título.psc"),
        content,
        file_path: Some(path.to_string_lossy().into_owned()),
    })
}

/// Diálogo Guardar (si no hay `file_path`) + escritura UTF-8.
#[tauri::command]
fn save_psc(name: String, content: String, file_path: Option<String>) -> Option<SavedFile> {
    let path = match file_path {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => rfd::FileDialog::new()
            .add_filter("Pseudocódigo PSeInt", &["psc", "txt"])
            .set_file_name(&name)
            .save_file()?,
    };
    std::fs::write(&path, content).ok()?;
    Some(SavedFile {
        name: nombre_de(&path, &name),
        file_path: Some(path.to_string_lossy().into_owned()),
    })
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![open_psc, save_psc])
        .run(tauri::generate_context!())
        .expect("error while running PseudoLab");
}
