use crate::dictionaries::find_or_create_dict;
use crate::i18n::{tr, tr1, Key, Lang};
use crate::models::*;
use crate::text::{
    az_compare, normalize_display, normalize_key, parse_issued_at, validate_birth_date,
    validate_medication, validate_quantity, validate_student, validate_temperature,
    validate_vaccination_date,
};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

/// Порядок подсказок: сначала совпадения с начала строки, затем частые,
/// затем по азербайджанскому алфавиту. `LIMIT` из SQL снят, поэтому обрезка
/// до 20 происходит уже после сортировки и не теряет лучшие варианты.
fn sort_suggestions(items: &mut Vec<(String, i64, i64)>) {
    items.sort_by(|a, b| {
        a.2.cmp(&b.2)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| az_compare(&a.0, &b.0))
    });
    items.truncate(20);
}

pub const RECORD_SELECT: &str = r#"
SELECT d.id, d.student_id, s.full_name,
       d.issued_at,
       dg.name AS diagnosis_name, nt.name AS note_name,
       COALESCE(gr.name, '') AS grade_name,
       d.temperature, d.sent_home,
       d.created_at, d.updated_at
FROM dispensings d
JOIN students s ON s.id = d.student_id
LEFT JOIN diagnoses dg ON dg.id = d.diagnosis_id
LEFT JOIN notes nt ON nt.id = d.note_id
LEFT JOIN grades gr ON gr.id = s.grade_id
"#;

/// Читает колонки по именам: при десятке колонок позиционные индексы
/// ломаются от любого изменения `RECORD_SELECT`. Лекарства и их сумма
/// дозаполняются после основной выборки.
pub fn map_record(row: &Row<'_>) -> rusqlite::Result<DispensingRecord> {
    Ok(DispensingRecord {
        id: row.get("id")?,
        student_id: row.get("student_id")?,
        full_name: row.get("full_name")?,
        issued_at: row.get("issued_at")?,
        medications: Vec::new(),
        total_quantity: 0,
        diagnosis_name: row.get("diagnosis_name")?,
        note_name: row.get("note_name")?,
        grade_name: row.get("grade_name")?,
        temperature: row.get("temperature")?,
        sent_home: row.get("sent_home")?,
        first_aid: Vec::new(),
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

/// Набор лекарств визита. Порядок — по `medication_id`, то есть порядку
/// справочника: набор это множество, порядок ввода не сохраняется.
pub fn fetch_medications(
    lang: Lang,
    conn: &Connection,
    dispensing_id: i64,
) -> Result<Vec<MedicationLine>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT dm.medication_id, m.name, dm.quantity
             FROM dispensing_medications dm
             JOIN medications m ON m.id = dm.medication_id
             WHERE dm.dispensing_id = ?1
             ORDER BY dm.medication_id",
        )
        .map_err(|e| tr1(lang, Key::ErrReadMedications, e))?;
    let rows = stmt
        .query_map(params![dispensing_id], |row| {
            Ok(MedicationLine {
                medication_id: row.get(0)?,
                name: row.get(1)?,
                quantity: row.get(2)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrReadMedicationNames, e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadMedicationNames, e))
}

/// Проверяет набор, нормализует названия и убирает повторы по
/// нормализованному ключу, сохраняя первое вхождение.
fn prepare_medication_lines(
    lang: Lang,
    lines: &[CreateMedicationLine],
) -> Result<Vec<CreateMedicationLine>, String> {
    // Визит без лекарств — обычное дело (помощь оказана, препарат не нужен),
    // поэтому пустой список допустим: отчёты считают визиты по `dispensings`.
    let mut result: Vec<CreateMedicationLine> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for line in lines {
        validate_medication(lang, &line.medication_name)?;
        validate_quantity(lang, line.quantity)?;
        let display = normalize_display(&line.medication_name);
        let norm = normalize_key(&display);
        if seen.contains(&norm) {
            continue;
        }
        seen.push(norm);
        result.push(CreateMedicationLine {
            medication_name: display,
            quantity: line.quantity,
        });
    }
    Ok(result)
}

fn replace_medications(
    lang: Lang,
    tx: &Transaction<'_>,
    dispensing_id: i64,
    lines: &[CreateMedicationLine],
) -> Result<(), String> {
    tx.execute(
        "DELETE FROM dispensing_medications WHERE dispensing_id = ?1",
        params![dispensing_id],
    )
    .map_err(|e| tr1(lang, Key::ErrClearMedications, e))?;

    for line in lines {
        let medication_id = find_or_create_medication(lang, tx, &line.medication_name)?;
        tx.execute(
            "INSERT OR IGNORE INTO dispensing_medications
                 (dispensing_id, medication_id, quantity)
             VALUES (?1, ?2, ?3)",
            params![dispensing_id, medication_id, line.quantity],
        )
        .map_err(|e| tr1(lang, Key::ErrSaveMedication, e))?;
    }
    Ok(())
}

/// Набор первой помощи читается отдельным запросом: агрегировать его в
/// основную выборку пришлось бы через `GROUP_CONCAT`, который не гарантирует
/// порядок и ломается на запятых внутри значений.
pub fn fetch_first_aid(
    lang: Lang,
    conn: &Connection,
    dispensing_id: i64,
) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT fa.name
             FROM dispensing_first_aid dfa
             JOIN first_aid_actions fa ON fa.id = dfa.first_aid_id
             WHERE dfa.dispensing_id = ?1
             ORDER BY fa.id",
        )
        .map_err(|e| tr1(lang, Key::ErrReadFirstAid, e))?;
    let rows = stmt
        .query_map(params![dispensing_id], |row| row.get::<_, String>(0))
        .map_err(|e| tr1(lang, Key::ErrReadFirstAidValues, e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadFirstAidValues, e))
}

/// Нормализует и дедуплицирует набор по нормализованному ключу, сохраняя
/// порядок ввода.
fn normalize_values(values: &[String]) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for value in values {
        let display = normalize_display(value);
        if display.is_empty() {
            continue;
        }
        let norm = normalize_key(&display);
        if seen.contains(&norm) {
            continue;
        }
        seen.push(norm);
        result.push(display);
    }
    result
}

fn replace_first_aid(
    lang: Lang,
    tx: &Transaction<'_>,
    dispensing_id: i64,
    values: &[String],
) -> Result<(), String> {
    tx.execute(
        "DELETE FROM dispensing_first_aid WHERE dispensing_id = ?1",
        params![dispensing_id],
    )
    .map_err(|e| tr1(lang, Key::ErrClearFirstAid, e))?;

    for value in values {
        if let Some(first_aid_id) = find_or_create_dict(lang, tx, DictKind::FirstAid, value)? {
            tx.execute(
                "INSERT OR IGNORE INTO dispensing_first_aid (dispensing_id, first_aid_id)
                 VALUES (?1, ?2)",
                params![dispensing_id, first_aid_id],
            )
            .map_err(|e| tr1(lang, Key::ErrSaveFirstAid, e))?;
        }
    }
    Ok(())
}

fn validate_grade(lang: Lang, grade: &str) -> Result<(), String> {
    if normalize_display(grade).is_empty() {
        return Err(tr(lang, Key::GradeRequired).to_string());
    }
    Ok(())
}

pub fn escape_like(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch == '%' || ch == '_' || ch == '\\' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub fn like_contains(value: &str) -> String {
    format!("%{}%", escape_like(value))
}

pub fn like_prefix(value: &str) -> String {
    format!("{}%", escape_like(value))
}

pub fn fetch_dispensing(
    lang: Lang,
    conn: &Connection,
    id: i64,
) -> Result<DispensingRecord, String> {
    let sql = format!("{RECORD_SELECT} WHERE d.id = ?1");
    let mut record = conn
        .query_row(&sql, params![id], map_record)
        .optional()
        .map_err(|e| tr1(lang, Key::ErrReadRecord, e))?
        .ok_or_else(|| tr(lang, Key::RecordNotFound).to_string())?;
    record.first_aid = fetch_first_aid(lang, conn, id)?;
    record.medications = fetch_medications(lang, conn, id)?;
    record.total_quantity = record.medications.iter().map(|line| line.quantity).sum();
    Ok(record)
}

fn find_or_create_student(
    lang: Lang,
    tx: &Transaction<'_>,
    full_name: &str,
) -> Result<i64, String> {
    validate_student(lang, full_name)?;
    let display = normalize_display(full_name);
    let norm = normalize_key(&display);

    tx.execute(
        "INSERT OR IGNORE INTO students (full_name, full_name_norm) VALUES (?1, ?2)",
        params![display, norm],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveStudent, e))?;

    tx.query_row(
        "SELECT id FROM students WHERE full_name_norm = ?1",
        params![norm],
        |row| row.get(0),
    )
    .map_err(|e| tr1(lang, Key::ErrFindStudent, e))
}

fn find_or_create_medication(lang: Lang, tx: &Transaction<'_>, name: &str) -> Result<i64, String> {
    validate_medication(lang, name)?;
    let display = normalize_display(name);
    let norm = normalize_key(&display);

    tx.execute(
        "INSERT OR IGNORE INTO medications (name, name_norm) VALUES (?1, ?2)",
        params![display, norm],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveMedication, e))?;

    tx.query_row(
        "SELECT id FROM medications WHERE name_norm = ?1",
        params![norm],
        |row| row.get(0),
    )
    .map_err(|e| tr1(lang, Key::ErrFindMedication, e))
}

pub fn create_dispensing_core(
    lang: Lang,
    conn: &mut Connection,
    input: &CreateDispensingInput,
) -> Result<DispensingRecord, String> {
    validate_student(lang, &input.full_name)?;
    let lines = prepare_medication_lines(lang, &input.medications)?;
    validate_grade(lang, &input.grade)?;
    let issued_at = parse_issued_at(lang, &input.issued_at)?;
    let temperature = validate_temperature(lang, input.temperature)?;
    let first_aid = normalize_values(&input.first_aid);

    let tx = conn
        .transaction()
        .map_err(|e| tr1(lang, Key::ErrBeginTransaction, e))?;
    let student_id = find_or_create_student(lang, &tx, &input.full_name)?;
    let diagnosis_id = find_or_create_dict(
        lang,
        &tx,
        DictKind::Diagnosis,
        input.diagnosis.as_deref().unwrap_or(""),
    )?;
    let note_id = find_or_create_dict(
        lang,
        &tx,
        DictKind::Note,
        input.note.as_deref().unwrap_or(""),
    )?;
    let grade_id = find_or_create_dict(lang, &tx, DictKind::Grade, &input.grade)?
        .ok_or_else(|| tr(lang, Key::GradeRequired).to_string())?;

    tx.execute(
        "INSERT INTO dispensings
             (student_id, issued_at, diagnosis_id, note_id, temperature, sent_home)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            student_id,
            issued_at,
            diagnosis_id,
            note_id,
            temperature,
            input.sent_home
        ],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveDispensing, e))?;
    let id = tx.last_insert_rowid();
    set_student_grade(lang, &tx, student_id, Some(grade_id))?;
    replace_medications(lang, &tx, id, &lines)?;
    replace_first_aid(lang, &tx, id, &first_aid)?;
    tx.commit()
        .map_err(|e| tr1(lang, Key::ErrCommitTransaction, e))?;

    fetch_dispensing(lang, conn, id)
}

pub fn update_dispensing_core(
    lang: Lang,
    conn: &mut Connection,
    id: i64,
    input: &CreateDispensingInput,
) -> Result<DispensingRecord, String> {
    validate_student(lang, &input.full_name)?;
    let lines = prepare_medication_lines(lang, &input.medications)?;
    validate_grade(lang, &input.grade)?;
    let issued_at = parse_issued_at(lang, &input.issued_at)?;
    let temperature = validate_temperature(lang, input.temperature)?;
    let first_aid = normalize_values(&input.first_aid);

    let tx = conn
        .transaction()
        .map_err(|e| tr1(lang, Key::ErrBeginTransaction, e))?;

    let exists: Option<i64> = tx
        .query_row(
            "SELECT id FROM dispensings WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrReadRecord, e))?;
    if exists.is_none() {
        return Err(tr(lang, Key::RecordNotFound).to_string());
    }

    let student_id = find_or_create_student(lang, &tx, &input.full_name)?;
    let diagnosis_id = find_or_create_dict(
        lang,
        &tx,
        DictKind::Diagnosis,
        input.diagnosis.as_deref().unwrap_or(""),
    )?;
    let note_id = find_or_create_dict(
        lang,
        &tx,
        DictKind::Note,
        input.note.as_deref().unwrap_or(""),
    )?;
    let grade_id = find_or_create_dict(lang, &tx, DictKind::Grade, &input.grade)?
        .ok_or_else(|| tr(lang, Key::GradeRequired).to_string())?;

    tx.execute(
        "UPDATE dispensings
         SET student_id = ?1, issued_at = ?2,
             diagnosis_id = ?3, note_id = ?4,
             temperature = ?5, sent_home = ?6,
             updated_at = strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')
         WHERE id = ?7",
        params![
            student_id,
            issued_at,
            diagnosis_id,
            note_id,
            temperature,
            input.sent_home,
            id
        ],
    )
    .map_err(|e| tr1(lang, Key::ErrUpdateRecord, e))?;
    set_student_grade(lang, &tx, student_id, Some(grade_id))?;
    replace_medications(lang, &tx, id, &lines)?;
    replace_first_aid(lang, &tx, id, &first_aid)?;
    tx.commit()
        .map_err(|e| tr1(lang, Key::ErrCommitTransaction, e))?;

    fetch_dispensing(lang, conn, id)
}

pub fn delete_dispensing_core(lang: Lang, conn: &Connection, id: i64) -> Result<(), String> {
    let affected = conn
        .execute("DELETE FROM dispensings WHERE id = ?1", params![id])
        .map_err(|e| tr1(lang, Key::ErrDeleteRecord, e))?;
    if affected == 0 {
        return Err(tr(lang, Key::RecordNotFound).to_string());
    }
    Ok(())
}

pub fn list_dispensings_core(
    lang: Lang,
    conn: &Connection,
    filter: &DispensingFilter,
) -> Result<DispensingListResponse, String> {
    let search = normalize_key(filter.search.as_deref().unwrap_or(""));
    let pattern = like_contains(&search);
    let limit = filter.limit.unwrap_or(100).clamp(1, 1000);
    let offset = filter.offset.unwrap_or(0).max(0);
    let filter_active = i64::from(filter.sent_home.is_some());
    let filter_value = i64::from(filter.sent_home.unwrap_or(false));
    let student_active = i64::from(filter.student_id.is_some());
    let student_value = filter.student_id.unwrap_or(0);

    // Одно условие на выборку и на счётчик: иначе фильтры разъезжаются.
    // Наборы (лекарства и первая помощь) входят через `EXISTS`, а не через
    // `JOIN`, чтобы запись не дублировалась по числу строк набора.
    let where_sql = r#"
WHERE (?1 = ''
    OR s.full_name_norm LIKE ?2 ESCAPE '\'
    OR dg.name_norm LIKE ?2 ESCAPE '\'
    OR nt.name_norm LIKE ?2 ESCAPE '\'
    OR gr.name_norm LIKE ?2 ESCAPE '\'
    OR EXISTS (SELECT 1 FROM dispensing_medications dmed
               JOIN medications med ON med.id = dmed.medication_id
               WHERE dmed.dispensing_id = d.id
                 AND med.name_norm LIKE ?2 ESCAPE '\')
    OR EXISTS (SELECT 1 FROM dispensing_first_aid dfa
               JOIN first_aid_actions fa ON fa.id = dfa.first_aid_id
               WHERE dfa.dispensing_id = d.id
                 AND fa.name_norm LIKE ?2 ESCAPE '\'))
AND (?3 = 0 OR d.sent_home = ?4)
AND (?5 = 0 OR d.student_id = ?6)
"#;

    let list_sql = format!(
        "{RECORD_SELECT} {where_sql} ORDER BY d.issued_at DESC, d.created_at DESC, d.id DESC LIMIT ?7 OFFSET ?8"
    );
    let count_sql = format!(
        "SELECT COUNT(*) FROM dispensings d
         JOIN students s ON s.id = d.student_id
         LEFT JOIN diagnoses dg ON dg.id = d.diagnosis_id
         LEFT JOIN notes nt ON nt.id = d.note_id
         LEFT JOIN grades gr ON gr.id = s.grade_id
         {where_sql}"
    );

    let mut stmt = conn
        .prepare(&list_sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareJournal, e))?;
    let mut items = stmt
        .query_map(
            params![
                search,
                pattern,
                filter_active,
                filter_value,
                student_active,
                student_value,
                limit,
                offset
            ],
            map_record,
        )
        .map_err(|e| tr1(lang, Key::ErrReadJournal, e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadJournal, e))?;

    for item in &mut items {
        item.first_aid = fetch_first_aid(lang, conn, item.id)?;
        item.medications = fetch_medications(lang, conn, item.id)?;
        item.total_quantity = item.medications.iter().map(|line| line.quantity).sum();
    }

    let total: i64 = conn
        .query_row(
            &count_sql,
            params![
                search,
                pattern,
                filter_active,
                filter_value,
                student_active,
                student_value
            ],
            |row| row.get(0),
        )
        .map_err(|e| tr1(lang, Key::ErrCountRecords, e))?;

    Ok(DispensingListResponse { items, total })
}

pub fn search_students_core(
    lang: Lang,
    conn: &Connection,
    query: &str,
) -> Result<Vec<String>, String> {
    let key = normalize_key(query);
    let contains = like_contains(&key);
    let prefix = like_prefix(&key);

    let mut stmt = conn
        .prepare(
            r#"
            SELECT MIN(s.full_name) AS display_name,
                   COUNT(d.id) AS usage_count,
                   CASE WHEN s.full_name_norm LIKE ?2 ESCAPE '\' THEN 0 ELSE 1 END AS prefix_rank
            FROM students s
            LEFT JOIN dispensings d ON d.student_id = s.id
            WHERE s.full_name_norm LIKE ?1 ESCAPE '\'
            GROUP BY s.full_name_norm
            "#,
        )
        .map_err(|e| tr1(lang, Key::ErrPrepareStudentSearch, e))?;

    let rows = stmt
        .query_map(params![contains, prefix], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| tr1(lang, Key::ErrRunStudentSearch, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrRunStudentSearch, e))?;
    sort_suggestions(&mut items);
    Ok(items.into_iter().map(|(name, _, _)| name).collect())
}

pub fn search_medications_core(
    lang: Lang,
    conn: &Connection,
    query: &str,
) -> Result<Vec<String>, String> {
    let key = normalize_key(query);
    let contains = like_contains(&key);
    let prefix = like_prefix(&key);

    let mut stmt = conn
        .prepare(
            r#"
            SELECT MIN(m.name) AS display_name,
                   COUNT(d.dispensing_id) AS usage_count,
                   CASE WHEN m.name_norm LIKE ?2 ESCAPE '\' THEN 0 ELSE 1 END AS prefix_rank
            FROM medications m
            LEFT JOIN dispensing_medications d ON d.medication_id = m.id
            WHERE m.name_norm LIKE ?1 ESCAPE '\'
            GROUP BY m.name_norm
            "#,
        )
        .map_err(|e| tr1(lang, Key::ErrPrepareMedicationSearch, e))?;

    let rows = stmt
        .query_map(params![contains, prefix], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| tr1(lang, Key::ErrRunMedicationSearch, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrRunMedicationSearch, e))?;
    sort_suggestions(&mut items);
    Ok(items.into_iter().map(|(name, _, _)| name).collect())
}

pub fn list_students_core(
    lang: Lang,
    conn: &Connection,
    search: Option<&str>,
) -> Result<Vec<StudentSummary>, String> {
    let key = normalize_key(search.unwrap_or(""));
    let pattern = like_contains(&key);
    let mut stmt = conn
        .prepare(
            r#"
            SELECT s.id, s.full_name,
                   (SELECT COUNT(*)
                      FROM dispensings d
                     WHERE d.student_id = s.id) AS dispensing_count,
                   (SELECT COALESCE(SUM(dm.quantity), 0)
                      FROM dispensings d2
                      LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d2.id
                     WHERE d2.student_id = s.id) AS total_quantity,
                   s.created_at
            FROM students s
            WHERE (?1 = '' OR s.full_name_norm LIKE ?2 ESCAPE '\')
            ORDER BY s.full_name_norm ASC
            "#,
        )
        .map_err(|e| tr1(lang, Key::ErrPrepareStudentList, e))?;

    let rows = stmt
        .query_map(params![key, pattern], |row| {
            Ok(StudentSummary {
                id: row.get(0)?,
                full_name: row.get(1)?,
                dispensing_count: row.get(2)?,
                total_quantity: row.get(3)?,
                created_at: row.get(4)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrReadStudentDictionary, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadStudentDictionary, e))?;
    items.sort_by(|a, b| az_compare(&a.full_name, &b.full_name));
    Ok(items)
}

pub fn student_summary(lang: Lang, conn: &Connection, id: i64) -> Result<StudentSummary, String> {
    conn.query_row(
        r#"
        SELECT s.id, s.full_name,
               (SELECT COUNT(*)
                  FROM dispensings d
                 WHERE d.student_id = s.id),
               (SELECT COALESCE(SUM(dm.quantity), 0)
                  FROM dispensings d2
                  LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d2.id
                 WHERE d2.student_id = s.id),
               s.created_at
        FROM students s
        WHERE s.id = ?1
        "#,
        params![id],
        |row| {
            Ok(StudentSummary {
                id: row.get(0)?,
                full_name: row.get(1)?,
                dispensing_count: row.get(2)?,
                total_quantity: row.get(3)?,
                created_at: row.get(4)?,
            })
        },
    )
    .optional()
    .map_err(|e| tr1(lang, Key::ErrReadStudent, e))?
    .ok_or_else(|| tr(lang, Key::StudentNotFound).to_string())
}

pub fn update_student_core(
    lang: Lang,
    conn: &Connection,
    id: i64,
    full_name: &str,
) -> Result<StudentSummary, String> {
    validate_student(lang, full_name)?;
    let display = normalize_display(full_name);
    let norm = normalize_key(&display);

    let conflict: Option<i64> = conn
        .query_row(
            "SELECT id FROM students WHERE full_name_norm = ?1 AND id <> ?2",
            params![norm, id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrCheckUnique, e))?;
    if conflict.is_some() {
        return Err(tr(lang, Key::StudentExists).to_string());
    }

    let affected = conn
        .execute(
            "UPDATE students SET full_name = ?1, full_name_norm = ?2 WHERE id = ?3",
            params![display, norm, id],
        )
        .map_err(|e| tr1(lang, Key::ErrRenameStudent, e))?;
    if affected == 0 {
        return Err(tr(lang, Key::StudentNotFound).to_string());
    }

    student_summary(lang, conn, id)
}

pub fn delete_student_core(lang: Lang, conn: &Connection, id: i64) -> Result<(), String> {
    match conn.execute("DELETE FROM students WHERE id = ?1", params![id]) {
        Ok(0) => Err(tr(lang, Key::StudentNotFound).to_string()),
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(code, _))
            if code.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Err(tr(lang, Key::StudentInUse).to_string())
        }
        Err(e) => Err(tr1(lang, Key::ErrDeleteStudent, e)),
    }
}

fn set_student_grade(
    lang: Lang,
    tx: &Transaction<'_>,
    student_id: i64,
    grade_id: Option<i64>,
) -> Result<(), String> {
    tx.execute(
        "UPDATE students SET grade_id = ?1 WHERE id = ?2",
        params![grade_id, student_id],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveStudentCard, e))?;
    Ok(())
}

fn normalize_comment(value: Option<&str>) -> Option<String> {
    let text = value?.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn replace_dict_links(
    lang: Lang,
    tx: &Transaction<'_>,
    link_table: &str,
    link_column: &str,
    kind: DictKind,
    student_id: i64,
    values: &[String],
) -> Result<(), String> {
    tx.execute(
        &format!("DELETE FROM {link_table} WHERE student_id = ?1"),
        params![student_id],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveStudentCard, e))?;

    for value in values {
        if let Some(dict_id) = find_or_create_dict(lang, tx, kind, value)? {
            tx.execute(
                &format!(
                    "INSERT OR IGNORE INTO {link_table} (student_id, {link_column}) VALUES (?1, ?2)"
                ),
                params![student_id, dict_id],
            )
            .map_err(|e| tr1(lang, Key::ErrSaveStudentCard, e))?;
        }
    }
    Ok(())
}

fn fetch_student_dict_values(
    lang: Lang,
    conn: &Connection,
    link_table: &str,
    link_column: &str,
    dict_table: &str,
    student_id: i64,
) -> Result<Vec<String>, String> {
    let sql = format!(
        "SELECT d.name FROM {link_table} l
         JOIN {dict_table} d ON d.id = l.{link_column}
         WHERE l.student_id = ?1"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    let rows = stmt
        .query_map(params![student_id], |row| row.get::<_, String>(0))
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    let mut values = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    values.sort_by(|a, b| az_compare(a, b));
    Ok(values)
}

fn prepare_vaccinations(
    lang: Lang,
    values: &[StudentVaccination],
) -> Result<Vec<StudentVaccination>, String> {
    let mut result: Vec<StudentVaccination> = Vec::new();
    let mut seen: Vec<(String, Option<String>)> = Vec::new();
    for entry in values {
        let name = normalize_display(&entry.name);
        let performed_on = validate_vaccination_date(lang, entry.performed_on.as_deref())?;
        if name.is_empty() {
            if performed_on.is_some() {
                return Err(tr(lang, Key::VaccinationNameRequired).to_string());
            }
            continue;
        }
        let norm = normalize_key(&name);
        if seen
            .iter()
            .any(|(existing, date)| *existing == norm && *date == performed_on)
        {
            continue;
        }
        seen.push((norm, performed_on.clone()));
        result.push(StudentVaccination { name, performed_on });
    }
    Ok(result)
}

fn replace_vaccinations(
    lang: Lang,
    tx: &Transaction<'_>,
    student_id: i64,
    values: &[StudentVaccination],
) -> Result<(), String> {
    tx.execute(
        "DELETE FROM student_vaccinations WHERE student_id = ?1",
        params![student_id],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveStudentCard, e))?;
    for vaccination in values {
        if let Some(vaccination_id) =
            find_or_create_dict(lang, tx, DictKind::Vaccination, &vaccination.name)?
        {
            tx.execute(
                "INSERT INTO student_vaccinations (student_id, vaccination_id, performed_on)
                 VALUES (?1, ?2, ?3)",
                params![student_id, vaccination_id, vaccination.performed_on],
            )
            .map_err(|e| tr1(lang, Key::ErrSaveStudentCard, e))?;
        }
    }
    Ok(())
}

fn fetch_student_vaccinations(
    lang: Lang,
    conn: &Connection,
    student_id: i64,
) -> Result<Vec<StudentVaccination>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT v.name, sv.performed_on
             FROM student_vaccinations sv
             JOIN vaccinations v ON v.id = sv.vaccination_id
             WHERE sv.student_id = ?1",
        )
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    let rows = stmt
        .query_map(params![student_id], |row| {
            Ok(StudentVaccination {
                name: row.get(0)?,
                performed_on: row.get(1)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    let mut values = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    values.sort_by(|a, b| {
        az_compare(&a.name, &b.name).then_with(|| match (&a.performed_on, &b.performed_on) {
            (Some(left), Some(right)) => left.cmp(right),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
    });
    Ok(values)
}

pub fn student_card_core(lang: Lang, conn: &Connection, id: i64) -> Result<StudentCard, String> {
    let mut card = conn
        .query_row(
            r#"
            SELECT s.id, s.full_name, s.birth_date, gr.name, s.comment
            FROM students s
            LEFT JOIN grades gr ON gr.id = s.grade_id
            WHERE s.id = ?1
            "#,
            params![id],
            |row| {
                Ok(StudentCard {
                    student_id: row.get(0)?,
                    full_name: row.get(1)?,
                    birth_date: row.get(2)?,
                    grade_name: row.get(3)?,
                    comment: row.get(4)?,
                    illnesses: Vec::new(),
                    allergies: Vec::new(),
                    vaccinations: Vec::new(),
                })
            },
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?
        .ok_or_else(|| tr(lang, Key::StudentNotFound).to_string())?;
    card.illnesses = fetch_student_dict_values(
        lang,
        conn,
        "student_illnesses",
        "illness_id",
        "illnesses",
        id,
    )?;
    card.allergies = fetch_student_dict_values(
        lang,
        conn,
        "student_allergies",
        "allergy_id",
        "allergies",
        id,
    )?;
    card.vaccinations = fetch_student_vaccinations(lang, conn, id)?;
    Ok(card)
}

pub fn create_student_core(
    lang: Lang,
    conn: &mut Connection,
    input: &SaveStudentCardInput,
) -> Result<StudentCard, String> {
    validate_student(lang, &input.full_name)?;
    let display = normalize_display(&input.full_name);
    let norm = normalize_key(&display);
    let birth_date = validate_birth_date(lang, input.birth_date.as_deref())?;
    let comment = normalize_comment(input.comment.as_deref());
    let illnesses = normalize_values(&input.illnesses);
    let allergies = normalize_values(&input.allergies);
    let vaccinations = prepare_vaccinations(lang, &input.vaccinations)?;

    let tx = conn
        .transaction()
        .map_err(|e| tr1(lang, Key::ErrBeginTransaction, e))?;
    let conflict: Option<i64> = tx
        .query_row(
            "SELECT id FROM students WHERE full_name_norm = ?1",
            params![norm],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrCheckUnique, e))?;
    if conflict.is_some() {
        return Err(tr(lang, Key::StudentExists).to_string());
    }

    let grade_id = find_or_create_dict(lang, &tx, DictKind::Grade, &input.grade)?;
    tx.execute(
        "INSERT INTO students (full_name, full_name_norm, birth_date, grade_id, comment)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![display, norm, birth_date, grade_id, comment],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveStudentCard, e))?;
    let id = tx.last_insert_rowid();
    replace_dict_links(
        lang,
        &tx,
        "student_illnesses",
        "illness_id",
        DictKind::Illness,
        id,
        &illnesses,
    )?;
    replace_dict_links(
        lang,
        &tx,
        "student_allergies",
        "allergy_id",
        DictKind::Allergy,
        id,
        &allergies,
    )?;
    replace_vaccinations(lang, &tx, id, &vaccinations)?;
    tx.commit()
        .map_err(|e| tr1(lang, Key::ErrCommitTransaction, e))?;

    student_card_core(lang, conn, id)
}

pub fn update_student_card_core(
    lang: Lang,
    conn: &mut Connection,
    id: i64,
    input: &SaveStudentCardInput,
) -> Result<StudentCard, String> {
    validate_student(lang, &input.full_name)?;
    let display = normalize_display(&input.full_name);
    let norm = normalize_key(&display);
    let birth_date = validate_birth_date(lang, input.birth_date.as_deref())?;
    let comment = normalize_comment(input.comment.as_deref());
    let illnesses = normalize_values(&input.illnesses);
    let allergies = normalize_values(&input.allergies);
    let vaccinations = prepare_vaccinations(lang, &input.vaccinations)?;

    let tx = conn
        .transaction()
        .map_err(|e| tr1(lang, Key::ErrBeginTransaction, e))?;
    let exists: Option<i64> = tx
        .query_row(
            "SELECT id FROM students WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    if exists.is_none() {
        return Err(tr(lang, Key::StudentNotFound).to_string());
    }
    let conflict: Option<i64> = tx
        .query_row(
            "SELECT id FROM students WHERE full_name_norm = ?1 AND id <> ?2",
            params![norm, id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrCheckUnique, e))?;
    if conflict.is_some() {
        return Err(tr(lang, Key::StudentExists).to_string());
    }

    let grade_id = find_or_create_dict(lang, &tx, DictKind::Grade, &input.grade)?;
    tx.execute(
        "UPDATE students
         SET full_name = ?1, full_name_norm = ?2, birth_date = ?3, grade_id = ?4, comment = ?5
         WHERE id = ?6",
        params![display, norm, birth_date, grade_id, comment, id],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveStudentCard, e))?;
    replace_dict_links(
        lang,
        &tx,
        "student_illnesses",
        "illness_id",
        DictKind::Illness,
        id,
        &illnesses,
    )?;
    replace_dict_links(
        lang,
        &tx,
        "student_allergies",
        "allergy_id",
        DictKind::Allergy,
        id,
        &allergies,
    )?;
    replace_vaccinations(lang, &tx, id, &vaccinations)?;
    tx.commit()
        .map_err(|e| tr1(lang, Key::ErrCommitTransaction, e))?;

    student_card_core(lang, conn, id)
}

pub fn list_student_cards_core(
    lang: Lang,
    conn: &Connection,
    search: Option<&str>,
) -> Result<Vec<StudentCard>, String> {
    let key = normalize_key(search.unwrap_or(""));
    let pattern = like_contains(&key);
    let mut stmt = conn
        .prepare(
            r#"
            SELECT s.id, s.full_name, s.birth_date, gr.name, s.comment
            FROM students s
            LEFT JOIN grades gr ON gr.id = s.grade_id
            WHERE (?1 = '' OR s.full_name_norm LIKE ?2 ESCAPE '\')
            ORDER BY s.full_name_norm ASC
            "#,
        )
        .map_err(|e| tr1(lang, Key::ErrPrepareStudentList, e))?;
    let rows = stmt
        .query_map(params![key, pattern], |row| {
            Ok(StudentCard {
                student_id: row.get(0)?,
                full_name: row.get(1)?,
                birth_date: row.get(2)?,
                grade_name: row.get(3)?,
                comment: row.get(4)?,
                illnesses: Vec::new(),
                allergies: Vec::new(),
                vaccinations: Vec::new(),
            })
        })
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    let mut cards = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    cards.sort_by(|a, b| az_compare(&a.full_name, &b.full_name));
    for card in &mut cards {
        card.illnesses = fetch_student_dict_values(
            lang,
            conn,
            "student_illnesses",
            "illness_id",
            "illnesses",
            card.student_id,
        )?;
        card.allergies = fetch_student_dict_values(
            lang,
            conn,
            "student_allergies",
            "allergy_id",
            "allergies",
            card.student_id,
        )?;
        card.vaccinations = fetch_student_vaccinations(lang, conn, card.student_id)?;
    }
    Ok(cards)
}

pub fn find_student_card_by_name_core(
    lang: Lang,
    conn: &Connection,
    full_name: &str,
) -> Result<Option<StudentCard>, String> {
    let display = normalize_display(full_name);
    if display.is_empty() {
        return Ok(None);
    }
    let key = normalize_key(&display);
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM students WHERE full_name_norm = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrReadStudentCard, e))?;
    match id {
        Some(id) => Ok(Some(student_card_core(lang, conn, id)?)),
        None => Ok(None),
    }
}

pub fn list_medications_core(
    lang: Lang,
    conn: &Connection,
    search: Option<&str>,
) -> Result<Vec<MedicationSummary>, String> {
    let key = normalize_key(search.unwrap_or(""));
    let pattern = like_contains(&key);
    let mut stmt = conn
        .prepare(
            r#"
            SELECT m.id, m.name,
                   (SELECT COUNT(*) FROM dispensing_medications dm
                     WHERE dm.medication_id = m.id) AS dispensing_count,
                   (SELECT COALESCE(SUM(dm.quantity), 0) FROM dispensing_medications dm
                     WHERE dm.medication_id = m.id) AS total_quantity,
                   m.created_at
            FROM medications m
            WHERE (?1 = '' OR m.name_norm LIKE ?2 ESCAPE '\')
            ORDER BY m.name_norm ASC
            "#,
        )
        .map_err(|e| tr1(lang, Key::ErrPrepareMedicationList, e))?;

    let rows = stmt
        .query_map(params![key, pattern], |row| {
            Ok(MedicationSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                dispensing_count: row.get(2)?,
                total_quantity: row.get(3)?,
                created_at: row.get(4)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrReadMedicationDictionary, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadMedicationDictionary, e))?;
    items.sort_by(|a, b| az_compare(&a.name, &b.name));
    Ok(items)
}

pub fn medication_summary(
    lang: Lang,
    conn: &Connection,
    id: i64,
) -> Result<MedicationSummary, String> {
    conn.query_row(
        r#"
        SELECT m.id, m.name,
               (SELECT COUNT(*) FROM dispensing_medications dm WHERE dm.medication_id = m.id),
               (SELECT COALESCE(SUM(dm.quantity), 0) FROM dispensing_medications dm
                 WHERE dm.medication_id = m.id),
               m.created_at
        FROM medications m
        WHERE m.id = ?1
        "#,
        params![id],
        |row| {
            Ok(MedicationSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                dispensing_count: row.get(2)?,
                total_quantity: row.get(3)?,
                created_at: row.get(4)?,
            })
        },
    )
    .optional()
    .map_err(|e| tr1(lang, Key::ErrReadMedication, e))?
    .ok_or_else(|| tr(lang, Key::MedicationNotFound).to_string())
}

pub fn update_medication_core(
    lang: Lang,
    conn: &Connection,
    id: i64,
    name: &str,
) -> Result<MedicationSummary, String> {
    validate_medication(lang, name)?;
    let display = normalize_display(name);
    let norm = normalize_key(&display);

    let conflict: Option<i64> = conn
        .query_row(
            "SELECT id FROM medications WHERE name_norm = ?1 AND id <> ?2",
            params![norm, id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrCheckUnique, e))?;
    if conflict.is_some() {
        return Err(tr(lang, Key::MedicationExists).to_string());
    }

    let affected = conn
        .execute(
            "UPDATE medications SET name = ?1, name_norm = ?2 WHERE id = ?3",
            params![display, norm, id],
        )
        .map_err(|e| tr1(lang, Key::ErrRenameMedication, e))?;
    if affected == 0 {
        return Err(tr(lang, Key::MedicationNotFound).to_string());
    }

    medication_summary(lang, conn, id)
}

pub fn delete_medication_core(lang: Lang, conn: &Connection, id: i64) -> Result<(), String> {
    match conn.execute("DELETE FROM medications WHERE id = ?1", params![id]) {
        Ok(0) => Err(tr(lang, Key::MedicationNotFound).to_string()),
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(code, _))
            if code.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Err(tr(lang, Key::MedicationInUse).to_string())
        }
        Err(e) => Err(tr1(lang, Key::ErrDeleteMedication, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;
    use crate::dictionaries::{find_or_create_dict, list_dict_rows_core, update_dict_core};

    fn input(
        full_name: &str,
        medication: &str,
        quantity: i64,
        issued: &str,
    ) -> CreateDispensingInput {
        CreateDispensingInput {
            full_name: full_name.to_string(),
            medications: vec![CreateMedicationLine {
                medication_name: medication.to_string(),
                quantity,
            }],
            issued_at: issued.to_string(),
            grade: "7А".to_string(),
            ..Default::default()
        }
    }

    fn card_input(full_name: &str) -> SaveStudentCardInput {
        SaveStudentCardInput {
            full_name: full_name.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn create_student_without_visits_and_read_card() {
        let mut conn = open_memory();
        let created = create_student_core(
            Lang::Ru,
            &mut conn,
            &SaveStudentCardInput {
                full_name: "  Иван   Иванов ".to_string(),
                birth_date: Some("2012-05-10".to_string()),
                grade: "7A".to_string(),
                comment: Some("  Аллергия на пыль\nнаблюдение  ".to_string()),
                illnesses: vec![
                    "Zökəm".to_string(),
                    "Əzələ".to_string(),
                    "Ağrı".to_string(),
                    " ağrı ".to_string(),
                ],
                allergies: vec!["Toz".to_string()],
                vaccinations: Vec::new(),
            },
        )
        .unwrap();

        assert_eq!(created.full_name, "Иван Иванов");
        assert_eq!(created.birth_date.as_deref(), Some("2012-05-10"));
        assert_eq!(created.grade_name.as_deref(), Some("7A"));
        assert_eq!(
            created.comment.as_deref(),
            Some("Аллергия на пыль\nнаблюдение")
        );
        assert_eq!(created.illnesses, vec!["Ağrı", "Əzələ", "Zökəm"]);
        assert_eq!(created.allergies, vec!["Toz"]);

        let read = student_card_core(Lang::Ru, &conn, created.student_id).unwrap();
        assert_eq!(read, created);
        assert_eq!(
            list_dict_rows_core(Lang::Ru, &conn, DictKind::Illness)
                .unwrap()
                .len(),
            3
        );
    }

    #[test]
    fn create_student_rejects_blank_and_duplicate_name() {
        let mut conn = open_memory();

        let error = create_student_core(Lang::Ru, &mut conn, &card_input("   ")).unwrap_err();
        assert!(error.contains("Укажите ФИО"), "{error}");

        create_student_core(Lang::Ru, &mut conn, &card_input("İnci Quliyeva")).unwrap();
        let error =
            create_student_core(Lang::Ru, &mut conn, &card_input("inci  quliyeva")).unwrap_err();
        assert!(error.contains("уже существует"), "{error}");
        assert_eq!(list_students_core(Lang::Ru, &conn, None).unwrap().len(), 1);
    }

    #[test]
    fn create_student_allows_empty_optional_fields() {
        let mut conn = open_memory();
        let card = create_student_core(
            Lang::En,
            &mut conn,
            &SaveStudentCardInput {
                full_name: "John Smith".to_string(),
                birth_date: Some("   ".to_string()),
                grade: "   ".to_string(),
                comment: Some("   ".to_string()),
                illnesses: vec!["  ".to_string()],
                allergies: Vec::new(),
                vaccinations: Vec::new(),
            },
        )
        .unwrap();

        assert!(card.birth_date.is_none());
        assert!(card.grade_name.is_none());
        assert!(card.comment.is_none());
        assert!(card.illnesses.is_empty());
        assert!(card.allergies.is_empty());
        assert!(list_dict_rows_core(Lang::En, &conn, DictKind::Grade)
            .unwrap()
            .is_empty());
        assert!(list_dict_rows_core(Lang::En, &conn, DictKind::Illness)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn update_student_card_replaces_fields_and_links() {
        let mut conn = open_memory();
        let created = create_student_core(
            Lang::Ru,
            &mut conn,
            &SaveStudentCardInput {
                full_name: "Иван Иванов".to_string(),
                birth_date: Some("2012-05-10".to_string()),
                grade: "7A".to_string(),
                comment: Some("Старый комментарий".to_string()),
                illnesses: vec!["Qrip".to_string()],
                allergies: vec!["Toz".to_string()],
                vaccinations: Vec::new(),
            },
        )
        .unwrap();

        let updated = update_student_card_core(
            Lang::Ru,
            &mut conn,
            created.student_id,
            &SaveStudentCardInput {
                full_name: "Пётр Петров".to_string(),
                birth_date: Some("2013-01-02".to_string()),
                grade: "8A".to_string(),
                comment: Some("  Новый комментарий  ".to_string()),
                illnesses: vec!["Angina".to_string(), " angina ".to_string()],
                allergies: Vec::new(),
                vaccinations: Vec::new(),
            },
        )
        .unwrap();

        assert_eq!(updated.student_id, created.student_id);
        assert_eq!(updated.full_name, "Пётр Петров");
        assert_eq!(updated.birth_date.as_deref(), Some("2013-01-02"));
        assert_eq!(updated.grade_name.as_deref(), Some("8A"));
        assert_eq!(updated.comment.as_deref(), Some("Новый комментарий"));
        assert_eq!(updated.illnesses, vec!["Angina"]);
        assert!(updated.allergies.is_empty());
        assert_eq!(
            student_card_core(Lang::Ru, &conn, created.student_id).unwrap(),
            updated
        );

        let illness_names: Vec<String> = list_dict_rows_core(Lang::Ru, &conn, DictKind::Illness)
            .unwrap()
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert!(illness_names.contains(&"Qrip".to_string()));
        assert!(illness_names.contains(&"Angina".to_string()));
        let allergy_names: Vec<String> = list_dict_rows_core(Lang::Ru, &conn, DictKind::Allergy)
            .unwrap()
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(allergy_names, vec!["Toz"]);
    }

    #[test]
    fn update_student_card_clears_optional_fields() {
        let mut conn = open_memory();
        let created = create_student_core(
            Lang::Ru,
            &mut conn,
            &SaveStudentCardInput {
                full_name: "Иван Иванов".to_string(),
                birth_date: Some("2012-05-10".to_string()),
                grade: "7A".to_string(),
                comment: Some("Комментарий".to_string()),
                illnesses: vec!["Qrip".to_string()],
                allergies: vec!["Toz".to_string()],
                vaccinations: Vec::new(),
            },
        )
        .unwrap();

        let cleared = update_student_card_core(
            Lang::Ru,
            &mut conn,
            created.student_id,
            &SaveStudentCardInput {
                full_name: "Иван Иванов".to_string(),
                birth_date: Some("  ".to_string()),
                grade: "  ".to_string(),
                comment: Some("  ".to_string()),
                illnesses: Vec::new(),
                allergies: Vec::new(),
                vaccinations: Vec::new(),
            },
        )
        .unwrap();

        assert!(cleared.birth_date.is_none());
        assert!(cleared.grade_name.is_none());
        assert!(cleared.comment.is_none());
        assert!(cleared.illnesses.is_empty());
        assert!(cleared.allergies.is_empty());
        assert_eq!(
            student_card_core(Lang::Ru, &conn, created.student_id).unwrap(),
            cleared
        );
        assert_eq!(
            list_dict_rows_core(Lang::Ru, &conn, DictKind::Illness)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn update_student_card_rejects_conflict_and_invalid_date() {
        let mut conn = open_memory();
        let first = create_student_core(Lang::Ru, &mut conn, &card_input("Иван Иванов")).unwrap();
        create_student_core(Lang::Ru, &mut conn, &card_input("Мария Петрова")).unwrap();

        let error = update_student_card_core(
            Lang::Ru,
            &mut conn,
            first.student_id,
            &card_input("мария  петрова"),
        )
        .unwrap_err();
        assert!(error.contains("уже существует"), "{error}");
        assert_eq!(
            student_card_core(Lang::Ru, &conn, first.student_id).unwrap(),
            first
        );

        let mut invalid = card_input("Иван Иванов");
        invalid.birth_date = Some("2999-01-01".to_string());
        let error =
            update_student_card_core(Lang::Ru, &mut conn, first.student_id, &invalid).unwrap_err();
        assert!(error.contains("будущем"), "{error}");
        assert_eq!(
            student_card_core(Lang::Ru, &conn, first.student_id).unwrap(),
            first
        );
    }

    #[test]
    fn visit_grade_syncs_card_and_all_visits() {
        let mut conn = open_memory();
        let visit_input = |grade: &str| CreateDispensingInput {
            full_name: "Иван Иванов".to_string(),
            medications: Vec::new(),
            issued_at: "2026-12-10T09:15:00".to_string(),
            grade: grade.to_string(),
            ..Default::default()
        };

        let first = create_dispensing_core(Lang::Ru, &mut conn, &visit_input("7A")).unwrap();
        assert_eq!(
            student_card_core(Lang::Ru, &conn, first.student_id)
                .unwrap()
                .grade_name
                .as_deref(),
            Some("7A")
        );

        let second = create_dispensing_core(Lang::Ru, &mut conn, &visit_input("8A")).unwrap();
        assert_eq!(
            student_card_core(Lang::Ru, &conn, first.student_id)
                .unwrap()
                .grade_name
                .as_deref(),
            Some("8A")
        );
        assert_eq!(
            fetch_dispensing(Lang::Ru, &conn, first.id)
                .unwrap()
                .grade_name,
            "8A"
        );
        assert_eq!(
            fetch_dispensing(Lang::Ru, &conn, second.id)
                .unwrap()
                .grade_name,
            "8A"
        );

        let mut card_update = card_input("Иван Иванов");
        card_update.grade = "10A".to_string();
        update_student_card_core(Lang::Ru, &mut conn, first.student_id, &card_update).unwrap();
        assert_eq!(
            fetch_dispensing(Lang::Ru, &conn, first.id)
                .unwrap()
                .grade_name,
            "10A"
        );
        assert_eq!(
            fetch_dispensing(Lang::Ru, &conn, second.id)
                .unwrap()
                .grade_name,
            "10A"
        );
        assert_eq!(
            student_card_core(Lang::Ru, &conn, first.student_id)
                .unwrap()
                .grade_name
                .as_deref(),
            Some("10A")
        );

        update_dispensing_core(Lang::Ru, &mut conn, first.id, &visit_input("11A")).unwrap();
        assert_eq!(
            student_card_core(Lang::Ru, &conn, first.student_id)
                .unwrap()
                .grade_name
                .as_deref(),
            Some("11A")
        );
        assert_eq!(
            fetch_dispensing(Lang::Ru, &conn, second.id)
                .unwrap()
                .grade_name,
            "11A"
        );

        let mut clear = card_input("Иван Иванов");
        clear.grade = "   ".to_string();
        update_student_card_core(Lang::Ru, &mut conn, first.student_id, &clear).unwrap();
        assert!(student_card_core(Lang::Ru, &conn, first.student_id)
            .unwrap()
            .grade_name
            .is_none());
        assert_eq!(
            fetch_dispensing(Lang::Ru, &conn, first.id)
                .unwrap()
                .grade_name,
            "",
            "класс один для карточки и визитов, очистка видна везде"
        );
    }

    #[test]
    fn card_rename_reflects_in_visits() {
        let mut conn = open_memory();
        let visit = create_dispensing_core(
            Lang::Ru,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();

        update_student_card_core(
            Lang::Ru,
            &mut conn,
            visit.student_id,
            &card_input("Пётр Петров"),
        )
        .unwrap();

        assert_eq!(
            fetch_dispensing(Lang::Ru, &conn, visit.id)
                .unwrap()
                .full_name,
            "Пётр Петров"
        );
    }

    #[test]
    fn list_student_cards_returns_cards_sorted_and_filtered() {
        let mut conn = open_memory();
        create_student_core(
            Lang::Ru,
            &mut conn,
            &SaveStudentCardInput {
                full_name: "Борис Петров".to_string(),
                birth_date: Some("2011-03-04".to_string()),
                grade: "8A".to_string(),
                comment: Some("Комментарий".to_string()),
                illnesses: vec!["Qrip".to_string()],
                allergies: vec!["Toz".to_string()],
                vaccinations: vec![StudentVaccination {
                    name: "BCG".to_string(),
                    performed_on: Some("2012-05-10".to_string()),
                }],
            },
        )
        .unwrap();
        let anna = create_student_core(
            Lang::Ru,
            &mut conn,
            &SaveStudentCardInput {
                full_name: "Анна Иванова".to_string(),
                birth_date: None,
                grade: String::new(),
                comment: None,
                illnesses: Vec::new(),
                allergies: Vec::new(),
                vaccinations: Vec::new(),
            },
        )
        .unwrap();

        let all = list_student_cards_core(Lang::Ru, &conn, None).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].full_name, "Анна Иванова");
        assert_eq!(all[0].student_id, anna.student_id);
        assert!(all[0].birth_date.is_none());
        assert_eq!(all[1].full_name, "Борис Петров");
        assert_eq!(all[1].illnesses, vec!["Qrip"]);
        assert_eq!(all[1].allergies, vec!["Toz"]);
        assert_eq!(
            all[1].vaccinations,
            vec![StudentVaccination {
                name: "BCG".to_string(),
                performed_on: Some("2012-05-10".to_string()),
            }]
        );

        let found = list_student_cards_core(Lang::Ru, &conn, Some("борис")).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].full_name, "Борис Петров");
        assert!(list_student_cards_core(Lang::Ru, &conn, Some("нет такого"))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn find_student_card_by_name_folds_case_and_spaces() {
        let mut conn = open_memory();
        let created = create_student_core(
            Lang::Ru,
            &mut conn,
            &SaveStudentCardInput {
                full_name: "İnci Quliyeva".to_string(),
                birth_date: Some("2012-05-10".to_string()),
                grade: "7A".to_string(),
                comment: None,
                illnesses: Vec::new(),
                allergies: Vec::new(),
                vaccinations: Vec::new(),
            },
        )
        .unwrap();

        let found = find_student_card_by_name_core(Lang::Ru, &conn, "inci  quliyeva")
            .unwrap()
            .unwrap();
        assert_eq!(found, created);
        assert_eq!(found.grade_name.as_deref(), Some("7A"));
        assert!(
            find_student_card_by_name_core(Lang::Ru, &conn, "Другой Ученик")
                .unwrap()
                .is_none()
        );
        assert!(find_student_card_by_name_core(Lang::Ru, &conn, "   ")
            .unwrap()
            .is_none());
    }

    #[test]
    fn student_card_vaccinations_store_multiple_entries_and_optional_dates() {
        let mut conn = open_memory();
        let created = create_student_core(
            Lang::Ru,
            &mut conn,
            &SaveStudentCardInput {
                full_name: "Иван Иванов".to_string(),
                vaccinations: vec![
                    StudentVaccination {
                        name: "BCG".to_string(),
                        performed_on: Some("2012-05-10".to_string()),
                    },
                    StudentVaccination {
                        name: "Qrip".to_string(),
                        performed_on: None,
                    },
                    StudentVaccination {
                        name: "Qrip".to_string(),
                        performed_on: Some("2020-12-01".to_string()),
                    },
                    StudentVaccination {
                        name: " BCG ".to_string(),
                        performed_on: Some("2012-05-10".to_string()),
                    },
                    StudentVaccination {
                        name: "   ".to_string(),
                        performed_on: None,
                    },
                ],
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(
            created.vaccinations,
            vec![
                StudentVaccination {
                    name: "BCG".to_string(),
                    performed_on: Some("2012-05-10".to_string()),
                },
                StudentVaccination {
                    name: "Qrip".to_string(),
                    performed_on: Some("2020-12-01".to_string()),
                },
                StudentVaccination {
                    name: "Qrip".to_string(),
                    performed_on: None,
                },
            ]
        );
        assert_eq!(
            list_dict_rows_core(Lang::Ru, &conn, DictKind::Vaccination)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            student_card_core(Lang::Ru, &conn, created.student_id).unwrap(),
            created
        );

        let updated = update_student_card_core(
            Lang::Ru,
            &mut conn,
            created.student_id,
            &SaveStudentCardInput {
                full_name: "Иван Иванов".to_string(),
                vaccinations: vec![StudentVaccination {
                    name: "АКДС".to_string(),
                    performed_on: None,
                }],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            updated.vaccinations,
            vec![StudentVaccination {
                name: "АКДС".to_string(),
                performed_on: None,
            }]
        );
        assert_eq!(
            list_dict_rows_core(Lang::Ru, &conn, DictKind::Vaccination)
                .unwrap()
                .len(),
            3
        );
    }

    #[test]
    fn student_card_vaccination_date_requires_name_and_valid_past_date() {
        let mut conn = open_memory();
        let mut input = card_input("Иван Иванов");

        input.vaccinations = vec![StudentVaccination {
            name: "   ".to_string(),
            performed_on: Some("2020-01-01".to_string()),
        }];
        assert_eq!(
            create_student_core(Lang::Ru, &mut conn, &input).unwrap_err(),
            "Укажите название прививки"
        );

        input.vaccinations = vec![StudentVaccination {
            name: "BCG".to_string(),
            performed_on: Some("2999-01-01".to_string()),
        }];
        assert_eq!(
            create_student_core(Lang::Ru, &mut conn, &input).unwrap_err(),
            "Дата прививки не может быть в будущем"
        );

        input.vaccinations = vec![StudentVaccination {
            name: "BCG".to_string(),
            performed_on: Some("31.02.2020".to_string()),
        }];
        assert_eq!(
            create_student_core(Lang::Ru, &mut conn, &input).unwrap_err(),
            "Некорректная дата прививки"
        );

        assert!(list_student_cards_core(Lang::Ru, &conn, Some("Иван"))
            .unwrap()
            .is_empty());
        assert!(list_dict_rows_core(Lang::Ru, &conn, DictKind::Vaccination)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn missing_student_card_returns_localized_error() {
        let mut conn = open_memory();
        let error = student_card_core(Lang::Ru, &conn, 999).unwrap_err();
        assert!(error.contains("не найден"), "{error}");
        let error =
            update_student_card_core(Lang::Ru, &mut conn, 999, &card_input("Иван")).unwrap_err();
        assert!(error.contains("не найден"), "{error}");
    }

    #[test]
    fn create_reuses_students_case_insensitively() {
        let mut conn = open_memory();
        let first = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 2, "2026-12-10T09:15:00"),
        )
        .unwrap();
        let second = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("  иван  иванов", "анальгин", 1, "2026-12-11T10:00:00"),
        )
        .unwrap();

        assert_eq!(first.student_id, second.student_id);
        assert_eq!(
            first.medications[0].medication_id,
            second.medications[0].medication_id
        );
        assert_eq!(second.full_name, "Иван Иванов");
        assert_eq!(second.medications[0].name, "Анальгин");

        let students = list_students_core(Lang::Az, &conn, None).unwrap();
        let medications = list_medications_core(Lang::Az, &conn, None).unwrap();
        assert_eq!(students.len(), 1);
        assert_eq!(medications.len(), 1);
        assert_eq!(students[0].dispensing_count, 2);
        assert_eq!(medications[0].total_quantity, 3);
    }

    #[test]
    fn reversed_word_order_is_a_different_student() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иванов Иван", "Анальгин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();

        let students = list_students_core(Lang::Az, &conn, None).unwrap();
        assert_eq!(students.len(), 2);
    }

    #[test]
    fn create_and_update_validate_input() {
        let mut conn = open_memory();
        let error = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 0, "2026-12-10T09:15:00"),
        )
        .unwrap_err();
        assert!(error.contains("1-dən"), "{error}");

        let error = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("   ", "Анальгин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap_err();
        assert!(error.contains("Ad, soyad göstərin"), "{error}");

        let error = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 1, "2026-02-31T10:00:00"),
        )
        .unwrap_err();
        assert!(error.contains("düzgün göstərin"), "{error}");

        let error = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 1, "2999-01-01T10:00:00"),
        )
        .unwrap_err();
        assert!(error.contains("gələcəkdə"), "{error}");
    }

    #[test]
    fn update_relinks_record_and_keeps_old_dictionaries() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 2, "2026-12-10T09:15:00"),
        )
        .unwrap();

        let updated = update_dispensing_core(
            Lang::Az,
            &mut conn,
            record.id,
            &input("Пётр Петров", "Аспирин", 5, "2026-12-11T12:30:00"),
        )
        .unwrap();

        assert!(updated.student_id != record.student_id);
        assert_eq!(updated.medications[0].name, "Аспирин");
        assert_eq!(updated.total_quantity, 5);

        let students = list_students_core(Lang::Az, &conn, None).unwrap();
        assert_eq!(students.len(), 2);
        assert!(students
            .iter()
            .any(|s| s.full_name == "Иван Иванов" && s.dispensing_count == 0));
    }

    #[test]
    fn list_sorts_newest_first_and_paginates() {
        let mut conn = open_memory();
        for (quantity, issued) in [
            (1, "2026-12-10T09:15:00"),
            (2, "2026-12-12T09:15:00"),
            (3, "2026-12-11T09:15:00"),
        ] {
            create_dispensing_core(
                Lang::Az,
                &mut conn,
                &input("Иван Иванов", "Анальгин", quantity, issued),
            )
            .unwrap();
        }

        let all = list_dispensings_core(Lang::Az, &conn, &DispensingFilter::default()).unwrap();
        assert_eq!(all.total, 3);
        assert_eq!(all.items[0].total_quantity, 2);
        assert_eq!(all.items[2].total_quantity, 1);

        let page = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                sent_home: None,
                search: None,
                student_id: None,
                limit: Some(2),
                offset: Some(2),
            },
        )
        .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.total, 3);
    }

    #[test]
    fn list_search_treats_special_characters_literally() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Скидка 50%", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Пётр Петров", "Аспирин", 1, "2026-12-11T09:15:00"),
        )
        .unwrap();

        let by_percent = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                sent_home: None,
                search: Some("50%".to_string()),
                student_id: None,
                limit: None,
                offset: None,
            },
        )
        .unwrap();
        assert_eq!(by_percent.total, 1);
        assert_eq!(by_percent.items[0].medications[0].name, "Скидка 50%");

        let by_underscore = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                sent_home: None,
                search: Some("_".to_string()),
                student_id: None,
                limit: None,
                offset: None,
            },
        )
        .unwrap();
        assert_eq!(by_underscore.total, 0);

        let by_full_name = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                sent_home: None,
                search: Some("иван иванов".to_string()),
                student_id: None,
                limit: None,
                offset: None,
            },
        )
        .unwrap();
        assert_eq!(by_full_name.total, 1);
    }

    #[test]
    fn delete_dispensing_keeps_dictionaries() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 2, "2026-12-10T09:15:00"),
        )
        .unwrap();
        delete_dispensing_core(Lang::Az, &conn, record.id).unwrap();
        assert_eq!(
            list_dispensings_core(Lang::Az, &conn, &DispensingFilter::default())
                .unwrap()
                .total,
            0
        );
        assert_eq!(list_students_core(Lang::Az, &conn, None).unwrap().len(), 1);
        assert_eq!(
            list_medications_core(Lang::Az, &conn, None).unwrap().len(),
            1
        );
    }

    #[test]
    fn autocomplete_prefers_prefix_and_usage() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Сидоров", "Анальгин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Пётр Абрамов", "Панацея", 1, "2026-12-10T10:15:00"),
        )
        .unwrap();

        let students = search_students_core(Lang::Az, &conn, "ива").unwrap();
        assert_eq!(students.first().map(String::as_str), Some("Иван Сидоров"));

        let medications = search_medications_core(Lang::Az, &conn, "ана").unwrap();
        assert_eq!(medications.first().map(String::as_str), Some("Анальгин"));
        assert!(medications.contains(&"Панацея".to_string()));
    }

    #[test]
    fn autocomplete_is_case_insensitive_for_cyrillic() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();

        assert_eq!(
            search_medications_core(Lang::Az, &conn, "анал").unwrap(),
            vec!["Анальгин".to_string()]
        );
        assert_eq!(
            search_students_core(Lang::Az, &conn, "ИВА").unwrap(),
            vec!["Иван Иванов".to_string()]
        );
    }

    #[test]
    fn dictionary_updates_allow_case_change_but_not_collisions() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Пётр Петров", "Аспирин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();

        let student = update_student_core(Lang::Az, &conn, 1, "ИВАН ИВАНОВ").unwrap();
        assert_eq!(student.full_name, "ИВАН ИВАНОВ");

        let collision = update_student_core(Lang::Az, &conn, 1, "пётр петров").unwrap_err();
        assert!(collision.contains("mövcuddur"), "{collision}");

        let medication = update_medication_core(Lang::Az, &conn, 1, "АНАЛЬГИН").unwrap();
        assert_eq!(medication.name, "АНАЛЬГИН");

        let collision = update_medication_core(Lang::Az, &conn, 1, "аспирин").unwrap_err();
        assert!(collision.contains("mövcuddur"), "{collision}");

        let empty = update_medication_core(Lang::Az, &conn, 1, "   ").unwrap_err();
        assert!(empty.contains("göstərin"), "{empty}");
    }

    #[test]
    fn dictionary_delete_respects_links() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &input("Иван Иванов", "Анальгин", 1, "2026-12-10T09:15:00"),
        )
        .unwrap();

        let student_error = delete_student_core(Lang::Az, &conn, 1).unwrap_err();
        assert!(student_error.contains("əlaqəli qeydlər"), "{student_error}");
        let medication_error = delete_medication_core(Lang::Az, &conn, 1).unwrap_err();
        assert!(
            medication_error.contains("əlaqəli qeydlər"),
            "{medication_error}"
        );

        conn.execute("DELETE FROM dispensings", []).unwrap();
        delete_student_core(Lang::Az, &conn, 1).unwrap();
        delete_medication_core(Lang::Az, &conn, 1).unwrap();
        assert!(list_students_core(Lang::Az, &conn, None)
            .unwrap()
            .is_empty());
        assert!(list_medications_core(Lang::Az, &conn, None)
            .unwrap()
            .is_empty());
    }

    fn full_input(full_name: &str, medication: &str, first_aid: &[&str]) -> CreateDispensingInput {
        CreateDispensingInput {
            full_name: full_name.to_string(),
            medications: vec![CreateMedicationLine {
                medication_name: medication.to_string(),
                quantity: 1,
            }],
            issued_at: "2026-12-10T09:15:00".to_string(),
            diagnosis: Some("ОРВИ".to_string()),
            note: Some("Позвонить родителям".to_string()),
            grade: "9Б".to_string(),
            temperature: Some(36.6),
            sent_home: true,
            first_aid: first_aid.iter().map(|value| value.to_string()).collect(),
        }
    }

    #[test]
    fn optional_fields_default_to_null() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Иван Иванов".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Анальгин".to_string(),
                    quantity: 1,
                }],
                issued_at: "2026-12-10T09:15:00".to_string(),
                grade: "7А".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(record.temperature, None);
        assert_eq!(record.diagnosis_name, None);
        assert_eq!(record.note_name, None);
        assert!(record.first_aid.is_empty());
        assert!(!record.sent_home);
        assert_eq!(record.grade_name, "7А");

        let stored: Option<f64> = conn
            .query_row(
                "SELECT temperature FROM dispensings WHERE id = ?1",
                params![record.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stored, None);
        let links: i64 = conn
            .query_row("SELECT COUNT(*) FROM dispensing_first_aid", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(links, 0);
    }

    #[test]
    fn grade_is_required() {
        let mut conn = open_memory();
        let error = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Иван Иванов".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Анальгин".to_string(),
                    quantity: 1,
                }],
                issued_at: "2026-12-10T09:15:00".to_string(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(error.contains("Sinif göstərin"), "{error}");
    }

    #[test]
    fn first_aid_resolves_dictionary_and_dedupes() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &full_input("Иван Иванов", "Анальгин", &["Покой", "покой ", "Покой"]),
        )
        .unwrap();

        assert_eq!(record.first_aid, vec!["Покой".to_string()]);
        let actions: i64 = conn
            .query_row("SELECT COUNT(*) FROM first_aid_actions", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(actions, 1);
    }

    #[test]
    fn first_aid_order_follows_dictionary_id() {
        let mut conn = open_memory();
        {
            let tx = conn.transaction().unwrap();
            find_or_create_dict(Lang::Az, &tx, DictKind::FirstAid, "Покой").unwrap();
            find_or_create_dict(Lang::Az, &tx, DictKind::FirstAid, "Холод").unwrap();
            tx.commit().unwrap();
        }

        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &full_input("Иван Иванов", "Анальгин", &["Холод", "Покой"]),
        )
        .unwrap();

        assert_eq!(
            record.first_aid,
            vec!["Покой".to_string(), "Холод".to_string()]
        );
    }

    #[test]
    fn first_aid_update_replaces_links() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &full_input("Иван Иванов", "Анальгин", &["Покой", "Холод"]),
        )
        .unwrap();

        let updated = update_dispensing_core(
            Lang::Az,
            &mut conn,
            record.id,
            &full_input("Иван Иванов", "Анальгин", &["Обработка раны"]),
        )
        .unwrap();

        assert_eq!(updated.first_aid, vec!["Обработка раны".to_string()]);
        let links: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM dispensing_first_aid WHERE dispensing_id = ?1",
                params![record.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(links, 1);
        let actions: i64 = conn
            .query_row("SELECT COUNT(*) FROM first_aid_actions", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(actions, 3);
    }

    #[test]
    fn delete_dispensing_removes_first_aid_links() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &full_input("Иван Иванов", "Анальгин", &["Покой"]),
        )
        .unwrap();
        delete_dispensing_core(Lang::Az, &conn, record.id).unwrap();

        let links: i64 = conn
            .query_row("SELECT COUNT(*) FROM dispensing_first_aid", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(links, 0);
        let actions: i64 = conn
            .query_row("SELECT COUNT(*) FROM first_aid_actions", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(actions, 1);
    }

    fn count_for(conn: &Connection, search: &str) -> i64 {
        list_dispensings_core(
            Lang::Az,
            conn,
            &DispensingFilter {
                search: Some(search.to_string()),
                ..Default::default()
            },
        )
        .unwrap()
        .total
    }

    #[test]
    fn list_search_covers_all_text_fields() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &full_input("Иван Иванов", "Анальгин", &["Холод"]),
        )
        .unwrap();

        for query in ["иван", "анальгин", "орви", "родител", "9б", "холод"]
        {
            assert_eq!(count_for(&conn, query), 1, "поиск по {query}");
        }
        assert_eq!(count_for(&conn, "36.6"), 0, "температура не ищется");
        assert_eq!(count_for(&conn, "36,6"), 0);
    }

    #[test]
    fn list_filters_sent_home() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &full_input("Иван Иванов", "Анальгин", &["Покой"]),
        )
        .unwrap();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Пётр Петров".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Аспирин".to_string(),
                    quantity: 1,
                }],
                issued_at: "2026-12-11T09:15:00".to_string(),
                grade: "7А".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let all = list_dispensings_core(Lang::Az, &conn, &DispensingFilter::default()).unwrap();
        assert_eq!(all.total, 2);

        let only_home = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                sent_home: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(only_home.total, 1);
        assert_eq!(only_home.items.len(), 1);
        assert_eq!(only_home.items[0].full_name, "Иван Иванов");
    }

    #[test]
    fn list_filters_by_student_and_combines_with_other_filters() {
        let mut conn = open_memory();
        let first_visit = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Иван Иванов".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Анальгин".to_string(),
                    quantity: 1,
                }],
                issued_at: "2026-12-10T09:15:00".to_string(),
                grade: "7А".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let sent_home = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Иван Иванов".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Аспирин".to_string(),
                    quantity: 1,
                }],
                issued_at: "2026-12-12T09:15:00".to_string(),
                grade: "7А".to_string(),
                sent_home: true,
                ..Default::default()
            },
        )
        .unwrap();
        let other = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Пётр Петров".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Аспирин".to_string(),
                    quantity: 1,
                }],
                issued_at: "2026-12-11T09:15:00".to_string(),
                grade: "8А".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let by_student = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                student_id: Some(first_visit.student_id),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(by_student.total, 2);
        assert_eq!(by_student.items.len(), 2);
        assert_eq!(by_student.items[0].id, sent_home.id);
        assert_eq!(by_student.items[1].id, first_visit.id);

        let home_for_student = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                student_id: Some(first_visit.student_id),
                sent_home: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(home_for_student.total, 1);
        assert_eq!(home_for_student.items[0].id, sent_home.id);

        let search_for_student = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                student_id: Some(first_visit.student_id),
                search: Some("аспирин".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(search_for_student.total, 1);
        assert_eq!(search_for_student.items[0].id, sent_home.id);

        let other_student = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                student_id: Some(other.student_id),
                search: Some("иван".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(other_student.total, 0);

        let page = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                student_id: Some(first_visit.student_id),
                limit: Some(1),
                offset: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(page.total, 2);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, first_visit.id);
    }

    #[test]
    fn list_total_matches_rows_with_multiple_first_aid() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &full_input(
                "Иван Иванов",
                "Анальгин",
                &["Покой", "Холод", "Обработка раны"],
            ),
        )
        .unwrap();

        let result = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                search: Some("покой".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.total, 1);
        assert_eq!(result.items.len(), 1);
        assert_eq!(result.items[0].first_aid.len(), 3);
    }

    #[test]
    fn dictionary_rename_applies_to_records() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &full_input("Иван Иванов", "Анальгин", &["Покой"]),
        )
        .unwrap();
        assert_eq!(record.diagnosis_name.as_deref(), Some("ОРВИ"));

        let diagnosis_id: i64 = conn
            .query_row(
                "SELECT diagnosis_id FROM dispensings WHERE id = ?1",
                params![record.id],
                |row| row.get(0),
            )
            .unwrap();
        update_dict_core(Lang::Az, &conn, DictKind::Diagnosis, diagnosis_id, "ОРЗ").unwrap();

        let refreshed = fetch_dispensing(Lang::Az, &conn, record.id).unwrap();
        assert_eq!(refreshed.diagnosis_name.as_deref(), Some("ОРЗ"));
    }

    fn visit_input(lines: Vec<(&str, i64)>) -> CreateDispensingInput {
        CreateDispensingInput {
            full_name: "Иван Иванов".to_string(),
            medications: lines
                .into_iter()
                .map(|(name, quantity)| CreateMedicationLine {
                    medication_name: name.to_string(),
                    quantity,
                })
                .collect(),
            issued_at: "2026-12-10T09:15:00".to_string(),
            grade: "7А".to_string(),
            ..Default::default()
        }
    }

    /// Помощь оказали, препарат не понадобился — такой визит допустим и без
    /// лекарств: отчёты считают его по `dispensings`.
    #[test]
    fn visit_without_medications_is_allowed() {
        let mut conn = open_memory();
        let record = create_dispensing_core(Lang::Az, &mut conn, &visit_input(vec![])).unwrap();
        assert!(record.medications.is_empty());
        assert_eq!(record.total_quantity, 0);
        assert_eq!(record.full_name, "Иван Иванов");
        assert_eq!(record.grade_name, "7А");
    }

    #[test]
    fn create_stores_medications_with_quantities() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &visit_input(vec![("Аспирин", 1), ("Анальгин", 2)]),
        )
        .unwrap();

        assert_eq!(record.medications.len(), 2);
        assert_eq!(record.medications[1].name, "Анальгин");
        assert_eq!(record.medications[1].quantity, 2);
        assert_eq!(record.medications[0].name, "Аспирин");
        assert_eq!(record.total_quantity, 3);
    }

    #[test]
    fn duplicate_medication_is_stored_once() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &visit_input(vec![("Анальгин", 2), ("анальгин ", 1)]),
        )
        .unwrap();
        assert_eq!(record.medications.len(), 1);
        assert_eq!(record.medications[0].quantity, 2);
    }

    #[test]
    fn update_replaces_medication_set() {
        let mut conn = open_memory();
        let record = create_dispensing_core(
            Lang::Az,
            &mut conn,
            &visit_input(vec![("Анальгин", 2), ("Аспирин", 1)]),
        )
        .unwrap();

        let updated = update_dispensing_core(
            Lang::Az,
            &mut conn,
            record.id,
            &visit_input(vec![("Аспирин", 5)]),
        )
        .unwrap();

        assert_eq!(updated.medications.len(), 1);
        assert_eq!(updated.medications[0].name, "Аспирин");
        assert_eq!(updated.total_quantity, 5);
        let lines: i64 = conn
            .query_row("SELECT COUNT(*) FROM dispensing_medications", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(lines, 1);
    }

    #[test]
    fn search_by_any_medication_matches_visit_once() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &visit_input(vec![("Анальгин", 2), ("Аспирин", 1)]),
        )
        .unwrap();

        let result = list_dispensings_core(
            Lang::Az,
            &conn,
            &DispensingFilter {
                search: Some("аспирин".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.total, 1);
        assert_eq!(result.items.len(), 1);
        assert_eq!(result.items[0].medications.len(), 2);
    }

    #[test]
    fn suggestions_prioritise_prefix_then_usage_then_alphabet() {
        let mut items = vec![
            ("Zeytun".to_string(), 0, 1),
            ("Ənzəli".to_string(), 5, 0),
            ("Ağdaş".to_string(), 0, 0),
        ];
        sort_suggestions(&mut items);
        let names: Vec<String> = items.into_iter().map(|(name, ..)| name).collect();
        assert_eq!(names, vec!["Ənzəli", "Ağdaş", "Zeytun"]);
    }

    #[test]
    fn suggestions_are_capped_at_twenty_after_sorting() {
        let mut items: Vec<(String, i64, i64)> = (0..30)
            .map(|index| (format!("Ad{index:02}"), index, 0))
            .collect();
        sort_suggestions(&mut items);
        assert_eq!(items.len(), 20);
        // После обрезки остаются самые частые, а не первые попавшиеся.
        assert_eq!(items[0].0, "Ad29");
    }
}
