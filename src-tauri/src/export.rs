use crate::i18n::{tr, tr1, Key, Lang};
use crate::models::{ExportResult, ReportDateRange};
use crate::report::{journal_for_range, resolve_bounds};
use chrono::NaiveDateTime;
use rusqlite::Connection;
use rust_xlsxwriter::{Format, Formula, Workbook, Worksheet, XlsxError};
use std::io::ErrorKind;

/// Сообщения об ошибке записи читает оператор, поэтому они на языке
/// интерфейса, а не на языке книги.
fn xlsx_message(error: XlsxError, ui_lang: Lang) -> String {
    match &error {
        XlsxError::IoError(io_error) => {
            if io_error.kind() == ErrorKind::PermissionDenied || io_error.raw_os_error() == Some(32)
            {
                tr(ui_lang, Key::XlsxFileBusy).to_string()
            } else {
                tr1(ui_lang, Key::XlsxSaveFailed, io_error)
            }
        }
        other => {
            let text = other.to_string();
            if text.contains("Permission denied")
                || text.contains("os error 32")
                || text.contains("Access is denied")
            {
                tr(ui_lang, Key::XlsxFileBusy).to_string()
            } else {
                tr1(ui_lang, Key::XlsxBuildFailed, text)
            }
        }
    }
}

fn display_issued_at(value: &str) -> String {
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S")
        .map(|date| date.format("%d.%m.%Y %H:%M").to_string())
        .unwrap_or_else(|_| value.to_string())
}

fn apply_widths(worksheet: &mut Worksheet, widths: &[usize], ui_lang: Lang) -> Result<(), String> {
    for (col, width) in widths.iter().enumerate() {
        worksheet
            .set_column_width(col as u16, (*width + 4) as f64)
            .map_err(|e| xlsx_message(e, ui_lang))?;
    }
    Ok(())
}

pub fn journal_headers() -> [&'static str; 10] {
    [
        tr(Lang::Az, Key::ColNumber),
        tr(Lang::Az, Key::ColIssuedAt),
        tr(Lang::Az, Key::ColFullName),
        tr(Lang::Az, Key::ColMedication),
        tr(Lang::Az, Key::ColQuantity),
        tr(Lang::Az, Key::ColGrade),
        tr(Lang::Az, Key::ColTemperature),
        tr(Lang::Az, Key::ColFirstAid),
        tr(Lang::Az, Key::ColDiagnosis),
        tr(Lang::Az, Key::ColSentHome),
    ]
}

/// Итоговая формула считается по колонке количества. После склейки
/// «Фамилия» и «Имя» в «ФИО» количество переехало из `F` в `E`.
fn journal_total_formula(rows: usize) -> String {
    format!("=SUM(E2:E{})", rows + 1)
}

fn write_journal_sheet(
    workbook: &mut Workbook,
    journal: &[crate::models::JournalRow],
    ui_lang: Lang,
) -> Result<(), String> {
    let worksheet = workbook.add_worksheet();
    worksheet
        .set_name(tr(Lang::Az, Key::SheetJournal))
        .map_err(|e| xlsx_message(e, ui_lang))?;
    let headers = journal_headers();
    let header_format = Format::new().set_bold();
    let mut widths: Vec<usize> = headers
        .iter()
        .map(|header| header.chars().count())
        .collect();

    for (col, header) in headers.iter().enumerate() {
        worksheet
            .write_string_with_format(0, col as u16, *header, &header_format)
            .map_err(|e| xlsx_message(e, ui_lang))?;
    }

    for (index, line) in journal.iter().enumerate() {
        let row = (index + 1) as u32;
        let number = index + 1;
        let issued = display_issued_at(&line.issued_at);

        worksheet
            .write_number(row, 0, number as f64)
            .map_err(|e| xlsx_message(e, ui_lang))?;
        worksheet
            .write_string(row, 1, &issued)
            .map_err(|e| xlsx_message(e, ui_lang))?;
        worksheet
            .write_string(row, 2, &line.full_name)
            .map_err(|e| xlsx_message(e, ui_lang))?;
        worksheet
            .write_string(row, 3, &line.medication_name)
            .map_err(|e| xlsx_message(e, ui_lang))?;
        worksheet
            .write_number(row, 4, line.quantity as f64)
            .map_err(|e| xlsx_message(e, ui_lang))?;

        // Новые колонки идут после количества: формула итога остаётся на `E`.
        worksheet
            .write_string(row, 5, &line.grade_name)
            .map_err(|e| xlsx_message(e, ui_lang))?;
        if let Some(temperature) = line.temperature {
            worksheet
                .write_number(row, 6, temperature)
                .map_err(|e| xlsx_message(e, ui_lang))?;
            widths[6] = widths[6].max(format!("{temperature}").chars().count());
        }
        if !line.first_aid.is_empty() {
            worksheet
                .write_string(row, 7, &line.first_aid)
                .map_err(|e| xlsx_message(e, ui_lang))?;
            widths[7] = widths[7].max(line.first_aid.chars().count());
        }
        if let Some(diagnosis) = &line.diagnosis_name {
            worksheet
                .write_string(row, 8, diagnosis)
                .map_err(|e| xlsx_message(e, ui_lang))?;
            widths[8] = widths[8].max(diagnosis.chars().count());
        }
        let sent_home = if line.sent_home {
            tr(Lang::Az, Key::Yes)
        } else {
            tr(Lang::Az, Key::No)
        };
        worksheet
            .write_string(row, 9, sent_home)
            .map_err(|e| xlsx_message(e, ui_lang))?;
        widths[9] = widths[9].max(sent_home.chars().count());

        widths[0] = widths[0].max(number.to_string().chars().count());
        widths[1] = widths[1].max(issued.chars().count());
        widths[2] = widths[2].max(line.full_name.chars().count());
        widths[3] = widths[3].max(line.medication_name.chars().count());
        widths[4] = widths[4].max(line.quantity.to_string().chars().count());
        widths[5] = widths[5].max(line.grade_name.chars().count());
    }

    let total_row = (journal.len() + 1) as u32;
    worksheet
        .write_string(total_row, 3, tr(Lang::Az, Key::Total))
        .map_err(|e| xlsx_message(e, ui_lang))?;
    if journal.is_empty() {
        worksheet
            .write_number(total_row, 4, 0.0)
            .map_err(|e| xlsx_message(e, ui_lang))?;
    } else {
        let formula = journal_total_formula(journal.len());
        worksheet
            .write_formula(total_row, 4, Formula::new(formula))
            .map_err(|e| xlsx_message(e, ui_lang))?;
    }
    widths[3] = widths[3].max(tr(Lang::Az, Key::Total).chars().count());
    widths[4] = widths[4].max(1);

    apply_widths(worksheet, &widths, ui_lang)
}

pub fn export_to_excel_core(
    conn: &Connection,
    ui_lang: Lang,
    range: &ReportDateRange,
    file_path: &str,
) -> Result<ExportResult, String> {
    let bounds = resolve_bounds(ui_lang, range)?;
    let journal = journal_for_range(ui_lang, conn, &bounds)?;

    let mut workbook = Workbook::new();
    write_journal_sheet(&mut workbook, &journal, ui_lang)?;

    workbook
        .save(file_path)
        .map_err(|e| xlsx_message(e, ui_lang))?;

    Ok(ExportResult {
        file_path: file_path.to_string(),
        exported_rows: journal.len() as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;
    use crate::models::{CreateDispensingInput, CreateMedicationLine};
    use crate::queries::create_dispensing_core;
    use std::fs;

    fn seed(conn: &mut Connection) {
        for (full_name, medication, quantity, issued) in [
            ("Иван Иванов", "Анальгин", 2, "2026-12-10T09:15:00"),
            ("Пётр Петров", "Аспирин", 3, "2026-12-11T10:00:00"),
            ("Иван Иванов", "Анальгин", 1, "2026-12-12T11:30:00"),
        ] {
            create_dispensing_core(
                Lang::Az,
                conn,
                &CreateDispensingInput {
                    full_name: full_name.to_string(),
                    medications: vec![CreateMedicationLine {
                        medication_name: medication.to_string(),
                        quantity,
                    }],
                    issued_at: issued.to_string(),
                    grade: "7А".to_string(),
                    ..Default::default()
                },
            )
            .unwrap();
        }
    }

    fn temp_path(label: &str) -> String {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("med_test_{label}_{stamp}.xlsx"))
            .to_string_lossy()
            .to_string()
    }

    #[test]
    fn export_writes_single_journal_sheet() {
        let mut conn = open_memory();
        seed(&mut conn);
        let path = temp_path("full");
        let result =
            export_to_excel_core(&conn, Lang::Az, &ReportDateRange::AllTime, &path).unwrap();
        assert_eq!(result.exported_rows, 3);
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.len() > 1000);
        assert_eq!(&bytes[..2], b"PK");

        let archive = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
        let sheets = archive
            .file_names()
            .filter(|name| name.starts_with("xl/worksheets/sheet"))
            .count();
        assert_eq!(sheets, 1, "книга содержит только лист журнала");
        fs::remove_file(&path).ok();
    }

    #[test]
    fn export_empty_period_stays_valid() {
        let conn = open_memory();
        let path = temp_path("empty");
        let result = export_to_excel_core(&conn, Lang::Az, &ReportDateRange::Today, &path).unwrap();
        assert_eq!(result.exported_rows, 0);
        assert!(fs::metadata(&path).unwrap().len() > 500);
        fs::remove_file(&path).ok();
    }

    #[test]
    fn journal_headers_and_total_formula_are_stable() {
        assert_eq!(journal_headers().len(), 10);
        assert!(journal_headers().contains(&"Ad, soyad"));
        assert!(!journal_headers().contains(&"Фамилия"));
        assert!(!journal_headers().contains(&"Имя"));
        // Новые колонки дописаны справа, поэтому количество осталось на `E`.
        assert_eq!(journal_headers()[4], tr(Lang::Az, Key::ColQuantity));
        assert_eq!(journal_headers()[5], tr(Lang::Az, Key::ColGrade));
        assert_eq!(journal_headers()[9], tr(Lang::Az, Key::ColSentHome));
        assert_eq!(journal_total_formula(3), "=SUM(E2:E4)");
    }



    #[test]
    fn journal_sheet_includes_visit_fields() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Иван Иванов".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Анальгин".to_string(),
                    quantity: 2,
                }],
                issued_at: "2026-12-10T09:15:00".to_string(),
                grade: "7А".to_string(),
                temperature: Some(37.2),
                sent_home: true,
                diagnosis: Some("ОРВИ".to_string()),
                first_aid: vec!["Промывание".to_string()],
                ..Default::default()
            },
        )
        .unwrap();

        let path = temp_path("xlsx-fields");
        export_to_excel_core(&conn, Lang::Az, &ReportDateRange::AllTime, &path).unwrap();
        let cells = sheet_cells(&path, "xl/worksheets/sheet1.xml");

        assert_eq!(
            cells.get("F1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColGrade))
        );
        assert_eq!(
            cells.get("G1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColTemperature))
        );
        assert_eq!(
            cells.get("H1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColFirstAid))
        );
        assert_eq!(
            cells.get("I1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColDiagnosis))
        );
        assert_eq!(
            cells.get("J1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColSentHome))
        );

        assert_eq!(cells.get("F2").map(String::as_str), Some("7А"));
        assert_eq!(cells.get("G2").map(String::as_str), Some("37.2"));
        assert_eq!(cells.get("H2").map(String::as_str), Some("Промывание"));
        assert_eq!(cells.get("I2").map(String::as_str), Some("ОРВИ"));
        assert_eq!(
            cells.get("J2").map(String::as_str),
            Some(tr(Lang::Az, Key::Yes))
        );

        // Без новых значений ячейки остаются пустыми, колонки не смещаются.
        assert_eq!(cells.get("G3"), None);

        fs::remove_file(&path).ok();
    }

    #[test]
    fn export_rejects_invalid_custom_range() {
        let conn = open_memory();
        let range = ReportDateRange::Custom {
            from_date: "2026-12-11".to_string(),
            to_date: "2026-12-01".to_string(),
        };
        let error =
            export_to_excel_core(&conn, Lang::Az, &range, &temp_path("invalid")).unwrap_err();
        assert!(error.contains("sonra ola bilməz"));
    }

    #[cfg(unix)]
    #[test]
    fn export_reports_read_only_file() {
        use std::os::unix::fs::PermissionsExt;

        let path = temp_path("readonly");
        fs::write(&path, b"locked").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();

        let conn = open_memory();
        let error =
            export_to_excel_core(&conn, Lang::Az, &ReportDateRange::AllTime, &path).unwrap_err();
        assert!(
            error.contains("istifadə olunur") || error.contains("əlçatmaz"),
            "{error}"
        );

        fs::remove_file(&path).ok();
    }

    #[test]
    fn visit_with_two_medications_exports_two_rows() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Иван Иванов".to_string(),
                medications: vec![
                    CreateMedicationLine {
                        medication_name: "Анальгин".to_string(),
                        quantity: 2,
                    },
                    CreateMedicationLine {
                        medication_name: "Аспирин".to_string(),
                        quantity: 1,
                    },
                ],
                issued_at: "2026-12-10T09:15:00".to_string(),
                grade: "7А".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let path = temp_path("multi-rows");
        let result =
            export_to_excel_core(&conn, Lang::Az, &ReportDateRange::AllTime, &path).unwrap();
        assert_eq!(result.exported_rows, 2);
        fs::remove_file(&path).ok();
    }

    // ── чтение реального .xlsx: проверяем то, что увидит Excel ──────────
    use quick_xml::events::Event;
    use quick_xml::Reader;
    use std::collections::HashMap;
    use std::io::Read;

    fn shared_strings(xml: &str) -> Vec<String> {
        let mut reader = Reader::from_str(xml);
        let mut out = Vec::new();
        let mut in_text = false;
        let mut current = String::new();
        loop {
            match reader.read_event() {
                Ok(Event::Start(e)) if e.name().as_ref() == "t" => {
                    in_text = true;
                    current.clear();
                }
                Ok(Event::Text(t)) if in_text => {
                    current.push_str(&t.into_inner().to_string());
                }
                Ok(Event::End(e)) if e.name().as_ref() == "t" => {
                    in_text = false;
                    out.push(current.clone());
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
        }
        out
    }

    /// Возвращает ячейки листа по адресам (`A1`, `E2`, ...). Для формул
    /// значение отдаётся как `=SUM(E2:E3)`, для строк — подставленный текст.
    fn sheet_cells(path: &str, sheet: &str) -> HashMap<String, String> {
        let file = std::fs::File::open(path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();

        let mut shared_xml = String::new();
        archive
            .by_name("xl/sharedStrings.xml")
            .unwrap()
            .read_to_string(&mut shared_xml)
            .unwrap();
        let shared = shared_strings(&shared_xml);

        let mut sheet_xml = String::new();
        archive
            .by_name(sheet)
            .unwrap()
            .read_to_string(&mut sheet_xml)
            .unwrap();

        let mut reader = Reader::from_str(&sheet_xml);
        let mut cells = HashMap::new();
        let mut reference = String::new();
        let mut kind = String::new();
        let mut value = String::new();
        let mut formula = String::new();
        let mut in_value = false;
        let mut in_formula = false;

        loop {
            match reader.read_event() {
                Ok(Event::Start(e)) if e.name().as_ref() == "c" => {
                    reference.clear();
                    kind.clear();
                    value.clear();
                    formula.clear();
                    for attribute in e.attributes().flatten() {
                        match attribute.key.as_ref() {
                            "r" => reference = attribute.value.to_string(),
                            "t" => kind = attribute.value.to_string(),
                            _ => {}
                        }
                    }
                }
                Ok(Event::Start(e)) if e.name().as_ref() == "v" => in_value = true,
                Ok(Event::Start(e)) if e.name().as_ref() == "f" => in_formula = true,
                Ok(Event::Text(t)) if in_value => {
                    value.push_str(&t.into_inner().to_string());
                }
                Ok(Event::Text(t)) if in_formula => {
                    formula.push_str(&t.into_inner().to_string());
                }
                Ok(Event::End(e)) if e.name().as_ref() == "v" => in_value = false,
                Ok(Event::End(e)) if e.name().as_ref() == "f" => in_formula = false,
                Ok(Event::End(e)) if e.name().as_ref() == "c" => {
                    let rendered = if !formula.is_empty() {
                        format!("={formula}")
                    } else if kind == "s" {
                        shared
                            .get(value.parse::<usize>().unwrap_or(usize::MAX))
                            .cloned()
                            .unwrap_or_default()
                    } else {
                        value.clone()
                    };
                    cells.insert(reference.clone(), rendered);
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
        }
        cells
    }

    #[test]
    fn journal_sheet_has_one_row_per_medication() {
        let mut conn = open_memory();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Иван Иванов".to_string(),
                medications: vec![
                    CreateMedicationLine {
                        medication_name: "Анальгин".to_string(),
                        quantity: 2,
                    },
                    CreateMedicationLine {
                        medication_name: "Аспирин".to_string(),
                        quantity: 1,
                    },
                ],
                issued_at: "2026-12-10T09:15:00".to_string(),
                grade: "7А".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let path = temp_path("xlsx-rows");
        export_to_excel_core(&conn, Lang::Az, &ReportDateRange::AllTime, &path).unwrap();
        let cells = sheet_cells(&path, "xl/worksheets/sheet1.xml");

        assert_eq!(cells.get("A1").map(String::as_str), Some("№"));
        assert_eq!(
            cells.get("C1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColFullName))
        );
        assert_eq!(
            cells.get("D1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColMedication))
        );
        assert_eq!(
            cells.get("E1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColQuantity))
        );
        assert_eq!(cells.get("C2").map(String::as_str), Some("Иван Иванов"));
        assert_eq!(cells.get("D2").map(String::as_str), Some("Анальгин"));
        assert_eq!(cells.get("E2").map(String::as_str), Some("2"));
        assert_eq!(cells.get("D3").map(String::as_str), Some("Аспирин"));
        assert_eq!(cells.get("E3").map(String::as_str), Some("1"));
        assert_eq!(cells.get("E4").map(String::as_str), Some("=SUM(E2:E3)"));
        assert_eq!(
            cells.get("D4").map(String::as_str),
            Some(tr(Lang::Az, Key::Total))
        );

        fs::remove_file(&path).ok();
    }

    #[test]
    fn sheet_names_fit_excel_limits() {
        for key in [Key::SheetJournal] {
            let name = tr(Lang::Az, key);
            assert!(
                name.chars().count() <= 31,
                "имя листа длиннее 31 символа: {name}"
            );
            assert!(
                !name.chars().any(|c| "[]:*?/\\".contains(c)),
                "в имени листа запрещённый символ: {name}"
            );
        }
    }

    #[test]
    fn book_stays_azerbaijani_when_interface_is_english() {
        let conn = open_memory();
        let path = temp_path("xlsx-ui-en");
        export_to_excel_core(&conn, Lang::En, &ReportDateRange::AllTime, &path).unwrap();
        let cells = sheet_cells(&path, "xl/worksheets/sheet1.xml");

        assert_eq!(
            cells.get("C1").map(String::as_str),
            Some(tr(Lang::Az, Key::ColFullName))
        );
        assert_ne!(
            cells.get("C1").map(String::as_str),
            Some(tr(Lang::En, Key::ColFullName))
        );

        fs::remove_file(&path).ok();
    }
}
