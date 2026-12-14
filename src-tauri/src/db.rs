use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use tauri::{AppHandle, Manager};

use crate::i18n::{tr1, tr2, Key, Lang};
use crate::text::normalize_key;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub lang: RwLock<Lang>,
}

const PRAGMAS: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
"#;

/// Версия схемы. Любое изменение `SCHEMA` требует инкремента: миграций в
/// приложении нет, поэтому несовпадение версии означает пересоздание базы.
pub const SCHEMA_VERSION: i64 = 3;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS students (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    full_name TEXT NOT NULL,
    full_name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS medications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS diagnoses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS notes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS grades (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS first_aid_actions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS dispensings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE RESTRICT,
    issued_at TEXT NOT NULL,
    diagnosis_id INTEGER REFERENCES diagnoses(id) ON DELETE RESTRICT,
    note_id INTEGER REFERENCES notes(id) ON DELETE RESTRICT,
    grade_id INTEGER NOT NULL REFERENCES grades(id) ON DELETE RESTRICT,
    temperature REAL CHECK (temperature IS NULL OR (temperature >= 30.0 AND temperature <= 45.0)),
    sent_home INTEGER NOT NULL DEFAULT 0 CHECK (sent_home IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS dispensing_first_aid (
    dispensing_id INTEGER NOT NULL REFERENCES dispensings(id) ON DELETE CASCADE,
    first_aid_id INTEGER NOT NULL REFERENCES first_aid_actions(id) ON DELETE RESTRICT,
    PRIMARY KEY (dispensing_id, first_aid_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS dispensing_medications (
    dispensing_id INTEGER NOT NULL REFERENCES dispensings(id) ON DELETE CASCADE,
    medication_id INTEGER NOT NULL REFERENCES medications(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    PRIMARY KEY (dispensing_id, medication_id)
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS idx_dispensings_issued_at ON dispensings(issued_at);
CREATE INDEX IF NOT EXISTS idx_dispensings_student_id ON dispensings(student_id);
CREATE INDEX IF NOT EXISTS idx_dispensing_medications_medication ON dispensing_medications(medication_id);
CREATE INDEX IF NOT EXISTS idx_dfa_first_aid_id ON dispensing_first_aid(first_aid_id);
"#;

/// Сносит все пользовательские таблицы, а не только известные текущей
/// версии: после смены схемы в файле не должно оставаться ничего лишнего,
/// включая таблицы предыдущих версий. Имена берутся из `sqlite_master`, не
/// из пользовательского ввода, и всё равно экранируются.
fn reset_schema(conn: &Connection) -> rusqlite::Result<()> {
    let tables: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };

    // DROP TABLE с включёнными внешними ключами упирается в ссылки между
    // таблицами, поэтому на время сноса их отключаем.
    conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
    for table in &tables {
        let quoted = table.replace('"', "\"\"");
        conn.execute_batch(&format!("DROP TABLE IF EXISTS \"{quoted}\";"))?;
    }
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(())
}

/// Таблицы справочников: таблица, колонка текста, колонка ключа.
const NORM_COLUMNS: [(&str, &str, &str); 6] = [
    ("students", "full_name", "full_name_norm"),
    ("medications", "name", "name_norm"),
    ("diagnoses", "name", "name_norm"),
    ("notes", "name", "name_norm"),
    ("grades", "name", "name_norm"),
    ("first_aid_actions", "name", "name_norm"),
];

/// Приводит сохранённые ключи сравнения к действующим правилам нормализации.
///
/// Это не миграция схемы: `user_version` не меняется, таблицы не трогаются.
/// Обновляются только изменившиеся ключи, а строка, чей ключ после расширения
/// правил совпал с другой, пропускается: данные не удаляются и не объединяются.
/// Проход идемпотентен: на следующем запуске обновлять нечего.
pub fn recompute_norms(conn: &Connection) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    for (table, value_column, key_column) in NORM_COLUMNS {
        let rows: Vec<(i64, String, String)> = {
            let mut stmt = tx.prepare(&format!(
                "SELECT id, {value_column}, {key_column} FROM {table}"
            ))?;
            let mapped = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            mapped.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (id, value, stored) in rows {
            let fresh = normalize_key(&value);
            if fresh == stored {
                continue;
            }
            // Конфликт уникальности не должен ломать запуск.
            let _ = tx.execute(
                &format!("UPDATE {table} SET {key_column} = ?1 WHERE id = ?2"),
                rusqlite::params![fresh, id],
            );
        }
    }
    tx.commit()
}

/// Applies the connection pragmas and creates the schema on a fresh
/// connection. Kept separate from the file plumbing so it can be tested on
/// an in-memory database.
pub fn prepare_connection(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(PRAGMAS)?;
    let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        reset_schema(conn)?;
        conn.execute_batch(SCHEMA)?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    recompute_norms(conn)?;
    Ok(())
}

fn database_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| tr1(Lang::Az, Key::DataDirResolve, e))?;
    fs::create_dir_all(&dir).map_err(|e| tr2(Lang::Az, Key::DataDirCreate, dir.display(), e))?;
    Ok(dir.join("medlog.db"))
}

pub fn open_database(path: &Path) -> Result<Connection, String> {
    let conn = Connection::open(path).map_err(|e| tr2(Lang::Az, Key::DbOpen, path.display(), e))?;
    prepare_connection(&conn).map_err(|e| tr1(Lang::Az, Key::DbPrepare, e))?;
    Ok(conn)
}

pub fn init_connection(app: &AppHandle) -> Result<Connection, String> {
    let path = database_path(app)?;
    open_database(&path)
}

#[cfg(test)]
pub fn open_memory() -> Connection {
    let conn = Connection::open_in_memory().expect("in-memory database");
    prepare_connection(&conn).expect("schema");
    conn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_creates_tables_and_indexes() {
        let conn = open_memory();
        for table in [
            "students",
            "medications",
            "diagnoses",
            "notes",
            "grades",
            "first_aid_actions",
            "dispensings",
            "dispensing_first_aid",
            "dispensing_medications",
        ] {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "missing table {table}");
        }
        for index in [
            "idx_dispensings_issued_at",
            "idx_dispensings_student_id",
            "idx_dispensing_medications_medication",
            "idx_dfa_first_aid_id",
        ] {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name=?1",
                    [index],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "missing index {index}");
        }
    }

    #[test]
    fn delete_cascades_to_medication_lines() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов','иван иванов')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO medications (name, name_norm) VALUES ('Анальгин','анальгин'), ('Аспирин','аспирин')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO grades (name,name_norm) VALUES ('7А','7а')", [])
            .unwrap();
        conn.execute(
            "INSERT INTO dispensings (student_id, grade_id, issued_at) VALUES (1,1,'2026-12-10T09:15:00')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO dispensing_medications (dispensing_id, medication_id, quantity) VALUES (1,1,2), (1,2,1)",
            [],
        )
        .unwrap();

        let inserted: i64 = conn
            .query_row("SELECT COUNT(*) FROM dispensing_medications", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(inserted, 2);

        conn.execute("DELETE FROM dispensings WHERE id = 1", [])
            .unwrap();

        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM dispensing_medications", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(left, 0, "связи лекарств должны уйти вместе с записью");
        let medications: i64 = conn
            .query_row("SELECT COUNT(*) FROM medications", [], |row| row.get(0))
            .unwrap();
        assert_eq!(medications, 2, "справочник лекарств остаётся");
    }

    #[test]
    fn schema_version_wipes_outdated_database() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE persons (id INTEGER PRIMARY KEY, first_name TEXT);\n             INSERT INTO persons (first_name) VALUES ('Иван');\n             PRAGMA user_version = 0;",
        )
        .unwrap();

        prepare_connection(&conn).unwrap();

        let students: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='students'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(students, 1);
        let persons: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='persons'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(persons, 0);
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    #[test]
    fn matching_schema_version_keeps_data() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов', 'иван иванов')",
            [],
        )
        .unwrap();

        prepare_connection(&conn).unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn cyrillic_uniqueness_is_case_insensitive() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO medications (name, name_norm) VALUES ('Анальгин', 'анальгин')",
            [],
        )
        .unwrap();
        let duplicate = conn.execute(
            "INSERT INTO medications (name, name_norm) VALUES ('анальгин', 'анальгин')",
            [],
        );
        assert!(duplicate.is_err());
    }

    #[test]
    fn delete_restrict_blocks_referenced_student() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO students (full_name,full_name_norm) VALUES ('Иван Иванов','иван иванов')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO medications (name,name_norm) VALUES ('Анальгин','анальгин')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO grades (name,name_norm) VALUES ('7А','7а')", [])
            .unwrap();
        conn.execute(
            "INSERT INTO dispensings (student_id,grade_id,issued_at) VALUES (1,1,'2026-12-10T09:15:00')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO dispensing_medications (dispensing_id,medication_id,quantity) VALUES (1,1,2)",
            [],
        )
        .unwrap();
        assert!(conn
            .execute("DELETE FROM students WHERE id = 1", [])
            .is_err());
        assert!(conn
            .execute("DELETE FROM medications WHERE id = 1", [])
            .is_err());
        assert!(conn.execute("DELETE FROM grades WHERE id = 1", []).is_err());
    }

    #[test]
    fn recompute_norms_rewrites_azerbaijani_keys() {
        let conn = open_memory();
        // Ключ по прежним правилам: `İ` опускалась в `i` + точку над буквой.
        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('İnci Quliyeva', 'i\u{307}nci quliyeva')",
            [],
        )
        .unwrap();

        recompute_norms(&conn).unwrap();

        let norm: String = conn
            .query_row("SELECT full_name_norm FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(norm, "inci quliyeva");

        // Повторный проход ничего не меняет: пересчёт идемпотентен.
        recompute_norms(&conn).unwrap();
        let again: String = conn
            .query_row("SELECT full_name_norm FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(again, "inci quliyeva");
    }

    #[test]
    fn recompute_norms_does_not_touch_schema_version() {
        let conn = open_memory();
        let before: i64 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        recompute_norms(&conn).unwrap();
        let after: i64 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(before, after);
        assert_eq!(after, SCHEMA_VERSION);
    }

    #[test]
    fn recompute_norms_skips_conflicts_and_keeps_both_rows() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('İnci', 'i\u{307}nci')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('inci', 'inci')",
            [],
        )
        .unwrap();

        recompute_norms(&conn).unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 2, "конфликт ключей не должен удалять записи");
    }
}
