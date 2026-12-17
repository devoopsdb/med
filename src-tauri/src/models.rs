use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CreateMedicationLine {
    pub medication_name: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MedicationLine {
    pub medication_id: i64,
    pub name: String,
    pub quantity: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CreateDispensingInput {
    pub full_name: String,
    pub issued_at: String,
    #[serde(default)]
    pub medications: Vec<CreateMedicationLine>,
    #[serde(default)]
    pub diagnosis: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub grade: String,
    #[serde(default)]
    pub temperature: Option<f64>,
    #[serde(default)]
    pub sent_home: bool,
    #[serde(default)]
    pub first_aid: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DispensingRecord {
    pub id: i64,
    pub student_id: i64,
    pub full_name: String,
    pub issued_at: String,
    pub medications: Vec<MedicationLine>,
    pub total_quantity: i64,
    pub diagnosis_name: Option<String>,
    pub note_name: Option<String>,
    pub grade_name: String,
    pub temperature: Option<f64>,
    pub sent_home: bool,
    pub first_aid: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DispensingFilter {
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub sent_home: Option<bool>,
    #[serde(default)]
    pub student_id: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SaveStudentCardInput {
    pub full_name: String,
    #[serde(default)]
    pub birth_date: Option<String>,
    #[serde(default)]
    pub grade: String,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub illnesses: Vec<String>,
    #[serde(default)]
    pub allergies: Vec<String>,
    #[serde(default)]
    pub vaccinations: Vec<StudentVaccination>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StudentVaccination {
    pub name: String,
    #[serde(default)]
    pub performed_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StudentCard {
    pub student_id: i64,
    pub full_name: String,
    pub birth_date: Option<String>,
    pub grade_name: Option<String>,
    pub comment: Option<String>,
    pub illnesses: Vec<String>,
    pub allergies: Vec<String>,
    pub vaccinations: Vec<StudentVaccination>,
}

#[derive(Debug, Serialize)]
pub struct DispensingListResponse {
    pub items: Vec<DispensingRecord>,
    pub total: i64,
}

#[derive(Debug, Serialize)]
pub struct StudentSummary {
    pub id: i64,
    pub full_name: String,
    pub dispensing_count: i64,
    pub total_quantity: i64,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct MedicationSummary {
    pub id: i64,
    pub name: String,
    pub dispensing_count: i64,
    pub total_quantity: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind")]
pub enum ReportDateRange {
    #[serde(rename = "all_time")]
    AllTime,
    #[serde(rename = "today")]
    Today,
    #[serde(rename = "last_7_days")]
    Last7Days,
    #[serde(rename = "last_30_days")]
    Last30Days,
    #[serde(rename = "custom")]
    Custom { from_date: String, to_date: String },
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Kpi {
    pub total_quantity: i64,
    pub visit_count: i64,
    pub unique_students: i64,
    pub unique_medications: i64,
    pub sent_home_count: i64,
    pub fever_count: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TopMedication {
    pub medication_id: i64,
    pub name: String,
    pub total_quantity: i64,
    pub visit_count: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TopStudent {
    pub student_id: i64,
    pub full_name: String,
    pub total_quantity: i64,
    pub visit_count: i64,
}

/// Срез с двумя метриками сразу: штуками и визитами. Используется там, где
/// осмысленны обе величины — классы и диагнозы.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QuantitySlice {
    pub name: String,
    pub total_quantity: i64,
    pub visit_count: i64,
}

/// Срез с единственной метрикой — визитами. У первой помощи нет
/// количества, поэтому штуки здесь не считаются и не притворяются нулём.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VisitSlice {
    pub name: String,
    pub visit_count: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TemperatureBucket {
    pub key: String,
    pub label: String,
    pub visit_count: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DynamicsPoint {
    pub label: String,
    pub key: String,
    pub total_quantity: i64,
    pub visit_count: i64,
    pub sent_home_count: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WeekdayPoint {
    pub day_label: String,
    pub total_quantity: i64,
    pub visit_count: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HourPoint {
    pub hour_label: String,
    pub total_quantity: i64,
    pub visit_count: i64,
}

/// Списки приходят целиком: обрезка до топ-10 — задача интерфейса, потому что
/// модальное окно показывает полный набор без второго запроса.
#[derive(Debug, Serialize)]
pub struct ReportPayload {
    pub kpi: Kpi,
    pub medications: Vec<TopMedication>,
    pub students: Vec<TopStudent>,
    pub grades: Vec<QuantitySlice>,
    pub diagnoses: Vec<QuantitySlice>,
    pub first_aid: Vec<VisitSlice>,
    pub temperature: Vec<TemperatureBucket>,
    pub dynamics_granularity: String,
    pub dynamics: Vec<DynamicsPoint>,
    pub weekday_activity: Vec<WeekdayPoint>,
    pub hour_activity: Vec<HourPoint>,
}

#[derive(Debug, Serialize)]
pub struct ExportResult {
    pub file_path: String,
    pub exported_rows: i64,
}

/// Плоская строка журнала для экспорта: один визит с несколькими
/// лекарствами разворачивается в несколько строк, чтобы количество
/// осталось числом и итоговая `SUM` считалась по колонке. Поля визита
/// повторяются в каждой строке — иначе они потерялись бы при развороте.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct JournalRow {
    pub issued_at: String,
    pub full_name: String,
    pub medication_name: String,
    pub quantity: i64,
    pub grade_name: String,
    pub temperature: Option<f64>,
    pub first_aid: String,
    pub diagnosis_name: Option<String>,
    pub sent_home: bool,
}

/// Справочники значений с одинаковой моделью хранения. Отдельные таблицы
/// вместо дискриминатора `kind` в одной: так `diagnosis_id` не может
/// указывать на класс, что не выразить одним ограничением без триггера.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DictKind {
    Diagnosis,
    Note,
    Grade,
    FirstAid,
    Illness,
    Allergy,
    Vaccination,
}

impl DictKind {
    pub fn table(self) -> &'static str {
        match self {
            DictKind::Diagnosis => "diagnoses",
            DictKind::Note => "notes",
            DictKind::Grade => "grades",
            DictKind::FirstAid => "first_aid_actions",
            DictKind::Illness => "illnesses",
            DictKind::Allergy => "allergies",
            DictKind::Vaccination => "vaccinations",
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DictionaryRow {
    pub id: i64,
    pub name: String,
    pub usage_count: i64,
    pub created_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_serializes_empty_optionals() {
        let record = DispensingRecord {
            id: 1,
            student_id: 1,
            full_name: "Иван Иванов".to_string(),
            medications: vec![MedicationLine {
                medication_id: 1,
                name: "Анальгин".to_string(),
                quantity: 1,
            }],
            total_quantity: 1,
            issued_at: "2026-12-10T09:15:00".to_string(),
            diagnosis_name: None,
            note_name: None,
            grade_name: "7А".to_string(),
            temperature: None,
            sent_home: false,
            first_aid: Vec::new(),
            created_at: "2026-12-10T09:15:00".to_string(),
            updated_at: "2026-12-10T09:15:00".to_string(),
        };
        let json = serde_json::to_string(&record).unwrap();
        assert!(json.contains("\"temperature\":null"), "{json}");
        assert!(json.contains("\"diagnosis_name\":null"), "{json}");
        assert!(json.contains("\"note_name\":null"), "{json}");
        assert!(json.contains("\"first_aid\":[]"), "{json}");
        assert!(json.contains("\"sent_home\":false"), "{json}");
    }

    #[test]
    fn report_range_accepts_frontend_kinds() {
        let cases = [
            (r#"{"kind":"all_time"}"#, ReportDateRange::AllTime),
            (r#"{"kind":"today"}"#, ReportDateRange::Today),
            (r#"{"kind":"last_7_days"}"#, ReportDateRange::Last7Days),
            (r#"{"kind":"last_30_days"}"#, ReportDateRange::Last30Days),
        ];
        for (json, expected) in cases {
            let actual: ReportDateRange = serde_json::from_str(json).unwrap();
            assert_eq!(
                std::mem::discriminant(&actual),
                std::mem::discriminant(&expected),
                "{json}"
            );
        }
    }

    #[test]
    fn custom_range_deserializes_dates() {
        let range: ReportDateRange = serde_json::from_str(
            r#"{"kind":"custom","from_date":"2026-12-01","to_date":"2026-12-11"}"#,
        )
        .unwrap();
        match range {
            ReportDateRange::Custom { from_date, to_date } => {
                assert_eq!(from_date, "2026-12-01");
                assert_eq!(to_date, "2026-12-11");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }
}
