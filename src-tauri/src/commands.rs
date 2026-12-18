use crate::db::{self, AppState};
use crate::i18n::{tr, Key, Lang};
use crate::models::*;
use crate::settings::{self, SettingsSnapshot};
use crate::{dictionaries, export, queries, report};
use rusqlite::Connection;
use tauri::{AppHandle, State};

/// Текущий язык интерфейса. Отравленный замок не должен ломать команду:
/// в этом случае берём язык по умолчанию.
fn current_lang(state: &State<'_, AppState>) -> Lang {
    state.lang.read().map(|guard| *guard).unwrap_or_default()
}

fn with_db<T>(
    state: &State<'_, AppState>,
    action: impl FnOnce(&Connection, Lang) -> Result<T, String>,
) -> Result<T, String> {
    let lang = current_lang(state);
    let conn = state
        .db
        .lock()
        .map_err(|_| tr(lang, Key::DbLock).to_string())?;
    action(&conn, lang)
}

fn with_db_mut<T>(
    state: &State<'_, AppState>,
    action: impl FnOnce(&mut Connection, Lang) -> Result<T, String>,
) -> Result<T, String> {
    let lang = current_lang(state);
    let mut conn = state
        .db
        .lock()
        .map_err(|_| tr(lang, Key::DbLock).to_string())?;
    action(&mut conn, lang)
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> SettingsSnapshot {
    settings::snapshot(&app)
}

/// Переключение языка: сначала состояние (чтобы ошибки сразу шли на новом
/// языке), затем файл. Если запись не удалась, интерфейс остаётся на новом
/// языке до конца сессии, а оператор получает сообщение.
#[tauri::command]
pub fn set_language(
    app: AppHandle,
    state: State<'_, AppState>,
    language: String,
) -> Result<SettingsSnapshot, String> {
    let lang = Lang::from_code(&language).unwrap_or_default();
    {
        let mut guard = state
            .lang
            .write()
            .map_err(|_| tr(lang, Key::StateLock).to_string())?;
        *guard = lang;
    }
    settings::write_language(&app, lang)?;
    Ok(settings::snapshot(&app))
}

#[tauri::command]
pub fn search_students(state: State<'_, AppState>, query: String) -> Result<Vec<String>, String> {
    with_db(&state, |conn, lang| {
        queries::search_students_core(lang, conn, &query)
    })
}

#[tauri::command]
pub fn search_medications(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<String>, String> {
    with_db(&state, |conn, lang| {
        queries::search_medications_core(lang, conn, &query)
    })
}

#[tauri::command]
pub fn create_dispensing(
    state: State<'_, AppState>,
    input: CreateDispensingInput,
) -> Result<DispensingRecord, String> {
    with_db_mut(&state, |conn, lang| {
        queries::create_dispensing_core(lang, conn, &input)
    })
}

#[tauri::command]
pub fn update_dispensing(
    state: State<'_, AppState>,
    id: i64,
    input: CreateDispensingInput,
) -> Result<DispensingRecord, String> {
    with_db_mut(&state, |conn, lang| {
        queries::update_dispensing_core(lang, conn, id, &input)
    })
}

#[tauri::command]
pub fn list_dispensings(
    state: State<'_, AppState>,
    filter: DispensingFilter,
) -> Result<DispensingListResponse, String> {
    with_db(&state, |conn, lang| {
        queries::list_dispensings_core(lang, conn, &filter)
    })
}

#[tauri::command]
pub fn delete_dispensing(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with_db(&state, |conn, lang| {
        queries::delete_dispensing_core(lang, conn, id)
    })
}

#[tauri::command]
pub fn list_students(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<StudentSummary>, String> {
    with_db(&state, |conn, lang| {
        queries::list_students_core(lang, conn, search.as_deref())
    })
}

#[tauri::command]
pub fn update_student(
    state: State<'_, AppState>,
    id: i64,
    full_name: String,
) -> Result<StudentSummary, String> {
    with_db(&state, |conn, lang| {
        queries::update_student_core(lang, conn, id, &full_name)
    })
}

#[tauri::command]
pub fn delete_student(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with_db(&state, |conn, lang| {
        queries::delete_student_core(lang, conn, id)
    })
}

#[tauri::command]
pub fn create_student(
    state: State<'_, AppState>,
    input: SaveStudentCardInput,
) -> Result<StudentCard, String> {
    with_db_mut(&state, |conn, lang| {
        queries::create_student_core(lang, conn, &input)
    })
}

#[tauri::command]
pub fn get_student_card(
    state: State<'_, AppState>,
    student_id: i64,
) -> Result<StudentCard, String> {
    with_db(&state, |conn, lang| {
        queries::student_card_core(lang, conn, student_id)
    })
}

#[tauri::command]
pub fn update_student_card(
    state: State<'_, AppState>,
    student_id: i64,
    input: SaveStudentCardInput,
) -> Result<StudentCard, String> {
    with_db_mut(&state, |conn, lang| {
        queries::update_student_card_core(lang, conn, student_id, &input)
    })
}

#[tauri::command]
pub fn list_student_cards(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<StudentCard>, String> {
    with_db(&state, |conn, lang| {
        queries::list_student_cards_core(lang, conn, search.as_deref())
    })
}

#[tauri::command]
pub fn find_student_card(
    state: State<'_, AppState>,
    full_name: String,
) -> Result<Option<StudentCard>, String> {
    with_db(&state, |conn, lang| {
        queries::find_student_card_by_name_core(lang, conn, &full_name)
    })
}

#[tauri::command]
pub fn list_medications(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<MedicationSummary>, String> {
    with_db(&state, |conn, lang| {
        queries::list_medications_core(lang, conn, search.as_deref())
    })
}

#[tauri::command]
pub fn update_medication(
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<MedicationSummary, String> {
    with_db(&state, |conn, lang| {
        queries::update_medication_core(lang, conn, id, &name)
    })
}

#[tauri::command]
pub fn delete_medication(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with_db(&state, |conn, lang| {
        queries::delete_medication_core(lang, conn, id)
    })
}

#[tauri::command]
pub fn search_dictionary(
    state: State<'_, AppState>,
    kind: DictKind,
    query: String,
) -> Result<Vec<String>, String> {
    with_db(&state, |conn, lang| {
        dictionaries::search_dict_core(lang, conn, kind, &query)
    })
}

#[tauri::command]
pub fn list_dictionary(
    state: State<'_, AppState>,
    kind: DictKind,
) -> Result<Vec<DictionaryRow>, String> {
    with_db(&state, |conn, lang| {
        dictionaries::list_dict_rows_core(lang, conn, kind)
    })
}

#[tauri::command]
pub fn rename_dictionary_entry(
    state: State<'_, AppState>,
    kind: DictKind,
    id: i64,
    name: String,
) -> Result<DictionaryRow, String> {
    with_db_mut(&state, |conn, lang| {
        dictionaries::update_dict_core(lang, conn, kind, id, &name)
    })
}

#[tauri::command]
pub fn delete_dictionary_entry(
    state: State<'_, AppState>,
    kind: DictKind,
    id: i64,
) -> Result<(), String> {
    with_db_mut(&state, |conn, lang| {
        dictionaries::delete_dict_core(lang, conn, kind, id)
    })
}

#[tauri::command]
pub fn get_report_data(
    state: State<'_, AppState>,
    range: ReportDateRange,
) -> Result<ReportPayload, String> {
    with_db(&state, |conn, lang| {
        report::get_report_data_core(lang, conn, &range)
    })
}

#[tauri::command]
pub fn export_to_excel(
    state: State<'_, AppState>,
    range: ReportDateRange,
    file_path: String,
) -> Result<ExportResult, String> {
    with_db(&state, |conn, lang| {
        export::export_to_excel_core(conn, lang, &range, &file_path)
    })
}

/// Резервная копия базы перед установкой обновления. Возвращает путь к копии:
/// интерфейс показывает его, чтобы файл можно было найти руками.
#[tauri::command]
pub fn backup_database(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let lang = current_lang(&state);
    let db_path = db::database_path(&app, lang)?;
    let conn = state
        .db
        .lock()
        .map_err(|_| tr(lang, Key::DbLock).to_string())?;
    let path = db::backup_database(&conn, &db_path, lang)?;
    Ok(path.display().to_string())
}
