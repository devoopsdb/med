//! Настройки приложения: `settings.json` в папке конфигурации.
//!
//! Чтение — чистое: `get_settings` ничего не пишет и сообщает состояние файла,
//! а восстановление делает фронтенд одним вызовом `set_language`. Так писатель
//! остаётся один, и чтение можно проверить тестом «файл не менялся».

use crate::i18n::{tr1, tr2, Key, Lang};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const SETTINGS_VERSION: u32 = 1;
const FILE_NAME: &str = "settings.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsState {
    /// Файл прочитан, язык распознан.
    Ok,
    /// Файла нет — это нормальный первый запуск.
    Missing,
    /// Файл есть, но не читается, не разбирается или содержит неизвестный язык.
    Invalid,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingsSnapshot {
    pub language: String,
    pub settings_state: SettingsState,
}

#[derive(Debug, Deserialize, Serialize)]
struct SettingsFile {
    version: u32,
    language: String,
}

impl SettingsFile {
    fn new(lang: Lang) -> Self {
        Self {
            version: SETTINGS_VERSION,
            language: lang.code().to_string(),
        }
    }
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join(FILE_NAME))
        .map_err(|e| tr1(Lang::Az, Key::DataDirResolve, e))
}

/// Читает язык и состояние файла. Никогда не возвращает ошибку: непрочитанное
/// или непонятное содержимое — это `Invalid` и язык по умолчанию.
pub fn read_language(path: &Path) -> (Lang, SettingsState) {
    let Ok(text) = fs::read_to_string(path) else {
        return (Lang::Az, SettingsState::Missing);
    };
    let Ok(file) = serde_json::from_str::<SettingsFile>(&text) else {
        return (Lang::Az, SettingsState::Invalid);
    };
    match Lang::from_code(&file.language) {
        Some(lang) => (lang, SettingsState::Ok),
        None => (Lang::Az, SettingsState::Invalid),
    }
}

pub fn snapshot(app: &AppHandle) -> SettingsSnapshot {
    let (lang, settings_state) = match settings_path(app) {
        Ok(path) => read_language(&path),
        Err(_) => (Lang::Az, SettingsState::Invalid),
    };
    SettingsSnapshot {
        language: lang.code().to_string(),
        settings_state,
    }
}

/// Атомарная запись: сначала во временный файл рядом, затем переименование.
/// Сообщения об ошибке — на целевом языке, потому что интерфейс уже переключён.
pub fn write_language(app: &AppHandle, lang: Lang) -> Result<(), String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| tr1(lang, Key::DataDirResolve, e))?;
    fs::create_dir_all(&dir).map_err(|e| tr2(lang, Key::DataDirCreate, dir.display(), e))?;

    let payload = serde_json::to_string_pretty(&SettingsFile::new(lang))
        .map_err(|e| tr1(lang, Key::SettingsWriteFailed, e))?;
    let target = dir.join(FILE_NAME);
    let temporary = dir.join("settings.json.tmp");
    fs::write(&temporary, payload).map_err(|e| tr1(lang, Key::SettingsWriteFailed, e))?;
    fs::rename(&temporary, &target).map_err(|e| {
        let _ = fs::remove_file(&temporary);
        tr1(lang, Key::SettingsWriteFailed, e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("medlog-settings-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn missing_file_falls_back_to_azerbaijani() {
        let dir = temp_dir("missing");
        let path = dir.join(FILE_NAME);
        assert_eq!(read_language(&path), (Lang::Az, SettingsState::Missing));
    }

    #[test]
    fn broken_json_is_invalid_and_does_not_panic() {
        let dir = temp_dir("broken");
        let path = dir.join(FILE_NAME);
        fs::write(&path, "{not json").unwrap();
        assert_eq!(read_language(&path), (Lang::Az, SettingsState::Invalid));
    }

    #[test]
    fn unknown_language_code_is_invalid() {
        let dir = temp_dir("unknown");
        let path = dir.join(FILE_NAME);
        fs::write(&path, r#"{"version":1,"language":"de"}"#).unwrap();
        assert_eq!(read_language(&path), (Lang::Az, SettingsState::Invalid));
    }

    #[test]
    fn known_language_is_read_back() {
        let dir = temp_dir("known");
        let path = dir.join(FILE_NAME);
        fs::write(&path, r#"{"version":1,"language":"en"}"#).unwrap();
        assert_eq!(read_language(&path), (Lang::En, SettingsState::Ok));
    }

    #[test]
    fn reading_does_not_touch_the_file() {
        let dir = temp_dir("readonly");
        let path = dir.join(FILE_NAME);
        fs::write(&path, r#"{"version":1,"language":"ru"}"#).unwrap();
        let before = fs::read(&path).unwrap();
        let _ = read_language(&path);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}
