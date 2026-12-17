use chrono::Local;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use tauri::{AppHandle, Manager};

use crate::i18n::{tr, tr1, tr2, Key, Lang};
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

/// Текущая версия схемы. Её повышают вместе с шагом в `MIGRATIONS`: данные
/// старых баз переводятся шагами, а не пересозданием таблиц.
pub const SCHEMA_VERSION: i64 = 6;

/// Имя файла базы. Резервные копии кладутся рядом с ним же.
pub const DB_FILE: &str = "medlog.db";

/// Шаги миграции: `(версия, SQL)`, где версия — та, на которую шаг переводит
/// базу. Шаги применяются подряд и в одной транзакции; каждый новый
/// `SCHEMA_VERSION` обязан получить свой шаг, иначе данные старых баз некуда
/// денуть.
pub const MIGRATIONS: &[(i64, &str)] = &[
    (
        4,
        r#"
ALTER TABLE students ADD COLUMN birth_date TEXT;
ALTER TABLE students ADD COLUMN grade_id INTEGER REFERENCES grades(id) ON DELETE RESTRICT;
ALTER TABLE students ADD COLUMN comment TEXT;

CREATE TABLE IF NOT EXISTS illnesses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS allergies (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS student_illnesses (
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    illness_id INTEGER NOT NULL REFERENCES illnesses(id) ON DELETE RESTRICT,
    PRIMARY KEY (student_id, illness_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS student_allergies (
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    allergy_id INTEGER NOT NULL REFERENCES allergies(id) ON DELETE RESTRICT,
    PRIMARY KEY (student_id, allergy_id)
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS idx_student_illnesses_illness_id ON student_illnesses(illness_id);
CREATE INDEX IF NOT EXISTS idx_student_allergies_allergy_id ON student_allergies(allergy_id);
"#,
    ),
    (
        5,
        r#"
CREATE TABLE IF NOT EXISTS vaccinations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS student_vaccinations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    vaccination_id INTEGER NOT NULL REFERENCES vaccinations(id) ON DELETE RESTRICT,
    performed_on TEXT
);

CREATE INDEX IF NOT EXISTS idx_student_vaccinations_student_id ON student_vaccinations(student_id);
CREATE INDEX IF NOT EXISTS idx_student_vaccinations_vaccination_id ON student_vaccinations(vaccination_id);
"#,
    ),
    (
        6,
        r#"
UPDATE students
SET grade_id = (
    SELECT d.grade_id
    FROM dispensings d
    WHERE d.student_id = students.id
    ORDER BY d.issued_at DESC, d.created_at DESC, d.id DESC
    LIMIT 1
)
WHERE grade_id IS NULL
  AND EXISTS (SELECT 1 FROM dispensings d WHERE d.student_id = students.id);

ALTER TABLE dispensings DROP COLUMN grade_id;
"#,
    ),
];

/// Версии, выпущенные до появления миграций: их шагов не существует, раскладка
/// таблиц другая. Такие базы пересоздаются, но только после копии файла.
const LEGACY_VERSIONS: [i64; 3] = [0, 1, 2];

/// Резервные копии рядом с базой: префикс имени и сколько штук держим.
const BACKUP_PREFIX: &str = "medlog.backup-";
const BACKUP_KEEP: usize = 5;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS students (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    full_name TEXT NOT NULL,
    full_name_norm TEXT NOT NULL UNIQUE,
    birth_date TEXT,
    grade_id INTEGER REFERENCES grades(id) ON DELETE RESTRICT,
    comment TEXT,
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

CREATE TABLE IF NOT EXISTS illnesses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS allergies (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE IF NOT EXISTS vaccinations (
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

CREATE TABLE IF NOT EXISTS student_illnesses (
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    illness_id INTEGER NOT NULL REFERENCES illnesses(id) ON DELETE RESTRICT,
    PRIMARY KEY (student_id, illness_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS student_allergies (
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    allergy_id INTEGER NOT NULL REFERENCES allergies(id) ON DELETE RESTRICT,
    PRIMARY KEY (student_id, allergy_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS student_vaccinations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    vaccination_id INTEGER NOT NULL REFERENCES vaccinations(id) ON DELETE RESTRICT,
    performed_on TEXT
);

CREATE INDEX IF NOT EXISTS idx_dispensings_issued_at ON dispensings(issued_at);
CREATE INDEX IF NOT EXISTS idx_dispensings_student_id ON dispensings(student_id);
CREATE INDEX IF NOT EXISTS idx_dispensing_medications_medication ON dispensing_medications(medication_id);
CREATE INDEX IF NOT EXISTS idx_dfa_first_aid_id ON dispensing_first_aid(first_aid_id);
CREATE INDEX IF NOT EXISTS idx_student_illnesses_illness_id ON student_illnesses(illness_id);
CREATE INDEX IF NOT EXISTS idx_student_allergies_allergy_id ON student_allergies(allergy_id);
CREATE INDEX IF NOT EXISTS idx_student_vaccinations_student_id ON student_vaccinations(student_id);
CREATE INDEX IF NOT EXISTS idx_student_vaccinations_vaccination_id ON student_vaccinations(vaccination_id);
"#;

fn user_tables(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    rows.collect()
}

/// Версия схемы файла. `0` — база, созданная без версионирования.
fn schema_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
}

/// Создаёт схему с нуля и сразу фиксирует текущую версию.
fn create_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(SCHEMA)?;
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    Ok(())
}

/// Сносит все пользовательские таблицы, а не только известные текущей
/// версии: после смены схемы в файле не должно оставаться ничего лишнего,
/// включая таблицы предыдущих версий. Имена берутся из `sqlite_master`, не
/// из пользовательского ввода, и всё равно экранируются.
///
/// Внешние ключи отключает вызывающий до транзакции: внутри неё
/// `PRAGMA foreign_keys` не действует.
fn reset_schema(conn: &Connection) -> rusqlite::Result<()> {
    for table in user_tables(conn)? {
        let quoted = table.replace('"', "\"\"");
        conn.execute_batch(&format!("DROP TABLE IF EXISTS \"{quoted}\";"))?;
    }
    Ok(())
}

/// Таблицы справочников: таблица, колонка текста, колонка ключа.
const NORM_COLUMNS: [(&str, &str, &str); 9] = [
    ("students", "full_name", "full_name_norm"),
    ("medications", "name", "name_norm"),
    ("diagnoses", "name", "name_norm"),
    ("notes", "name", "name_norm"),
    ("grades", "name", "name_norm"),
    ("first_aid_actions", "name", "name_norm"),
    ("illnesses", "name", "name_norm"),
    ("allergies", "name", "name_norm"),
    ("vaccinations", "name", "name_norm"),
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

/// Прагмы и схема для пустой базы. Решение о миграции принимает
/// `open_database`: здесь нет ни пути файла, ни языка сообщений, поэтому
/// непустая база не трогается вообще — ни одна таблица не снесётся.
pub fn prepare_connection(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(PRAGMAS)?;
    if user_tables(conn)?.is_empty() {
        create_schema(conn)?;
    }
    Ok(())
}

pub fn database_path(app: &AppHandle, lang: Lang) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| tr1(lang, Key::DataDirResolve, e))?;
    fs::create_dir_all(&dir).map_err(|e| tr2(lang, Key::DataDirCreate, dir.display(), e))?;
    Ok(dir.join(DB_FILE))
}

/// Открывает базу и доводит её до текущей версии схемы.
///
/// Версия читается до прагм: `PRAGMA journal_mode = WAL` пишет в заголовок
/// файла, а база более новой версии не должна меняться — старая программа
/// всё равно не сможет с ней работать, но файл останется целым для новой.
pub fn open_database(path: &Path, lang: Lang) -> Result<Connection, String> {
    let conn = Connection::open(path).map_err(|e| tr2(lang, Key::DbOpen, path.display(), e))?;

    let version = schema_version(&conn).map_err(|e| tr1(lang, Key::DbPrepare, e))?;
    if version > SCHEMA_VERSION {
        return Err(tr(lang, Key::SchemaFromFuture).to_string());
    }
    let empty = user_tables(&conn)
        .map_err(|e| tr1(lang, Key::DbPrepare, e))?
        .is_empty();

    prepare_connection(&conn).map_err(|e| tr1(lang, Key::DbPrepare, e))?;
    if !empty && version < SCHEMA_VERSION {
        upgrade_schema(&conn, path, lang, version)?;
    }

    recompute_norms(&conn).map_err(|e| tr1(lang, Key::DbPrepare, e))?;
    Ok(conn)
}

/// Поднимает старую базу до текущей версии. Копия файла снимается до любых
/// изменений: если миграция упадёт, единственный источник данных — этот файл.
fn upgrade_schema(conn: &Connection, path: &Path, lang: Lang, from: i64) -> Result<(), String> {
    check_integrity(conn, lang)?;
    backup_database(conn, path, lang)?;

    if LEGACY_VERSIONS.contains(&from) {
        // Снос и создание — одной транзакцией: падение между ними оставило бы
        // файл без таблиц, но с прежней версией, и следующий запуск принял бы
        // его за пустую новую базу без всякой копии.
        return recreate_schema(conn, lang);
    }

    run_migrations(conn, MIGRATIONS, from, SCHEMA_VERSION)
        .map_err(|e| tr1(lang, Key::MigrationFailed, e))
}

/// Пересоздаёт схему атомарно: либо старая база цела, либо уже новая.
fn recreate_schema(conn: &Connection, lang: Lang) -> Result<(), String> {
    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(|e| tr1(lang, Key::MigrationFailed, e))?;

    let result = apply_recreate(conn);
    let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
    result.map_err(|e| tr1(lang, Key::MigrationFailed, e))
}

fn apply_recreate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("BEGIN IMMEDIATE;")?;
    if let Err(error) = reset_schema(conn).and_then(|()| create_schema(conn)) {
        conn.execute_batch("ROLLBACK;").ok();
        return Err(error);
    }
    if let Err(error) = conn.execute_batch("COMMIT;") {
        conn.execute_batch("ROLLBACK;").ok();
        return Err(error);
    }
    Ok(())
}

/// Проверка целостности перед миграцией: битый файл лучше не трогать вообще.
fn check_integrity(conn: &Connection, lang: Lang) -> Result<(), String> {
    let result: String = conn
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|e| tr1(lang, Key::MigrationFailed, e))?;
    if result != "ok" {
        return Err(tr1(lang, Key::MigrationFailed, result));
    }
    Ok(())
}

/// Применяет шаги миграции от `from` до `to` одной транзакцией: ошибка любого
/// шага откатывает всё, база остаётся в исходной версии и рабочем состоянии.
pub fn run_migrations(
    conn: &Connection,
    steps: &[(i64, &str)],
    from: i64,
    to: i64,
) -> Result<(), String> {
    conn.execute_batch("BEGIN IMMEDIATE;")
        .map_err(|e| e.to_string())?;

    let rollback = |message: String| {
        conn.execute_batch("ROLLBACK;").ok();
        message
    };

    let mut current = from;
    for (version, sql) in steps.iter().filter(|(version, _)| *version > from) {
        if *version != current + 1 {
            return Err(rollback(format!(
                "нет шага миграции с версии {current} на {}",
                current + 1
            )));
        }
        if let Err(error) = conn.execute_batch(sql) {
            return Err(rollback(error.to_string()));
        }
        if let Err(error) = conn.pragma_update(None, "user_version", *version) {
            return Err(rollback(error.to_string()));
        }
        current = *version;
    }

    if current != to {
        return Err(rollback(format!(
            "миграция остановилась на версии {current}, ожидалась {to}"
        )));
    }

    conn.execute_batch("COMMIT;").map_err(|e| e.to_string())
}

pub fn init_connection(app: &AppHandle, lang: Lang) -> Result<Connection, String> {
    let path = database_path(app, lang)?;
    open_database(&path, lang)
}

/// Копия базы перед миграцией или обновлением. `VACUUM INTO` делает целостный
/// снимок вместе с содержимым WAL и не мешает открытому соединению; обычное
/// копирование файла без чекпоинта потеряло бы последние записи.
pub fn backup_database(conn: &Connection, db_path: &Path, lang: Lang) -> Result<PathBuf, String> {
    let dir = db_path.parent().unwrap_or_else(|| Path::new("."));
    let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
    let mut target = dir.join(format!("{BACKUP_PREFIX}{stamp}.db"));
    let mut counter = 2;
    while target.exists() {
        target = dir.join(format!("{BACKUP_PREFIX}{stamp}-{counter}.db"));
        counter += 1;
    }

    let target_text = target.to_string_lossy().into_owned();
    conn.execute("VACUUM INTO ?1", [target_text.as_str()])
        .map_err(|e| tr2(lang, Key::BackupCreate, target.display(), e))?;
    prune_backups(dir);

    Ok(target)
}

/// Оставляет последние `BACKUP_KEEP` копий: в имени дата в формате, который
/// сортируется как время, поэтому обычная сортировка даёт порядок создания.
fn prune_backups(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(BACKUP_PREFIX) && name.ends_with(".db"))
        .collect();
    names.sort();

    for stale in names.iter().rev().skip(BACKUP_KEEP) {
        // Неудалённая старая копия не повод падать: она всего лишь занимает место.
        let _ = fs::remove_file(dir.join(stale));
    }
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

    /// Каталог в системном temp с уникальным именем: тесты идут параллельно.
    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("med-db-{tag}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn backup_files(dir: &Path) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(BACKUP_PREFIX))
            })
            .collect();
        files.sort();
        files
    }

    /// Схема версии 3 — снимок до появления медицинской карточки.
    const V3_SCHEMA: &str = r#"
CREATE TABLE students (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    full_name TEXT NOT NULL,
    full_name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE medications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE diagnoses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE notes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE grades (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE first_aid_actions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE dispensings (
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
CREATE TABLE dispensing_first_aid (
    dispensing_id INTEGER NOT NULL REFERENCES dispensings(id) ON DELETE CASCADE,
    first_aid_id INTEGER NOT NULL REFERENCES first_aid_actions(id) ON DELETE RESTRICT,
    PRIMARY KEY (dispensing_id, first_aid_id)
) WITHOUT ROWID;
CREATE TABLE dispensing_medications (
    dispensing_id INTEGER NOT NULL REFERENCES dispensings(id) ON DELETE CASCADE,
    medication_id INTEGER NOT NULL REFERENCES medications(id) ON DELETE RESTRICT,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    PRIMARY KEY (dispensing_id, medication_id)
) WITHOUT ROWID;
CREATE INDEX idx_dispensings_issued_at ON dispensings(issued_at);
CREATE INDEX idx_dispensings_student_id ON dispensings(student_id);
CREATE INDEX idx_dispensing_medications_medication ON dispensing_medications(medication_id);
CREATE INDEX idx_dfa_first_aid_id ON dispensing_first_aid(first_aid_id);
"#;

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
            "illnesses",
            "allergies",
            "student_illnesses",
            "student_allergies",
            "vaccinations",
            "student_vaccinations",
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
        for column in ["birth_date", "grade_id", "comment"] {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM pragma_table_info('students') WHERE name=?1",
                    [column],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "missing column {column}");
        }
        for index in [
            "idx_dispensings_issued_at",
            "idx_dispensings_student_id",
            "idx_dispensing_medications_medication",
            "idx_dfa_first_aid_id",
            "idx_student_illnesses_illness_id",
            "idx_student_allergies_allergy_id",
            "idx_student_vaccinations_student_id",
            "idx_student_vaccinations_vaccination_id",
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
            "INSERT INTO dispensings (student_id, issued_at) VALUES (1,'2026-12-10T09:15:00')",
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
    fn legacy_schema_is_backed_up_before_recreate() {
        let dir = temp_dir("legacy");
        let path = dir.join(DB_FILE);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE persons (id INTEGER PRIMARY KEY, first_name TEXT);
                 INSERT INTO persons (first_name) VALUES ('Иван');
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        }

        let conn = open_database(&path, Lang::Ru).unwrap();

        let persons: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='persons'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(persons, 0, "старая раскладка снесена");
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);

        let backups = backup_files(&dir);
        assert_eq!(backups.len(), 1, "перед пересозданием снята копия");
        let old = Connection::open(&backups[0]).unwrap();
        let name: String = old
            .query_row("SELECT first_name FROM persons", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "Иван", "данные старой базы лежат в копии");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn database_from_newer_version_is_left_untouched() {
        let dir = temp_dir("future");
        let path = dir.join(DB_FILE);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE future_only (id INTEGER PRIMARY KEY);
                 PRAGMA user_version = 99;",
            )
            .unwrap();
        }

        let before = fs::read(&path).unwrap();

        let error = open_database(&path, Lang::Ru).unwrap_err();

        assert!(error.contains("Обновите приложение"), "{error}");
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "файл более новой версии не меняется ни на байт"
        );
        let conn = Connection::open(&path).unwrap();
        assert_eq!(
            schema_version(&conn).unwrap(),
            99,
            "версия файла не изменилась"
        );
        let kept: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='future_only'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kept, 1, "таблица новой версии не снесена");
        assert!(
            backup_files(&dir).is_empty(),
            "файл не менялся — копия не нужна"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reopening_current_database_keeps_rows() {
        let dir = temp_dir("reopen");
        let path = dir.join(DB_FILE);
        {
            let conn = open_database(&path, Lang::Ru).unwrap();
            conn.execute(
                "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван', 'иван')",
                [],
            )
            .unwrap();
        }

        let conn = open_database(&path, Lang::Ru).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1, "штатный запуск не теряет записи");
        assert!(
            backup_files(&dir).is_empty(),
            "без смены версии копия не нужна"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn version_3_database_migrates_to_4_and_keeps_data() {
        let dir = temp_dir("migrate-v3");
        let path = dir.join(DB_FILE);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(V3_SCHEMA).unwrap();
            conn.pragma_update(None, "user_version", 3).unwrap();
            conn.execute_batch(
                "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов', 'иван иванов');
                 INSERT INTO grades (name, name_norm) VALUES ('7А', '7а');
                 INSERT INTO medications (name, name_norm) VALUES ('Анальгин', 'анальгин');
                 INSERT INTO diagnoses (name, name_norm) VALUES ('ОРВИ', 'орви');
                 INSERT INTO dispensings (student_id, grade_id, diagnosis_id, issued_at)
                     VALUES (1, 1, 1, '2026-12-10T09:15:00');
                 INSERT INTO dispensing_medications (dispensing_id, medication_id, quantity) VALUES (1, 1, 2);",
            )
            .unwrap();
        }

        let conn = open_database(&path, Lang::Ru).unwrap();

        assert_eq!(schema_version(&conn).unwrap(), 6);
        let name: String = conn
            .query_row("SELECT full_name FROM students WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(name, "Иван Иванов", "ученик сохраняется");
        let visits: i64 = conn
            .query_row("SELECT COUNT(*) FROM dispensings", [], |row| row.get(0))
            .unwrap();
        assert_eq!(visits, 1, "визит сохраняется");
        let quantity: i64 = conn
            .query_row(
                "SELECT quantity FROM dispensing_medications WHERE dispensing_id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(quantity, 2, "выданные лекарства сохраняются");

        let (birth, grade, comment): (Option<String>, Option<i64>, Option<String>) = conn
            .query_row(
                "SELECT birth_date, grade_id, comment FROM students WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert!(birth.is_none() && grade == Some(1) && comment.is_none());

        for table in [
            "illnesses",
            "allergies",
            "student_illnesses",
            "student_allergies",
            "vaccinations",
            "student_vaccinations",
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

        let backups = backup_files(&dir);
        assert_eq!(backups.len(), 1, "перед миграцией снята копия");
        let old = Connection::open(&backups[0]).unwrap();
        assert_eq!(schema_version(&old).unwrap(), 3, "копия хранит версию 3");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn version_4_database_migrates_to_5_and_keeps_card_data() {
        let dir = temp_dir("migrate-v4");
        let path = dir.join(DB_FILE);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(V3_SCHEMA).unwrap();
            let step4 = MIGRATIONS
                .iter()
                .find(|(version, _)| *version == 4)
                .unwrap()
                .1;
            conn.execute_batch(step4).unwrap();
            conn.pragma_update(None, "user_version", 4).unwrap();
            conn.execute_batch(
                "INSERT INTO grades (name, name_norm) VALUES ('7А', '7а');
                 INSERT INTO students (full_name, full_name_norm, birth_date, grade_id, comment)
                     VALUES ('Иван Иванов', 'иван иванов', '2012-05-10', 1, 'Комментарий');",
            )
            .unwrap();
        }

        let conn = open_database(&path, Lang::Ru).unwrap();

        assert_eq!(schema_version(&conn).unwrap(), 6);
        let (birth, grade, comment): (Option<String>, Option<i64>, Option<String>) = conn
            .query_row(
                "SELECT birth_date, grade_id, comment FROM students WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(birth.as_deref(), Some("2012-05-10"));
        assert_eq!(grade, Some(1));
        assert_eq!(comment.as_deref(), Some("Комментарий"));

        for table in ["vaccinations", "student_vaccinations"] {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "missing table {table}");
        }

        let backups = backup_files(&dir);
        assert_eq!(backups.len(), 1, "перед миграцией снята копия");
        let old = Connection::open(&backups[0]).unwrap();
        assert_eq!(schema_version(&old).unwrap(), 4, "копия хранит версию 4");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn version_5_database_migrates_to_6_and_moves_grade_to_student() {
        let dir = temp_dir("migrate-v5");
        let path = dir.join(DB_FILE);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(V3_SCHEMA).unwrap();
            for target in [4, 5] {
                let step = MIGRATIONS
                    .iter()
                    .find(|(version, _)| *version == target)
                    .unwrap()
                    .1;
                conn.execute_batch(step).unwrap();
            }
            conn.pragma_update(None, "user_version", 5).unwrap();
            conn.execute_batch(
                "INSERT INTO grades (name, name_norm) VALUES ('7А', '7а');
                 INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов', 'иван иванов');
                 INSERT INTO medications (name, name_norm) VALUES ('Анальгин', 'анальгин');
                 INSERT INTO dispensings (student_id, grade_id, issued_at)
                     VALUES (1, 1, '2026-12-10T09:15:00');
                 INSERT INTO dispensing_medications (dispensing_id, medication_id, quantity)
                     VALUES (1, 1, 2);",
            )
            .unwrap();
        }

        let conn = open_database(&path, Lang::Ru).unwrap();

        assert_eq!(schema_version(&conn).unwrap(), 6);
        let grade: Option<i64> = conn
            .query_row("SELECT grade_id FROM students WHERE id = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(grade, Some(1), "класс перенесён в карточку ученика");
        let grade_column: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('dispensings') WHERE name = 'grade_id'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(grade_column, 0, "в визите больше нет отдельного класса");
        let visits: i64 = conn
            .query_row("SELECT COUNT(*) FROM dispensings", [], |row| row.get(0))
            .unwrap();
        assert_eq!(visits, 1);
        let medications: i64 = conn
            .query_row("SELECT COUNT(*) FROM dispensing_medications", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(medications, 1, "связи визита сохраняются");

        let backups = backup_files(&dir);
        assert_eq!(backups.len(), 1, "перед миграцией снята копия");
        let old = Connection::open(&backups[0]).unwrap();
        assert_eq!(schema_version(&old).unwrap(), 5, "копия хранит версию 5");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn migrations_run_in_order_and_keep_rows() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван', 'иван')",
            [],
        )
        .unwrap();

        let steps: &[(i64, &str)] = &[
            (7, "ALTER TABLE students ADD COLUMN nick TEXT;"),
            (8, "UPDATE students SET nick = 'vanya';"),
        ];

        run_migrations(&conn, steps, SCHEMA_VERSION, 8).unwrap();

        let nick: String = conn
            .query_row("SELECT nick FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(nick, "vanya");
        assert_eq!(schema_version(&conn).unwrap(), 8);
    }

    #[test]
    fn failed_migration_rolls_back_everything() {
        let conn = open_memory();
        let steps: &[(i64, &str)] = &[
            (7, "ALTER TABLE students ADD COLUMN nick TEXT;"),
            (8, "ALTER TABLE missing_table ADD COLUMN x TEXT;"),
        ];

        let error = run_migrations(&conn, steps, SCHEMA_VERSION, 8).unwrap_err();

        assert!(error.contains("missing_table"), "{error}");
        assert_eq!(
            schema_version(&conn).unwrap(),
            SCHEMA_VERSION,
            "версия не сдвинулась"
        );
        let nick: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('students') WHERE name='nick'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(nick, 0, "успешный шаг тоже откатился");
    }

    #[test]
    fn missing_migration_step_is_reported() {
        let conn = open_memory();
        let steps: &[(i64, &str)] = &[(8, "SELECT 1;")];

        let error = run_migrations(&conn, steps, SCHEMA_VERSION, 8).unwrap_err();

        assert!(error.contains("нет шага миграции"), "{error}");
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn every_old_version_has_a_migration_or_is_legacy() {
        for version in 1..SCHEMA_VERSION {
            let has_step = MIGRATIONS.iter().any(|(to, _)| *to == version + 1);
            assert!(
                has_step || LEGACY_VERSIONS.contains(&version),
                "нет пути с версии {version}: добавьте шаг миграции"
            );
        }
    }

    #[test]
    fn migration_steps_are_ordered_and_inside_the_range() {
        let first_version = LEGACY_VERSIONS.iter().copied().max().unwrap_or(0) + 1;

        for window in MIGRATIONS.windows(2) {
            assert!(
                window[0].0 < window[1].0,
                "шаги миграции идут строго по возрастанию"
            );
        }
        for (version, _) in MIGRATIONS {
            assert!(
                *version >= first_version && *version <= SCHEMA_VERSION,
                "шаг на версию {version} вне диапазона {first_version}..={SCHEMA_VERSION}"
            );
        }
    }

    #[test]
    fn backups_are_pruned_to_the_newest_five() {
        let dir = temp_dir("prune");
        for day in 1..=7 {
            let name = format!("{BACKUP_PREFIX}2026-12-{day:02}_10-00-00.db");
            fs::write(dir.join(name), b"old").unwrap();
        }
        fs::write(dir.join(DB_FILE), b"live").unwrap();

        prune_backups(&dir);

        let names: Vec<String> = backup_files(&dir)
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), BACKUP_KEEP);
        assert_eq!(names[0], format!("{BACKUP_PREFIX}2026-12-03_10-00-00.db"));
        assert_eq!(
            names[BACKUP_KEEP - 1],
            format!("{BACKUP_PREFIX}2026-12-07_10-00-00.db")
        );

        fs::remove_dir_all(&dir).ok();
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
        conn.execute("INSERT INTO grades (name,name_norm) VALUES ('7А','7а')", [])
            .unwrap();
        conn.execute(
            "INSERT INTO students (full_name,full_name_norm,grade_id) VALUES ('Иван Иванов','иван иванов',1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO medications (name,name_norm) VALUES ('Анальгин','анальгин')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO dispensings (student_id,issued_at) VALUES (1,'2026-12-10T09:15:00')",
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

    #[test]
    fn backup_contains_committed_rows() {
        let dir = std::env::temp_dir().join(format!("med-backup-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(DB_FILE);
        let conn = Connection::open(&path).unwrap();
        prepare_connection(&conn).unwrap();
        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван', 'иван')",
            [],
        )
        .unwrap();

        let backup = backup_database(&conn, &path, Lang::Az).unwrap();

        let copy = Connection::open(&backup).unwrap();
        let count: i64 = copy
            .query_row("SELECT COUNT(*) FROM students", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);

        fs::remove_dir_all(&dir).ok();
    }
}
