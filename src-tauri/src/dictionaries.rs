use crate::i18n::{tr, tr1, Key, Lang};
use crate::models::{DictKind, DictionaryRow};
use crate::queries::{like_contains, like_prefix};
use crate::text::{az_compare, normalize_display, normalize_key};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

/// Выражение счёта использований. У связки `dispensing_first_aid` нет
/// `rowid` (таблица `WITHOUT ROWID`), поэтому считать нужно по её колонке.
fn usage_count_expr(kind: DictKind) -> &'static str {
    match kind {
        DictKind::Diagnosis | DictKind::Note | DictKind::Grade => "COUNT(u.id)",
        DictKind::FirstAid => "COUNT(u.dispensing_id)",
        DictKind::Illness | DictKind::Allergy => "COUNT(u.student_id)",
        DictKind::Vaccination => "COUNT(u.id)",
    }
}

/// Соединение для подсчёта использований: у первой помощи связь
/// many-to-many, у остальных справочников — колонка в `dispensings`.
fn usage_join(kind: DictKind) -> &'static str {
    match kind {
        DictKind::Diagnosis => "LEFT JOIN dispensings u ON u.diagnosis_id = t.id",
        DictKind::Note => "LEFT JOIN dispensings u ON u.note_id = t.id",
        DictKind::Grade => "LEFT JOIN students u ON u.grade_id = t.id",
        DictKind::FirstAid => "LEFT JOIN dispensing_first_aid u ON u.first_aid_id = t.id",
        DictKind::Illness => "LEFT JOIN student_illnesses u ON u.illness_id = t.id",
        DictKind::Allergy => "LEFT JOIN student_allergies u ON u.allergy_id = t.id",
        DictKind::Vaccination => "LEFT JOIN student_vaccinations u ON u.vaccination_id = t.id",
    }
}

/// Естественный порядок закрытого словаря классов: сначала число, потом
/// буква. `10А` должен идти после `8А`, поэтому строковая сортировка не
/// годится. Нераспознанные значения уходят в конец.
pub fn grade_key(norm: &str) -> (i64, String) {
    let mut digits = String::new();
    for ch in norm.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else {
            break;
        }
    }
    if digits.is_empty() {
        return (i64::MAX, norm.to_string());
    }
    let number = digits.parse::<i64>().unwrap_or(i64::MAX);
    let rest: String = norm[digits.len()..]
        .trim_start_matches([' ', '-'])
        .to_string();
    if rest.chars().count() > 1 {
        return (i64::MAX, norm.to_string());
    }
    (number, rest)
}

/// Ищет значение в справочнике и создаёт его при отсутствии. Пустая строка
/// не порождает строку справочника: вызывающая сторона получает `None` и
/// пишет NULL вместо внешнего ключа.
pub fn find_or_create_dict(
    lang: Lang,
    tx: &Transaction<'_>,
    kind: DictKind,
    name: &str,
) -> Result<Option<i64>, String> {
    let display = normalize_display(name);
    if display.is_empty() {
        return Ok(None);
    }
    let norm = normalize_key(&display);
    let table = kind.table();

    tx.execute(
        &format!("INSERT OR IGNORE INTO {table} (name, name_norm) VALUES (?1, ?2)"),
        params![display, norm],
    )
    .map_err(|e| tr1(lang, Key::ErrSaveDictValue, e))?;

    let id: i64 = tx
        .query_row(
            &format!("SELECT id FROM {table} WHERE name_norm = ?1"),
            params![norm],
            |row| row.get(0),
        )
        .map_err(|e| tr1(lang, Key::ErrFindDictValue, e))?;
    Ok(Some(id))
}

pub fn search_dict_core(
    lang: Lang,
    conn: &Connection,
    kind: DictKind,
    query: &str,
) -> Result<Vec<String>, String> {
    let key = normalize_key(query);
    let contains = like_contains(&key);
    let prefix = like_prefix(&key);
    let table = kind.table();
    let join = usage_join(kind);
    let count = usage_count_expr(kind);

    let sql = format!(
        r#"
        SELECT t.name,
               t.id,
               {count} AS usage_count,
               CASE WHEN t.name_norm LIKE ?2 ESCAPE '\' THEN 0 ELSE 1 END AS prefix_rank
        FROM {table} t
        {join}
        WHERE t.name_norm LIKE ?1 ESCAPE '\'
        GROUP BY t.id
        "#
    );

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareDictSearch, e))?;
    let rows = stmt
        .query_map(params![contains, prefix], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| tr1(lang, Key::ErrRunDictSearch, e))?;
    let mut rows = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrRunDictSearch, e))?;
    match kind {
        DictKind::Grade => rows.sort_by_key(|(name, ..)| grade_key(&normalize_key(name))),
        DictKind::FirstAid => rows.sort_by_key(|(_, id, ..)| *id),
        DictKind::Diagnosis
        | DictKind::Note
        | DictKind::Illness
        | DictKind::Allergy
        | DictKind::Vaccination => {
            rows.sort_by(|a, b| {
                a.3.cmp(&b.3)
                    .then_with(|| b.2.cmp(&a.2))
                    .then_with(|| az_compare(&a.0, &b.0))
            });
        }
    }
    let names = rows.into_iter().map(|(name, ..)| name).collect::<Vec<_>>();
    Ok(names)
}

pub fn list_dict_rows_core(
    lang: Lang,
    conn: &Connection,
    kind: DictKind,
) -> Result<Vec<DictionaryRow>, String> {
    let table = kind.table();
    let join = usage_join(kind);
    let count = usage_count_expr(kind);
    let sql = format!(
        r#"
        SELECT t.id, t.name, {count} AS usage_count, t.created_at
        FROM {table} t
        {join}
        GROUP BY t.id
        "#
    );

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareDictList, e))?;
    let rows = stmt
        .query_map([], |row| {
            Ok(DictionaryRow {
                id: row.get(0)?,
                name: row.get(1)?,
                usage_count: row.get(2)?,
                created_at: row.get(3)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrReadDictionary, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadDictionary, e))?;

    match kind {
        DictKind::Grade => {
            items.sort_by_key(|item| grade_key(&normalize_key(&item.name)));
        }
        DictKind::FirstAid => items.sort_by_key(|item| item.id),
        DictKind::Diagnosis
        | DictKind::Note
        | DictKind::Illness
        | DictKind::Allergy
        | DictKind::Vaccination => {
            items.sort_by(|a, b| az_compare(&a.name, &b.name));
        }
    }
    Ok(items)
}

fn dict_row(
    lang: Lang,
    conn: &Connection,
    kind: DictKind,
    id: i64,
) -> Result<DictionaryRow, String> {
    let table = kind.table();
    let join = usage_join(kind);
    let count = usage_count_expr(kind);
    conn.query_row(
        &format!(
            r#"
            SELECT t.id, t.name, {count}, t.created_at
            FROM {table} t
            {join}
            WHERE t.id = ?1
            GROUP BY t.id
            "#
        ),
        params![id],
        |row| {
            Ok(DictionaryRow {
                id: row.get(0)?,
                name: row.get(1)?,
                usage_count: row.get(2)?,
                created_at: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(|e| tr1(lang, Key::ErrReadDictValue, e))?
    .ok_or_else(|| tr(lang, Key::DictionaryValueNotFound).to_string())
}

pub fn update_dict_core(
    lang: Lang,
    conn: &Connection,
    kind: DictKind,
    id: i64,
    name: &str,
) -> Result<DictionaryRow, String> {
    let display = normalize_display(name);
    if display.is_empty() {
        return Err(tr(lang, Key::DictionaryValueRequired).to_string());
    }
    let norm = normalize_key(&display);
    let table = kind.table();

    let conflict: Option<i64> = conn
        .query_row(
            &format!("SELECT id FROM {table} WHERE name_norm = ?1 AND id <> ?2"),
            params![norm, id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| tr1(lang, Key::ErrCheckUnique, e))?;
    if conflict.is_some() {
        return Err(tr(
            lang,
            match kind {
                DictKind::Diagnosis => Key::ValueExistsDiagnosis,
                DictKind::Note => Key::ValueExistsNote,
                DictKind::Grade => Key::ValueExistsGrade,
                DictKind::FirstAid => Key::ValueExistsFirstAid,
                DictKind::Illness => Key::ValueExistsIllness,
                DictKind::Allergy => Key::ValueExistsAllergy,
                DictKind::Vaccination => Key::ValueExistsVaccination,
            },
        )
        .to_string());
    }

    let affected = conn
        .execute(
            &format!("UPDATE {table} SET name = ?1, name_norm = ?2 WHERE id = ?3"),
            params![display, norm, id],
        )
        .map_err(|e| tr1(lang, Key::ErrRenameDictValue, e))?;
    if affected == 0 {
        return Err(tr(lang, Key::DictionaryValueNotFound).to_string());
    }

    dict_row(lang, conn, kind, id)
}

pub fn delete_dict_core(
    lang: Lang,
    conn: &Connection,
    kind: DictKind,
    id: i64,
) -> Result<(), String> {
    let table = kind.table();
    match conn.execute(&format!("DELETE FROM {table} WHERE id = ?1"), params![id]) {
        Ok(0) => Err(tr(lang, Key::DictionaryValueNotFound).to_string()),
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(code, _))
            if code.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Err(tr(lang, Key::ValueInUse).to_string())
        }
        Err(e) => Err(tr1(lang, Key::ErrDeleteDictValue, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;
    use crate::models::{CreateDispensingInput, CreateMedicationLine};
    use crate::queries::create_dispensing_core;

    fn dispensing(conn: &mut Connection, full_name: &str, medication: &str) {
        create_dispensing_core(
            Lang::Az,
            conn,
            &CreateDispensingInput {
                full_name: full_name.to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: medication.to_string(),
                    quantity: 1,
                }],
                issued_at: "2026-12-10T09:15:00".to_string(),
                grade: "7А".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
    }

    #[test]
    fn dictionary_kinds_do_not_mix() {
        let mut conn = open_memory();
        dispensing(&mut conn, "Иван Иванов", "Анальгин");

        let tx = conn.transaction().unwrap();
        find_or_create_dict(Lang::Az, &tx, DictKind::Diagnosis, "Простуда").unwrap();
        tx.commit().unwrap();

        assert_eq!(
            search_dict_core(Lang::Az, &conn, DictKind::Diagnosis, "прос").unwrap(),
            vec!["Простуда".to_string()]
        );
        assert!(search_dict_core(Lang::Az, &conn, DictKind::Note, "прос")
            .unwrap()
            .is_empty());
        assert!(search_dict_core(Lang::Az, &conn, DictKind::Grade, "прос")
            .unwrap()
            .is_empty());
        assert!(
            search_dict_core(Lang::Az, &conn, DictKind::FirstAid, "прос")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn medical_dictionaries_are_independent_and_sorted() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        for name in ["Qrip", "Allergik rinit", "Zökəm"] {
            find_or_create_dict(Lang::Az, &tx, DictKind::Illness, name).unwrap();
        }
        find_or_create_dict(Lang::Az, &tx, DictKind::Allergy, "Toz").unwrap();
        tx.commit().unwrap();

        let illnesses: Vec<String> = list_dict_rows_core(Lang::Az, &conn, DictKind::Illness)
            .unwrap()
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(illnesses, vec!["Allergik rinit", "Qrip", "Zökəm"]);
        assert_eq!(
            search_dict_core(Lang::Az, &conn, DictKind::Illness, "q").unwrap(),
            vec!["Qrip".to_string()]
        );
        assert_eq!(
            search_dict_core(Lang::Az, &conn, DictKind::Allergy, "toz").unwrap(),
            vec!["Toz".to_string()]
        );
        assert!(search_dict_core(Lang::Az, &conn, DictKind::Allergy, "q")
            .unwrap()
            .is_empty());
        assert!(
            search_dict_core(Lang::Az, &conn, DictKind::Diagnosis, "qrip")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn medical_dictionary_usage_counts_card_links() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        let illness_used = find_or_create_dict(Lang::Az, &tx, DictKind::Illness, "Qrip")
            .unwrap()
            .unwrap();
        let illness_free = find_or_create_dict(Lang::Az, &tx, DictKind::Illness, "Zökəm")
            .unwrap()
            .unwrap();
        let allergy_used = find_or_create_dict(Lang::Az, &tx, DictKind::Allergy, "Toz")
            .unwrap()
            .unwrap();
        tx.commit().unwrap();

        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов','иван иванов')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO student_illnesses (student_id, illness_id) VALUES (1, ?1)",
            params![illness_used],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO student_allergies (student_id, allergy_id) VALUES (1, ?1)",
            params![allergy_used],
        )
        .unwrap();

        let illness_rows = list_dict_rows_core(Lang::Az, &conn, DictKind::Illness).unwrap();
        assert_eq!(
            illness_rows
                .iter()
                .find(|row| row.id == illness_used)
                .unwrap()
                .usage_count,
            1
        );
        assert_eq!(
            illness_rows
                .iter()
                .find(|row| row.id == illness_free)
                .unwrap()
                .usage_count,
            0
        );
        let allergy_rows = list_dict_rows_core(Lang::Az, &conn, DictKind::Allergy).unwrap();
        assert_eq!(allergy_rows[0].usage_count, 1);

        let error = delete_dict_core(Lang::Az, &conn, DictKind::Illness, illness_used).unwrap_err();
        assert!(error.contains("istifadə olunur"), "{error}");
        delete_dict_core(Lang::Az, &conn, DictKind::Illness, illness_free).unwrap();
    }

    #[test]
    fn grade_usage_includes_student_card() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        let grade = find_or_create_dict(Lang::Az, &tx, DictKind::Grade, "8A")
            .unwrap()
            .unwrap();
        tx.commit().unwrap();

        conn.execute(
            "INSERT INTO students (full_name, full_name_norm, grade_id) VALUES ('Иван Иванов','иван иванов',?1)",
            params![grade],
        )
        .unwrap();

        let rows = list_dict_rows_core(Lang::Az, &conn, DictKind::Grade).unwrap();
        assert_eq!(rows[0].usage_count, 1);

        conn.execute(
            "INSERT INTO students (full_name, full_name_norm, grade_id) VALUES ('Пётр Петров','пётр петров',?1)",
            params![grade],
        )
        .unwrap();
        let rows = list_dict_rows_core(Lang::Az, &conn, DictKind::Grade).unwrap();
        assert_eq!(rows[0].usage_count, 2);

        let error = delete_dict_core(Lang::Az, &conn, DictKind::Grade, grade).unwrap_err();
        assert!(error.contains("istifadə olunur"), "{error}");
    }

    #[test]
    fn vaccination_dictionary_usage_and_sort() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        let bcg = find_or_create_dict(Lang::Az, &tx, DictKind::Vaccination, "BCG")
            .unwrap()
            .unwrap();
        let free = find_or_create_dict(Lang::Az, &tx, DictKind::Vaccination, "АКДС")
            .unwrap()
            .unwrap();
        tx.commit().unwrap();

        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов','иван иванов')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO student_vaccinations (student_id, vaccination_id, performed_on)
             VALUES (1, ?1, '2012-05-10')",
            params![bcg],
        )
        .unwrap();

        let rows = list_dict_rows_core(Lang::Az, &conn, DictKind::Vaccination).unwrap();
        assert_eq!(
            rows.iter().find(|row| row.id == bcg).unwrap().usage_count,
            1
        );
        assert_eq!(
            rows.iter().find(|row| row.id == free).unwrap().usage_count,
            0
        );
        let names: Vec<String> = rows.into_iter().map(|row| row.name).collect();
        assert_eq!(names, vec!["BCG", "АКДС"]);

        update_dict_core(Lang::Az, &conn, DictKind::Vaccination, bcg, "BCG-2").unwrap();
        let renamed: String = conn
            .query_row(
                "SELECT v.name FROM student_vaccinations sv
                 JOIN vaccinations v ON v.id = sv.vaccination_id
                 WHERE sv.student_id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(renamed, "BCG-2");

        let error = delete_dict_core(Lang::Az, &conn, DictKind::Vaccination, bcg).unwrap_err();
        assert!(error.contains("istifadə olunur"), "{error}");
        delete_dict_core(Lang::Az, &conn, DictKind::Vaccination, free).unwrap();
    }

    #[test]
    fn empty_value_is_not_stored() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        assert_eq!(
            find_or_create_dict(Lang::Az, &tx, DictKind::Note, "   ").unwrap(),
            None
        );
        tx.commit().unwrap();
        assert!(list_dict_rows_core(Lang::Az, &conn, DictKind::Note)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn search_is_case_insensitive_and_prefers_prefix() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        for name in ["ОРВИ", "Острая простуда", "ангина"] {
            find_or_create_dict(Lang::Az, &tx, DictKind::Diagnosis, name).unwrap();
        }
        tx.commit().unwrap();

        assert_eq!(
            search_dict_core(Lang::Az, &conn, DictKind::Diagnosis, "простуда").unwrap(),
            vec!["Острая простуда".to_string()]
        );
        let by_o = search_dict_core(Lang::Az, &conn, DictKind::Diagnosis, "о").unwrap();
        assert_eq!(by_o.len(), 2);
        assert!(by_o.contains(&"ОРВИ".to_string()));
    }

    #[test]
    fn list_rows_counts_usage() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        let used = find_or_create_dict(Lang::Az, &tx, DictKind::Diagnosis, "ОРВИ")
            .unwrap()
            .unwrap();
        let free = find_or_create_dict(Lang::Az, &tx, DictKind::Diagnosis, "Ангина")
            .unwrap()
            .unwrap();
        tx.commit().unwrap();

        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов','иван иванов')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO medications (name, name_norm) VALUES ('Анальгин','анальгин')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO grades (name, name_norm) VALUES ('7А','7а')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO dispensings (student_id, diagnosis_id, issued_at)
             VALUES (1,?1,'2026-12-10T09:15:00')",
            params![used],
        )
        .unwrap();

        let rows = list_dict_rows_core(Lang::Az, &conn, DictKind::Diagnosis).unwrap();
        let used_row = rows.iter().find(|r| r.id == used).unwrap();
        let free_row = rows.iter().find(|r| r.id == free).unwrap();
        assert_eq!(used_row.usage_count, 1);
        assert_eq!(free_row.usage_count, 0);
    }

    #[test]
    fn rename_allows_case_change_but_not_collision() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        let first = find_or_create_dict(Lang::Az, &tx, DictKind::Grade, "7А")
            .unwrap()
            .unwrap();
        find_or_create_dict(Lang::Az, &tx, DictKind::Grade, "7Б").unwrap();
        tx.commit().unwrap();

        let renamed = update_dict_core(Lang::Az, &conn, DictKind::Grade, first, "7а").unwrap();
        assert_eq!(renamed.name, "7а");

        let collision =
            update_dict_core(Lang::Az, &conn, DictKind::Grade, first, "7Б").unwrap_err();
        assert!(collision.contains("mövcuddur"), "{collision}");

        let empty = update_dict_core(Lang::Az, &conn, DictKind::Grade, first, "   ").unwrap_err();
        assert!(empty.contains("göstərin"), "{empty}");
    }

    #[test]
    fn delete_respects_links() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        let diagnosis = find_or_create_dict(Lang::Az, &tx, DictKind::Diagnosis, "ОРВИ")
            .unwrap()
            .unwrap();
        let free = find_or_create_dict(Lang::Az, &tx, DictKind::Diagnosis, "Ангина")
            .unwrap()
            .unwrap();
        tx.commit().unwrap();

        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов','иван иванов')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO medications (name, name_norm) VALUES ('Анальгин','анальгин')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO grades (name, name_norm) VALUES ('7А','7а')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO dispensings (student_id, diagnosis_id, issued_at)
             VALUES (1,?1,'2026-12-10T09:15:00')",
            params![diagnosis],
        )
        .unwrap();

        let error = delete_dict_core(Lang::Az, &conn, DictKind::Diagnosis, diagnosis).unwrap_err();
        assert!(error.contains("istifadə olunur"), "{error}");
        delete_dict_core(Lang::Az, &conn, DictKind::Diagnosis, free).unwrap();
        assert_eq!(
            list_dict_rows_core(Lang::Az, &conn, DictKind::Diagnosis)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn rename_applies_to_student_card_links() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        let illness = find_or_create_dict(Lang::Az, &tx, DictKind::Illness, "Qrip")
            .unwrap()
            .unwrap();
        find_or_create_dict(Lang::Az, &tx, DictKind::Illness, "Zökəm").unwrap();
        let allergy = find_or_create_dict(Lang::Az, &tx, DictKind::Allergy, "Toz")
            .unwrap()
            .unwrap();
        tx.commit().unwrap();

        conn.execute(
            "INSERT INTO students (full_name, full_name_norm) VALUES ('Иван Иванов','иван иванов')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO student_illnesses (student_id, illness_id) VALUES (1, ?1)",
            params![illness],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO student_allergies (student_id, allergy_id) VALUES (1, ?1)",
            params![allergy],
        )
        .unwrap();

        update_dict_core(Lang::Az, &conn, DictKind::Illness, illness, "Soyuqdəymə").unwrap();
        update_dict_core(Lang::Az, &conn, DictKind::Allergy, allergy, "Toz tozu").unwrap();

        let illness_name: String = conn
            .query_row(
                "SELECT i.name FROM student_illnesses si JOIN illnesses i ON i.id = si.illness_id WHERE si.student_id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(illness_name, "Soyuqdəymə");
        let allergy_name: String = conn
            .query_row(
                "SELECT a.name FROM student_allergies sa JOIN allergies a ON a.id = sa.allergy_id WHERE sa.student_id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(allergy_name, "Toz tozu");

        let collision =
            update_dict_core(Lang::Az, &conn, DictKind::Illness, illness, "zökəm").unwrap_err();
        assert!(collision.contains("xəstəliklər lüğətində"), "{collision}");
    }

    #[test]
    fn grade_sort_is_natural() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        for name in ["10А", "7Б", "8А", "7А", "Дошкольники"] {
            find_or_create_dict(Lang::Az, &tx, DictKind::Grade, name).unwrap();
        }
        tx.commit().unwrap();

        let names: Vec<String> = list_dict_rows_core(Lang::Az, &conn, DictKind::Grade)
            .unwrap()
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(names, vec!["7А", "7Б", "8А", "10А", "Дошкольники"]);
    }

    #[test]
    fn grade_with_separator_is_recognized() {
        assert!(grade_key("7 а") < grade_key("10-а"));
        assert_eq!(grade_key("10-а").0, 10);
        assert_eq!(grade_key("1 курс").0, i64::MAX);
        assert_eq!(grade_key("дошкольники").0, i64::MAX);
    }

    #[test]
    fn first_aid_keeps_insertion_order() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        for name in ["Покой", "Обработка раны", "Холод"] {
            find_or_create_dict(Lang::Az, &tx, DictKind::FirstAid, name).unwrap();
        }
        tx.commit().unwrap();

        let names: Vec<String> = list_dict_rows_core(Lang::Az, &conn, DictKind::FirstAid)
            .unwrap()
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(names, vec!["Покой", "Обработка раны", "Холод"]);

        let first = list_dict_rows_core(Lang::Az, &conn, DictKind::FirstAid).unwrap()[0].id;
        update_dict_core(Lang::Az, &conn, DictKind::FirstAid, first, "Покой и тепло").unwrap();
        let after: Vec<String> = list_dict_rows_core(Lang::Az, &conn, DictKind::FirstAid)
            .unwrap()
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(after[0], "Покой и тепло");
    }

    #[test]
    fn dictionary_list_follows_azerbaijani_alphabet() {
        let mut conn = open_memory();
        let tx = conn.transaction().unwrap();
        for name in ["Zeytun", "Ənzəli", "Ağdaş", "Bakı"] {
            find_or_create_dict(Lang::Az, &tx, DictKind::Diagnosis, name).unwrap();
        }
        tx.commit().unwrap();
        let names: Vec<String> = list_dict_rows_core(Lang::Az, &conn, DictKind::Diagnosis)
            .unwrap()
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(names, vec!["Ağdaş", "Bakı", "Ənzəli", "Zeytun"]);
    }
}
