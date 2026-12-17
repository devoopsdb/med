use crate::dictionaries::grade_key;
use crate::i18n::{tr, tr1, Key, Lang};
use crate::models::*;
use crate::text::{az_compare, normalize_key};
use chrono::{Datelike, Duration, Local, NaiveDate};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct Bounds {
    pub start: Option<String>,
    pub end: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
}

pub const RANGE_WHERE: &str =
    "WHERE (?1 IS NULL OR d.issued_at >= ?1) AND (?2 IS NULL OR d.issued_at <= ?2)";

/// Порог, с которого температура считается повышенной. Живёт одной
/// константой: и KPI, и границы корзин читают её, поэтому две цифры на
/// экране не могут разъехаться.
pub const FEVER_THRESHOLD_C: f64 = 37.0;

/// Нижняя граница нормы: ниже неё температура считается пониженной. Вместе с
/// `FEVER_THRESHOLD_C` задаёт все границы корзин — и в SQL, и в подписях.
pub const TEMP_LOW_C: f64 = 36.0;

/// Фиксированный набор корзин температуры в порядке отображения: интерфейс
/// не собирает их сам и не зависит от того, какие значения встретились.
const TEMPERATURE_BUCKETS: [&str; 6] = ["none", "low", "normal", "subfebrile", "fever", "high"];

/// Подпись корзины на языке интерфейса. Числовые диапазоны одинаковы во всех
/// языках, поэтому переводятся только края шкалы и отсутствие измерения.
fn temperature_label(lang: Lang, key: &str) -> String {
    let range = |from: f64, to: f64| format!("{from:.1}–{to:.1}");
    match key {
        "none" => tr(lang, Key::TemperatureNotMeasured).to_string(),
        "low" => tr(lang, Key::TemperatureBelow).to_string(),
        "high" => tr(lang, Key::TemperatureHigh).to_string(),
        "normal" => range(TEMP_LOW_C, FEVER_THRESHOLD_C - 0.1),
        "subfebrile" => range(FEVER_THRESHOLD_C, FEVER_THRESHOLD_C + 0.9),
        "fever" => range(FEVER_THRESHOLD_C + 1.0, FEVER_THRESHOLD_C + 1.9),
        _ => String::new(),
    }
}

fn parse_iso_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()
}

fn day_bounds(from: NaiveDate, to: NaiveDate) -> Bounds {
    Bounds {
        start: Some(format!("{}T00:00:00", from.format("%Y-%m-%d"))),
        end: Some(format!("{}T23:59:59", to.format("%Y-%m-%d"))),
        start_date: Some(from),
        end_date: Some(to),
    }
}

pub fn resolve_bounds(lang: Lang, range: &ReportDateRange) -> Result<Bounds, String> {
    let today = Local::now().date_naive();
    match range {
        ReportDateRange::AllTime => Ok(Bounds::default()),
        ReportDateRange::Today => Ok(day_bounds(today, today)),
        ReportDateRange::Last7Days => Ok(day_bounds(today - Duration::days(6), today)),
        ReportDateRange::Last30Days => Ok(day_bounds(today - Duration::days(29), today)),
        ReportDateRange::Custom { from_date, to_date } => {
            let from = parse_iso_date(from_date)
                .ok_or_else(|| tr(lang, Key::PeriodStartInvalid).to_string())?;
            let to = parse_iso_date(to_date)
                .ok_or_else(|| tr(lang, Key::PeriodEndInvalid).to_string())?;
            if from > to {
                return Err(tr(lang, Key::PeriodOrderInvalid).to_string());
            }
            Ok(day_bounds(from, to))
        }
    }
}

/// Визиты считаются через `COUNT(DISTINCT d.id)`: джойн с лекарствами даёт
/// столько строк, сколько препаратов в визите, и `COUNT(*)` считал бы строки.
/// `COUNT(DISTINCT CASE …)` по тому же признаку даёт число визитов, не
/// зависящее от кратности.
fn query_kpi(lang: Lang, conn: &Connection, bounds: &Bounds) -> Result<Kpi, String> {
    let sql = format!(
        "SELECT COALESCE(SUM(dm.quantity), 0),
                COUNT(DISTINCT d.id),
                COUNT(DISTINCT d.student_id),
                COUNT(DISTINCT dm.medication_id),
                COUNT(DISTINCT CASE WHEN d.sent_home = 1 THEN d.id END),
                COUNT(DISTINCT CASE WHEN d.temperature >= ?3 THEN d.id END)
         FROM dispensings d
         LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d.id {RANGE_WHERE}"
    );
    conn.query_row(
        &sql,
        params![bounds.start, bounds.end, FEVER_THRESHOLD_C],
        |row| {
            Ok(Kpi {
                total_quantity: row.get(0)?,
                visit_count: row.get(1)?,
                unique_students: row.get(2)?,
                unique_medications: row.get(3)?,
                sent_home_count: row.get(4)?,
                fever_count: row.get(5)?,
            })
        },
    )
    .map_err(|e| tr1(lang, Key::ErrCalcKpi, e))
}

fn query_medications(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<Vec<TopMedication>, String> {
    let sql = format!(
        r#"
        SELECT m.id, m.name, COALESCE(SUM(dm.quantity), 0) AS total_quantity,
               COUNT(DISTINCT dm.dispensing_id) AS cnt
        FROM dispensing_medications dm
        JOIN dispensings d ON d.id = dm.dispensing_id
        JOIN medications m ON m.id = dm.medication_id
        {RANGE_WHERE}
        GROUP BY m.id
        ORDER BY total_quantity DESC, cnt DESC, m.name ASC
        "#
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareMedicationReport, e))?;
    let rows = stmt
        .query_map(params![bounds.start, bounds.end], |row| {
            Ok(TopMedication {
                medication_id: row.get(0)?,
                name: row.get(1)?,
                total_quantity: row.get(2)?,
                visit_count: row.get(3)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrCalcMedicationReport, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcMedicationReport, e))?;
    items.sort_by(|a, b| {
        b.total_quantity
            .cmp(&a.total_quantity)
            .then_with(|| b.visit_count.cmp(&a.visit_count))
            .then_with(|| az_compare(&a.name, &b.name))
    });
    Ok(items)
}

/// Список приходит целиком и по убыванию штук: этот же порядок нужен листу
/// экспорта, а интерфейс сортирует копию под выбранную метрику.
fn query_students(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<Vec<TopStudent>, String> {
    let sql = format!(
        r#"
        SELECT s.id, s.full_name,
               COALESCE(SUM(dm.quantity), 0) AS total_quantity,
               COUNT(DISTINCT d.id) AS cnt
        FROM dispensings d
        LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d.id
        JOIN students s ON s.id = d.student_id
        {RANGE_WHERE}
        GROUP BY s.id
        ORDER BY total_quantity DESC, cnt DESC, s.full_name ASC
        "#
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareStudentReport, e))?;
    let rows = stmt
        .query_map(params![bounds.start, bounds.end], |row| {
            Ok(TopStudent {
                student_id: row.get(0)?,
                full_name: row.get(1)?,
                total_quantity: row.get(2)?,
                visit_count: row.get(3)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrCalcStudentReport, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcStudentReport, e))?;
    items.sort_by(|a, b| {
        b.total_quantity
            .cmp(&a.total_quantity)
            .then_with(|| b.visit_count.cmp(&a.visit_count))
            .then_with(|| az_compare(&a.full_name, &b.full_name))
    });
    Ok(items)
}

fn query_grades(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<Vec<QuantitySlice>, String> {
    let sql = format!(
        r#"
        SELECT gr.name, COALESCE(SUM(dm.quantity), 0) AS total_quantity,
               COUNT(DISTINCT d.id) AS cnt
        FROM dispensings d
        LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d.id
        JOIN students s ON s.id = d.student_id
        JOIN grades gr ON gr.id = s.grade_id
        {RANGE_WHERE}
        GROUP BY gr.id
        ORDER BY cnt DESC, total_quantity DESC, gr.name ASC
        "#
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareGradeReport, e))?;
    let rows = stmt
        .query_map(params![bounds.start, bounds.end], |row| {
            Ok(QuantitySlice {
                name: row.get(0)?,
                total_quantity: row.get(1)?,
                visit_count: row.get(2)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrCalcGradeReport, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcGradeReport, e))?;
    items.sort_by(|a, b| {
        b.visit_count
            .cmp(&a.visit_count)
            .then_with(|| b.total_quantity.cmp(&a.total_quantity))
            .then_with(|| {
                grade_key(&normalize_key(&a.name)).cmp(&grade_key(&normalize_key(&b.name)))
            })
    });
    Ok(items)
}

/// Визиты без диагноза не теряются: `LEFT JOIN` + `COALESCE` дают им
/// собственный срез, иначе сумма по диагнозам не сходилась бы с числом визитов.
fn query_diagnoses(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<Vec<QuantitySlice>, String> {
    let missing = tr(lang, Key::MissingValue);
    let sql = format!(
        r#"
        SELECT COALESCE(dg.name, ?3) AS name,
               COALESCE(SUM(dm.quantity), 0) AS total_quantity,
               COUNT(DISTINCT d.id) AS cnt
        FROM dispensings d
        LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d.id
        LEFT JOIN diagnoses dg ON dg.id = d.diagnosis_id
        {RANGE_WHERE}
        GROUP BY dg.id
        ORDER BY cnt DESC, total_quantity DESC, name ASC
        "#
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareDiagnosisReport, e))?;
    let rows = stmt
        .query_map(params![bounds.start, bounds.end, missing], |row| {
            Ok(QuantitySlice {
                name: row.get(0)?,
                total_quantity: row.get(1)?,
                visit_count: row.get(2)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrCalcDiagnosisReport, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcDiagnosisReport, e))?;
    items.sort_by(|a, b| {
        b.visit_count
            .cmp(&a.visit_count)
            .then_with(|| b.total_quantity.cmp(&a.total_quantity))
            .then_with(|| az_compare(&a.name, &b.name))
    });
    Ok(items)
}

/// Первая помощь — множество без количества, поэтому джойн идёт мимо
/// лекарств: иначе визит с тремя препаратами дал бы три визита помощи.
fn query_first_aid(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<Vec<VisitSlice>, String> {
    let sql = format!(
        r#"
        SELECT fa.name, COUNT(DISTINCT d.id) AS cnt
        FROM dispensing_first_aid dfa
        JOIN dispensings d ON d.id = dfa.dispensing_id
        JOIN first_aid_actions fa ON fa.id = dfa.first_aid_id
        {RANGE_WHERE}
        GROUP BY fa.id
        ORDER BY cnt DESC, fa.name ASC
        "#
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareFirstAidReport, e))?;
    let rows = stmt
        .query_map(params![bounds.start, bounds.end], |row| {
            Ok(VisitSlice {
                name: row.get(0)?,
                visit_count: row.get(1)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrCalcFirstAidReport, e))?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcFirstAidReport, e))?;
    items.sort_by(|a, b| {
        b.visit_count
            .cmp(&a.visit_count)
            .then_with(|| az_compare(&a.name, &b.name))
    });
    Ok(items)
}

/// Корзины берутся из `dispensings` без джойна: корзина — свойство визита,
/// а не строки лекарства. Нулевые корзины возвращаются вместе с остальными.
fn query_temperature_buckets(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<Vec<TemperatureBucket>, String> {
    let sql = format!(
        r#"
        SELECT CASE
                 WHEN d.temperature IS NULL THEN 'none'
                 WHEN d.temperature < ?3 THEN 'low'
                 WHEN d.temperature < ?4 THEN 'normal'
                 WHEN d.temperature < ?4 + 1.0 THEN 'subfebrile'
                 WHEN d.temperature < ?4 + 2.0 THEN 'fever'
                 ELSE 'high'
               END AS bucket,
               COUNT(*) AS cnt
        FROM dispensings d
        {RANGE_WHERE}
        GROUP BY bucket
        "#
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareTemperatureReport, e))?;
    let rows = stmt
        .query_map(
            params![bounds.start, bounds.end, TEMP_LOW_C, FEVER_THRESHOLD_C],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .map_err(|e| tr1(lang, Key::ErrCalcTemperatureReport, e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcTemperatureReport, e))?;

    Ok(TEMPERATURE_BUCKETS
        .iter()
        .map(|key| TemperatureBucket {
            key: (*key).to_string(),
            label: temperature_label(lang, key),
            visit_count: rows
                .iter()
                .find(|(row_key, _)| row_key == key)
                .map(|(_, count)| *count)
                .unwrap_or(0),
        })
        .collect())
}

#[derive(Clone, Copy, Default)]
struct DayTotals {
    quantity: i64,
    visits: i64,
    sent_home: i64,
}

fn query_dynamics(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<(String, Vec<DynamicsPoint>), String> {
    let sql = format!(
        "SELECT substr(d.issued_at, 1, 10) AS day_key,
                COALESCE(SUM(dm.quantity), 0),
                COUNT(DISTINCT d.id),
                COUNT(DISTINCT CASE WHEN d.sent_home = 1 THEN d.id END)
         FROM dispensings d
         LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d.id {RANGE_WHERE}
         GROUP BY day_key"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareDynamics, e))?;
    let day_rows = stmt
        .query_map(params![bounds.start, bounds.end], |row| {
            Ok((
                row.get::<_, String>(0)?,
                DayTotals {
                    quantity: row.get(1)?,
                    visits: row.get(2)?,
                    sent_home: row.get(3)?,
                },
            ))
        })
        .map_err(|e| tr1(lang, Key::ErrCalcDynamics, e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcDynamics, e))?;

    let mut day_map: BTreeMap<String, DayTotals> = BTreeMap::new();
    for (key, totals) in day_rows {
        day_map.insert(key, totals);
    }

    let (start, end) = match (bounds.start_date, bounds.end_date) {
        (Some(start), Some(end)) => (start, end),
        _ => {
            let Some(first) = day_map.keys().next() else {
                return Ok(("day".to_string(), Vec::new()));
            };
            let Some(last) = day_map.keys().next_back() else {
                return Ok(("day".to_string(), Vec::new()));
            };
            let Some(start) = parse_iso_date(first) else {
                return Ok(("day".to_string(), Vec::new()));
            };
            let Some(end) = parse_iso_date(last) else {
                return Ok(("day".to_string(), Vec::new()));
            };
            (start, end)
        }
    };

    let span_days = (end - start).num_days() + 1;
    if span_days <= 62 {
        let mut points = Vec::new();
        let mut cursor = start;
        while cursor <= end {
            let key = cursor.format("%Y-%m-%d").to_string();
            let totals = day_map.get(&key).copied().unwrap_or_default();
            points.push(DynamicsPoint {
                label: cursor.format("%d.%m.%Y").to_string(),
                key,
                total_quantity: totals.quantity,
                visit_count: totals.visits,
                sent_home_count: totals.sent_home,
            });
            cursor += Duration::days(1);
        }
        Ok(("day".to_string(), points))
    } else {
        let mut month_map: BTreeMap<String, DayTotals> = BTreeMap::new();
        for (key, totals) in &day_map {
            if key.len() < 7 {
                continue;
            }
            let entry = month_map.entry(key[..7].to_string()).or_default();
            entry.quantity += totals.quantity;
            entry.visits += totals.visits;
            entry.sent_home += totals.sent_home;
        }

        let mut cursor = NaiveDate::from_ymd_opt(start.year(), start.month(), 1)
            .ok_or_else(|| tr(lang, Key::PeriodStartMalformed).to_string())?;
        let last_month = NaiveDate::from_ymd_opt(end.year(), end.month(), 1)
            .ok_or_else(|| tr(lang, Key::PeriodEndMalformed).to_string())?;
        let mut points = Vec::new();
        while cursor <= last_month {
            let key = cursor.format("%Y-%m").to_string();
            let totals = month_map.get(&key).copied().unwrap_or_default();
            points.push(DynamicsPoint {
                label: cursor.format("%m.%Y").to_string(),
                key,
                total_quantity: totals.quantity,
                visit_count: totals.visits,
                sent_home_count: totals.sent_home,
            });
            cursor = if cursor.month() == 12 {
                NaiveDate::from_ymd_opt(cursor.year() + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(cursor.year(), cursor.month() + 1, 1)
            }
            .ok_or_else(|| tr(lang, Key::PeriodMalformed).to_string())?;
        }
        Ok(("month".to_string(), points))
    }
}

fn query_weekday(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<Vec<WeekdayPoint>, String> {
    let sql = format!(
        "SELECT CAST(strftime('%w', d.issued_at) AS INTEGER) AS weekday,
                COALESCE(SUM(dm.quantity), 0), COUNT(DISTINCT d.id)
         FROM dispensings d
         LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d.id {RANGE_WHERE}
         GROUP BY weekday"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareDayActivity, e))?;
    let rows = stmt
        .query_map(params![bounds.start, bounds.end], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| tr1(lang, Key::ErrCalcDayActivity, e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcDayActivity, e))?;

    let labels = [
        tr(lang, Key::WeekdayMon),
        tr(lang, Key::WeekdayTue),
        tr(lang, Key::WeekdayWed),
        tr(lang, Key::WeekdayThu),
        tr(lang, Key::WeekdayFri),
        tr(lang, Key::WeekdaySat),
        tr(lang, Key::WeekdaySun),
    ];
    let mut totals = [(0i64, 0i64); 7];
    for (weekday, quantity, count) in rows {
        let index = if weekday == 0 {
            6
        } else if (1..=6).contains(&weekday) {
            (weekday - 1) as usize
        } else {
            continue;
        };
        totals[index] = (quantity, count);
    }

    Ok(labels
        .iter()
        .enumerate()
        .map(|(index, label)| WeekdayPoint {
            day_label: (*label).to_string(),
            total_quantity: totals[index].0,
            visit_count: totals[index].1,
        })
        .collect())
}

fn query_hour(lang: Lang, conn: &Connection, bounds: &Bounds) -> Result<Vec<HourPoint>, String> {
    let sql = format!(
        "SELECT strftime('%H', d.issued_at) AS hour_key,
                COALESCE(SUM(dm.quantity), 0), COUNT(DISTINCT d.id)
         FROM dispensings d
         LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d.id {RANGE_WHERE}
         GROUP BY hour_key"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareHourActivity, e))?;
    let rows = stmt
        .query_map(params![bounds.start, bounds.end], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| tr1(lang, Key::ErrCalcHourActivity, e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrCalcHourActivity, e))?;

    let mut totals = [(0i64, 0i64); 24];
    for (hour, quantity, count) in rows {
        if let Ok(index) = hour.parse::<usize>() {
            if index < 24 {
                totals[index] = (quantity, count);
            }
        }
    }

    Ok((0..24)
        .map(|index| HourPoint {
            hour_label: format!("{index:02}"),
            total_quantity: totals[index].0,
            visit_count: totals[index].1,
        })
        .collect())
}

/// Срез, который нужен только странице отчётов: он же промежуточный шаг для
/// `get_report_data_core`. Вынесен отдельно, чтобы полный `ReportPayload` не
/// собирался ради нескольких KPI. Лист книги Excel эти данные не использует —
/// в книге один лист «Siyahı» с журналом выдачи.
#[derive(Debug, Serialize)]
pub struct ReportSummary {
    pub kpi: Kpi,
    pub grades: Vec<QuantitySlice>,
    pub diagnoses: Vec<QuantitySlice>,
    pub first_aid: Vec<VisitSlice>,
    pub temperature: Vec<TemperatureBucket>,
}

pub fn report_summary_core(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<ReportSummary, String> {
    Ok(ReportSummary {
        kpi: query_kpi(lang, conn, bounds)?,
        grades: query_grades(lang, conn, bounds)?,
        diagnoses: query_diagnoses(lang, conn, bounds)?,
        first_aid: query_first_aid(lang, conn, bounds)?,
        temperature: query_temperature_buckets(lang, conn, bounds)?,
    })
}

pub fn get_report_data_core(
    lang: Lang,
    conn: &Connection,
    range: &ReportDateRange,
) -> Result<ReportPayload, String> {
    let bounds = resolve_bounds(lang, range)?;
    let summary = report_summary_core(lang, conn, &bounds)?;
    let (dynamics_granularity, dynamics) = query_dynamics(lang, conn, &bounds)?;

    Ok(ReportPayload {
        kpi: summary.kpi,
        medications: query_medications(lang, conn, &bounds)?,
        students: query_students(lang, conn, &bounds)?,
        grades: summary.grades,
        diagnoses: summary.diagnoses,
        first_aid: summary.first_aid,
        temperature: summary.temperature,
        dynamics_granularity,
        dynamics,
        weekday_activity: query_weekday(lang, conn, &bounds)?,
        hour_activity: query_hour(lang, conn, &bounds)?,
    })
}

/// Поля визита повторяются в каждой строке лекарств: при развороте записи
/// на несколько препаратов они иначе потерялись бы. Первая помощь
/// склеивается подзапросом с сортировкой, чтобы порядок был стабильным.
pub fn journal_for_range(
    lang: Lang,
    conn: &Connection,
    bounds: &Bounds,
) -> Result<Vec<JournalRow>, String> {
    let sql = format!(
        r#"
        SELECT d.issued_at, s.full_name, COALESCE(m.name, '') AS medication_name,
               COALESCE(dm.quantity, 0) AS quantity,
               COALESCE(gr.name, '') AS grade_name, d.temperature, d.sent_home,
               dg.name AS diagnosis_name,
               COALESCE((
                   SELECT group_concat(fa_name, ', ')
                   FROM (
                       SELECT fa.name AS fa_name
                       FROM dispensing_first_aid dfa
                       JOIN first_aid_actions fa ON fa.id = dfa.first_aid_id
                       WHERE dfa.dispensing_id = d.id
                       ORDER BY fa.name
                   )
               ), '') AS first_aid
        FROM dispensings d
        LEFT JOIN dispensing_medications dm ON dm.dispensing_id = d.id
        JOIN students s ON s.id = d.student_id
        LEFT JOIN medications m ON m.id = dm.medication_id
        LEFT JOIN grades gr ON gr.id = s.grade_id
        LEFT JOIN diagnoses dg ON dg.id = d.diagnosis_id
        {RANGE_WHERE}
        ORDER BY d.issued_at DESC, d.created_at DESC, d.id DESC, dm.medication_id
        "#
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| tr1(lang, Key::ErrPrepareExportJournal, e))?;
    let rows = stmt
        .query_map(params![bounds.start, bounds.end], |row| {
            Ok(JournalRow {
                issued_at: row.get(0)?,
                full_name: row.get(1)?,
                medication_name: row.get(2)?,
                quantity: row.get(3)?,
                grade_name: row.get(4)?,
                temperature: row.get(5)?,
                sent_home: row.get::<_, i64>(6)? == 1,
                diagnosis_name: row.get(7)?,
                first_aid: row.get(8)?,
            })
        })
        .map_err(|e| tr1(lang, Key::ErrReadExportJournal, e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| tr1(lang, Key::ErrReadExportJournal, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;
    use crate::queries::create_dispensing_core;

    fn seed(conn: &mut Connection, full_name: &str, medication: &str, quantity: i64, issued: &str) {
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

    fn custom(from: &str, to: &str) -> ReportDateRange {
        ReportDateRange::Custom {
            from_date: from.to_string(),
            to_date: to.to_string(),
        }
    }

    fn bucket<'a>(report: &'a ReportPayload, key: &str) -> &'a TemperatureBucket {
        report
            .temperature
            .iter()
            .find(|item| item.key == key)
            .expect("корзина температуры должна присутствовать всегда")
    }

    #[test]
    fn kpi_counts_visits_people_and_medications() {
        let mut conn = open_memory();
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            4,
            "2026-12-10T09:15:00",
        );
        seed(
            &mut conn,
            "Иван Иванов",
            "Аспирин",
            5,
            "2026-12-10T10:15:00",
        );
        seed(
            &mut conn,
            "Пётр Петров",
            "Анальгин",
            1,
            "2026-12-10T11:15:00",
        );
        seed(
            &mut conn,
            "Пётр Петров",
            "Анальгин",
            100,
            "2026-11-01T11:15:00",
        );

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(
            report.kpi,
            Kpi {
                total_quantity: 10,
                visit_count: 3,
                unique_students: 2,
                unique_medications: 2,
                sent_home_count: 0,
                fever_count: 0,
            }
        );
        assert_eq!(report.medications[0].name, "Анальгин");
        assert_eq!(report.students[0].total_quantity, 9);
        assert_eq!(report.students[0].visit_count, 2);
    }

    #[test]
    fn custom_range_bounds_are_inclusive() {
        let mut conn = open_memory();
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            1,
            "2026-12-09T23:59:59",
        );
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            2,
            "2026-12-10T00:00:00",
        );
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            3,
            "2026-12-11T23:59:59",
        );
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            4,
            "2026-12-12T00:00:00",
        );

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-11")).unwrap();
        assert_eq!(report.kpi.total_quantity, 5);
        assert_eq!(report.kpi.visit_count, 2);
    }

    #[test]
    fn invalid_custom_ranges_are_rejected() {
        let conn = open_memory();
        assert!(
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-11", "2026-12-10")).is_err()
        );
        assert!(
            get_report_data_core(Lang::Az, &conn, &custom("2026-02-31", "2026-03-01")).is_err()
        );
        assert!(get_report_data_core(Lang::Az, &conn, &custom("", "2026-03-01")).is_err());
    }

    #[test]
    fn dynamics_fill_zero_days() {
        let mut conn = open_memory();
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            2,
            "2026-12-10T09:15:00",
        );
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            3,
            "2026-12-12T09:15:00",
        );

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-13")).unwrap();
        assert_eq!(report.dynamics_granularity, "day");
        assert_eq!(report.dynamics.len(), 4);
        assert_eq!(report.dynamics[0].label, "10.12.2026");
        assert_eq!(report.dynamics[0].total_quantity, 2);
        assert_eq!(report.dynamics[1].total_quantity, 0);
        assert_eq!(report.dynamics[2].total_quantity, 3);
        assert_eq!(report.dynamics[3].visit_count, 0);
    }

    #[test]
    fn long_ranges_switch_to_months_with_zero_fill() {
        let mut conn = open_memory();
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            2,
            "2026-09-05T09:15:00",
        );
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            3,
            "2026-11-12T09:15:00",
        );

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-09-01", "2026-12-13")).unwrap();
        assert_eq!(report.dynamics_granularity, "month");
        assert_eq!(report.dynamics.len(), 4);
        assert_eq!(report.dynamics[0].key, "2026-09");
        assert_eq!(report.dynamics[0].label, "09.2026");
        assert_eq!(report.dynamics[0].total_quantity, 2);
        assert_eq!(report.dynamics[1].total_quantity, 0);
        assert_eq!(report.dynamics[2].total_quantity, 3);
        assert_eq!(report.dynamics[3].total_quantity, 0);
    }

    #[test]
    fn all_time_uses_actual_data_span() {
        let mut conn = open_memory();
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            1,
            "2026-01-05T09:15:00",
        );
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            2,
            "2026-12-10T09:15:00",
        );

        let report = get_report_data_core(Lang::Az, &conn, &ReportDateRange::AllTime).unwrap();
        assert_eq!(report.dynamics_granularity, "month");
        assert_eq!(report.dynamics.len(), 12);
        assert_eq!(report.dynamics[0].total_quantity, 1);
        assert_eq!(report.dynamics[11].total_quantity, 2);
    }

    #[test]
    fn weekday_and_hour_activities_are_complete() {
        let mut conn = open_memory();
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            4,
            "2026-12-10T09:15:00",
        );
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            6,
            "2026-12-10T14:30:00",
        );

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(report.weekday_activity.len(), 7);
        assert_eq!(
            report.weekday_activity[0].day_label,
            tr(Lang::Az, Key::WeekdayMon)
        );
        assert_eq!(
            report.weekday_activity[3].day_label,
            tr(Lang::Az, Key::WeekdayThu)
        );
        assert_eq!(report.weekday_activity[3].total_quantity, 10);
        assert_eq!(report.weekday_activity[3].visit_count, 2);
        assert_eq!(report.weekday_activity[6].total_quantity, 0);

        assert_eq!(report.hour_activity.len(), 24);
        assert_eq!(report.hour_activity[9].hour_label, "09");
        assert_eq!(report.hour_activity[9].total_quantity, 4);
        assert_eq!(report.hour_activity[9].visit_count, 1);
        assert_eq!(report.hour_activity[14].total_quantity, 6);
        assert_eq!(report.hour_activity[0].total_quantity, 0);
    }

    #[test]
    fn empty_period_returns_zeros_and_no_lists() {
        let conn = open_memory();
        let report = get_report_data_core(Lang::Az, &conn, &ReportDateRange::AllTime).unwrap();
        assert_eq!(report.kpi, Kpi::default());
        assert!(report.medications.is_empty());
        assert!(report.students.is_empty());
        assert!(report.grades.is_empty());
        assert!(report.diagnoses.is_empty());
        assert!(report.first_aid.is_empty());
        assert!(report.dynamics.is_empty());
        assert_eq!(report.weekday_activity.len(), 7);
        assert_eq!(report.hour_activity.len(), 24);
        assert!(report
            .weekday_activity
            .iter()
            .all(|point| point.total_quantity == 0));

        // Корзины существуют всегда: иначе интерфейс рисовал бы пустой график
        // вместо «не измерялась = 0».
        assert_eq!(report.temperature.len(), TEMPERATURE_BUCKETS.len());
        assert!(report.temperature.iter().all(|item| item.visit_count == 0));
    }

    #[test]
    fn visit_with_two_medications_counts_one_visit() {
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

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(report.kpi.visit_count, 1);
        assert_eq!(report.kpi.total_quantity, 3);
        assert_eq!(report.kpi.unique_medications, 2);
        assert_eq!(report.medications.len(), 2);
        assert_eq!(report.students[0].visit_count, 1);
        assert_eq!(report.grades[0].visit_count, 1);
    }

    /// Визит с несколькими лекарствами не должен задваивать счётные
    /// показатели: `SUM(sent_home)` в джойне дал бы 2 вместо 1.
    #[test]
    fn multi_medication_visit_does_not_double_outcome_counts() {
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
                temperature: Some(38.2),
                sent_home: true,
                ..Default::default()
            },
        )
        .unwrap();

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(report.kpi.visit_count, 1);
        assert_eq!(report.kpi.sent_home_count, 1);
        assert_eq!(report.kpi.fever_count, 1);
        assert_eq!(report.dynamics[0].visit_count, 1);
        assert_eq!(report.dynamics[0].sent_home_count, 1);
        assert_eq!(bucket(&report, "fever").visit_count, 1);
    }

    #[test]
    fn fever_threshold_is_inclusive() {
        let mut conn = open_memory();
        create_dispensing_core(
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
                temperature: Some(37.0),
                ..Default::default()
            },
        )
        .unwrap();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Пётр Петров".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Анальгин".to_string(),
                    quantity: 1,
                }],
                issued_at: "2026-12-10T10:15:00".to_string(),
                grade: "7А".to_string(),
                temperature: Some(36.9),
                ..Default::default()
            },
        )
        .unwrap();

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(report.kpi.fever_count, 1);
        assert_eq!(bucket(&report, "subfebrile").visit_count, 1);
        assert_eq!(bucket(&report, "normal").visit_count, 1);
    }

    #[test]
    fn temperature_buckets_cover_every_visit_once() {
        let mut conn = open_memory();
        for (index, temperature) in [None, Some(35.4), Some(36.6), Some(38.4), Some(39.6)]
            .into_iter()
            .enumerate()
        {
            create_dispensing_core(
                Lang::Az,
                &mut conn,
                &CreateDispensingInput {
                    full_name: format!("Ученик {}", index),
                    medications: vec![CreateMedicationLine {
                        medication_name: "Анальгин".to_string(),
                        quantity: 1,
                    }],
                    issued_at: "2026-12-10T09:15:00".to_string(),
                    grade: "7А".to_string(),
                    temperature,
                    ..Default::default()
                },
            )
            .unwrap();
        }

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(bucket(&report, "none").visit_count, 1);
        assert_eq!(bucket(&report, "low").visit_count, 1);
        assert_eq!(bucket(&report, "normal").visit_count, 1);
        assert_eq!(bucket(&report, "fever").visit_count, 1);
        assert_eq!(bucket(&report, "high").visit_count, 1);
        assert_eq!(bucket(&report, "subfebrile").visit_count, 0);

        let total: i64 = report.temperature.iter().map(|item| item.visit_count).sum();
        assert_eq!(total, report.kpi.visit_count);
    }

    #[test]
    fn grades_and_diagnoses_split_visits() {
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
                diagnosis: Some("ОРВИ".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Пётр Петров".to_string(),
                medications: vec![CreateMedicationLine {
                    medication_name: "Анальгин".to_string(),
                    quantity: 3,
                }],
                issued_at: "2026-12-10T10:15:00".to_string(),
                grade: "8А".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(report.grades.len(), 2);
        assert_eq!(report.grades[0].visit_count, 1);
        assert_eq!(
            report
                .grades
                .iter()
                .map(|item| item.total_quantity)
                .sum::<i64>(),
            5
        );

        assert_eq!(report.diagnoses.len(), 2);
        assert!(report
            .diagnoses
            .iter()
            .any(|item| item.name == "ОРВИ" && item.visit_count == 1));
        assert!(report
            .diagnoses
            .iter()
            .any(|item| item.name == tr(Lang::Az, Key::MissingValue) && item.visit_count == 1));
    }

    #[test]
    fn first_aid_counts_visits_per_action() {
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
                first_aid: vec!["Промывание".to_string(), "Перевязка".to_string()],
                ..Default::default()
            },
        )
        .unwrap();

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(report.first_aid.len(), 2);
        // Визит один, поэтому каждое действие получило ровно один визит,
        // несмотря на два лекарства в записи.
        assert!(report.first_aid.iter().all(|item| item.visit_count == 1));
    }

    #[test]
    fn lists_are_not_truncated_to_ten() {
        let mut conn = open_memory();
        for index in 0..15 {
            seed(
                &mut conn,
                &format!("Ученик {index:02}"),
                &format!("Лекарство {index:02}"),
                index + 1,
                "2026-12-10T09:15:00",
            );
        }

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();
        assert_eq!(report.students.len(), 15);
        assert_eq!(report.medications.len(), 15);
        assert_eq!(report.students[0].total_quantity, 15);
    }

    /// Визит без лекарств — это обычный визит: помощь оказана, препарат не
    /// понадобился. Он обязан попадать во все срезы отчёта, иначе KPI,
    /// динамика и разбивка по классам разойдутся с графиком первой помощи.
    #[test]
    fn visit_without_medications_counts_in_every_section() {
        let mut conn = open_memory();
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            2,
            "2026-12-10T09:15:00",
        );
        create_dispensing_core(
            Lang::Az,
            &mut conn,
            &CreateDispensingInput {
                full_name: "Пётр Петров".to_string(),
                medications: Vec::new(),
                issued_at: "2026-12-10T11:40:00".to_string(),
                grade: "7А".to_string(),
                diagnosis: Some("Носовое кровотечение".to_string()),
                first_aid: vec!["Тампон".to_string()],
                ..Default::default()
            },
        )
        .unwrap();

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();

        assert_eq!(
            report.kpi.visit_count, 2,
            "KPI должен видеть визит без лекарств"
        );
        assert_eq!(report.kpi.unique_students, 2);
        assert_eq!(report.kpi.unique_medications, 1);
        assert_eq!(
            report.kpi.total_quantity, 2,
            "единицы считаются только по выданному"
        );

        assert_eq!(report.dynamics_granularity, "day");
        assert_eq!(report.dynamics.len(), 1);
        assert_eq!(report.dynamics[0].key, "2026-12-10");
        assert_eq!(report.dynamics[0].visit_count, 2);
        assert_eq!(report.dynamics[0].total_quantity, 2);
        assert_eq!(report.dynamics[0].sent_home_count, 0);

        let weekday: i64 = report
            .weekday_activity
            .iter()
            .map(|point| point.visit_count)
            .sum();
        assert_eq!(weekday, 2, "активность по будням должна видеть оба визита");
        let hours: i64 = report
            .hour_activity
            .iter()
            .map(|point| point.visit_count)
            .sum();
        assert_eq!(hours, 2, "активность по часам должна видеть оба визита");

        assert_eq!(report.grades.len(), 1);
        assert_eq!(
            report.grades[0].visit_count, 2,
            "класс один — оба визита в нём"
        );
        assert_eq!(report.grades[0].total_quantity, 2);

        assert_eq!(
            report.students.len(),
            2,
            "второй ученик без лекарств не теряется"
        );
        let petrov = report
            .students
            .iter()
            .find(|item| item.full_name == "Пётр Петров")
            .expect("ученик без лекарств должен быть в списке");
        assert_eq!(petrov.visit_count, 1);
        assert_eq!(petrov.total_quantity, 0);

        let diagnoses: i64 = report.diagnoses.iter().map(|item| item.visit_count).sum();
        assert_eq!(diagnoses, 2, "диагноз визита без лекарств должен считаться");

        assert_eq!(report.first_aid.len(), 1);
        assert_eq!(report.first_aid[0].visit_count, 1);
        assert_eq!(
            bucket(&report, "none").visit_count,
            2,
            "температура не мерилась"
        );
    }

    /// Подписи корзин собираются из `TEMP_LOW_C` и `FEVER_THRESHOLD_C`:
    /// правка константы меняет и границы в SQL, и текст в интерфейсе.
    #[test]
    fn temperature_labels_follow_thresholds() {
        let mut conn = open_memory();
        seed(
            &mut conn,
            "Иван Иванов",
            "Анальгин",
            1,
            "2026-12-10T09:15:00",
        );

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();

        assert_eq!(bucket(&report, "normal").label, "36.0–36.9");
        assert_eq!(bucket(&report, "subfebrile").label, "37.0–37.9");
        assert_eq!(bucket(&report, "fever").label, "38.0–38.9");
    }

    /// При равенстве метрик порядок задаёт не код символа: `Ş` идёт раньше `Z`
    /// в азербайджанском алфавите, а `8А` — раньше `10А` как число.
    #[test]
    fn ordering_tie_break_follows_az_alphabet_and_grade_order() {
        let mut conn = open_memory();
        for (full_name, grade, issued) in [
            ("Zaur", "10А", "2026-12-10T09:15:00"),
            ("Şərəf", "8А", "2026-12-10T10:15:00"),
        ] {
            create_dispensing_core(
                Lang::Az,
                &mut conn,
                &CreateDispensingInput {
                    full_name: full_name.to_string(),
                    medications: vec![CreateMedicationLine {
                        medication_name: "Анальгин".to_string(),
                        quantity: 1,
                    }],
                    issued_at: issued.to_string(),
                    grade: grade.to_string(),
                    ..Default::default()
                },
            )
            .unwrap();
        }

        let report =
            get_report_data_core(Lang::Az, &conn, &custom("2026-12-10", "2026-12-10")).unwrap();

        let students: Vec<&str> = report
            .students
            .iter()
            .map(|item| item.full_name.as_str())
            .collect();
        assert_eq!(
            students,
            vec!["Şərəf", "Zaur"],
            "равные метрики разводит азербайджанский алфавит, а не код символа"
        );

        let grades: Vec<&str> = report
            .grades
            .iter()
            .map(|item| item.name.as_str())
            .collect();
        assert_eq!(
            grades,
            vec!["8А", "10А"],
            "равные метрики разводит число класса, а не строка"
        );
    }
}
