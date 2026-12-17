use crate::i18n::{tr, tr2, Key, Lang};
use chrono::{Local, NaiveDate, NaiveDateTime};

/// Trim the value and collapse any run of whitespace into a single space.
pub fn normalize_display(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Case-insensitive key used by the `_norm` columns.
///
/// Unicode-aware lowercase handles Cyrillic, but Azerbaijani needs an explicit
/// rule: the four i-graphemes (`İ`, `I`, `ı`, `i`) all fold to `i`. Otherwise
/// `İnci` normalises to `i̇nci` (with a combining dot) and `ILQAR` to `ilqar`
/// instead of matching `İlqar`, so the operator's uppercase input would find
/// nothing. Folding all four together makes search a superset, which is what a
/// suggestion list wants; the trade-off is a theoretical collision between
/// «Ilqar» and «İlqar» as two different students.
pub fn normalize_key(value: &str) -> String {
    let mut key = String::with_capacity(value.len());
    for ch in normalize_display(value).chars() {
        match ch {
            'İ' | 'I' | 'ı' | 'i' => key.push('i'),
            other => key.extend(other.to_lowercase()),
        }
    }
    key
}

/// Azerbaijani alphabet in official order.
const AZ_ALPHABET: [char; 32] = [
    'a', 'b', 'c', 'ç', 'd', 'e', 'ə', 'f', 'g', 'ğ', 'h', 'x', 'ı', 'i', 'j', 'k', 'q', 'l', 'm',
    'n', 'o', 'ö', 'p', 'r', 's', 'ş', 't', 'u', 'ü', 'v', 'y', 'z',
];

/// Sort key for Azerbaijani collation. SQLite compares strings by code point,
/// which puts `ə` (U+0259) after `z` and misplaces `ç`, `ş`, `ğ`, `ö`, `ü`, `ı`.
/// Ranks: 0 — digits, 1 — letters in alphabet order, 2 — everything else by
/// code point, so a mixed dictionary stays deterministic.
pub fn az_sort_key(value: &str) -> Vec<(u8, u16)> {
    normalize_display(value)
        .chars()
        .map(|ch| match ch {
            '0'..='9' => (0, ch as u16 - '0' as u16),
            _ => {
                let lower = ch.to_lowercase().next().unwrap_or(ch);
                match AZ_ALPHABET.iter().position(|letter| *letter == lower) {
                    Some(index) => (1, index as u16),
                    None => (2, lower as u16),
                }
            }
        })
        .collect()
}

/// Сравнение двух значений в азербайджанском порядке. Возвращает `Ordering`,
/// чтобы вызывающий код не собирал ключи руками.
pub fn az_compare(left: &str, right: &str) -> std::cmp::Ordering {
    az_sort_key(left).cmp(&az_sort_key(right))
}

/// Принимает локальный `YYYY-MM-DDTHH:MM:SS`, отвергает несуществующие даты
/// и значения в будущем, возвращает локальное представление без смещения.
/// Контролы даты и времени отдают только этот формат, поэтому разбор
/// человекочитаемых форматов здесь не нужен.
pub fn parse_issued_at(lang: Lang, value: &str) -> Result<String, String> {
    let parsed = NaiveDateTime::parse_from_str(value.trim(), "%Y-%m-%dT%H:%M:%S")
        .map_err(|_| tr(lang, Key::InvalidIssuedAt).to_string())?;

    if parsed > Local::now().naive_local() {
        return Err(tr(lang, Key::FutureIssuedAt).to_string());
    }

    Ok(parsed.format("%Y-%m-%dT%H:%M:%S").to_string())
}

/// Пустая дата допустима; иначе только `YYYY-MM-DD`, существующая календарная
/// дата и не позже сегодняшней.
fn parse_optional_past_date(
    lang: Lang,
    value: Option<&str>,
    invalid_key: Key,
    future_key: Key,
) -> Result<Option<String>, String> {
    let Some(raw) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let parsed = NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map_err(|_| tr(lang, invalid_key).to_string())?;
    if parsed.format("%Y-%m-%d").to_string() != raw {
        return Err(tr(lang, invalid_key).to_string());
    }
    if parsed > Local::now().date_naive() {
        return Err(tr(lang, future_key).to_string());
    }
    Ok(Some(parsed.format("%Y-%m-%d").to_string()))
}

/// Пустая дата рождения допустима; иначе только `YYYY-MM-DD`, существующая
/// календарная дата и не позже сегодняшней.
pub fn validate_birth_date(lang: Lang, value: Option<&str>) -> Result<Option<String>, String> {
    parse_optional_past_date(lang, value, Key::BirthDateInvalid, Key::BirthDateFuture)
}

/// Пустая дата прививки допустима; иначе дата не в будущем.
pub fn validate_vaccination_date(
    lang: Lang,
    value: Option<&str>,
) -> Result<Option<String>, String> {
    parse_optional_past_date(
        lang,
        value,
        Key::VaccinationDateInvalid,
        Key::VaccinationDateFuture,
    )
}

/// Физиологичный диапазон как защита от опечаток (`366` вместо `36.6`),
/// а не медицинское утверждение.
pub const TEMPERATURE_MIN: f64 = 30.0;
pub const TEMPERATURE_MAX: f64 = 45.0;

/// Проверяет температуру по введённому значению и только потом округляет
/// до одного знака: `29.96` отклоняется, `36.66` становится `36.7`.
pub fn validate_temperature(lang: Lang, value: Option<f64>) -> Result<Option<f64>, String> {
    let Some(raw) = value else {
        return Ok(None);
    };
    if !raw.is_finite() {
        return Err(tr(lang, Key::TemperatureNotNumber).to_string());
    }
    if raw < TEMPERATURE_MIN || raw > TEMPERATURE_MAX {
        return Err(tr2(
            lang,
            Key::TemperatureRange,
            format!("{TEMPERATURE_MIN:.1}"),
            format!("{TEMPERATURE_MAX:.1}"),
        ));
    }
    Ok(Some((raw * 10.0).round() / 10.0))
}

pub fn validate_quantity(lang: Lang, quantity: i64) -> Result<(), String> {
    if quantity < 1 {
        return Err(tr(lang, Key::QuantityPositive).to_string());
    }
    Ok(())
}

pub fn validate_student(lang: Lang, full_name: &str) -> Result<(), String> {
    if normalize_display(full_name).is_empty() {
        return Err(tr(lang, Key::StudentNameRequired).to_string());
    }
    Ok(())
}

pub fn validate_medication(lang: Lang, name: &str) -> Result<(), String> {
    if normalize_display(name).is_empty() {
        return Err(tr(lang, Key::MedicationNameRequired).to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_spaces_and_trims() {
        assert_eq!(normalize_display("  Иван   Петрович  "), "Иван Петрович");
        assert_eq!(normalize_display("Анальгин"), "Анальгин");
        assert_eq!(normalize_display("   "), "");
    }

    #[test]
    fn cyrillic_keys_are_case_insensitive() {
        assert_eq!(normalize_key("Анальгин"), normalize_key("анальгин"));
        assert_eq!(normalize_key("Ёлка"), normalize_key("ёлка"));
        assert_eq!(normalize_key("  Иван   Иванов "), "иван иванов");
    }

    #[test]
    fn azerbaijani_i_graphemes_fold_together() {
        assert_eq!(normalize_key("İnci Quliyeva"), "inci quliyeva");
        assert_eq!(normalize_key("inci"), "inci");
        assert_eq!(normalize_key("İNCİ"), "inci");
        assert_eq!(normalize_key("ILQAR"), "ilqar");
        assert_eq!(normalize_key("İlqar"), "ilqar");
        assert_eq!(normalize_key("ılqar"), "ilqar");
    }

    #[test]
    fn azerbaijani_letters_are_lowercased() {
        assert_eq!(normalize_key("Şəbnəm Əliyeva"), "şəbnəm əliyeva");
        assert_eq!(normalize_key("ÇÖL"), "çöl");
    }

    #[test]
    fn azerbaijani_alphabet_puts_schwa_after_e() {
        let mut names = vec!["Zeytun", "Ənzəli", "Ağdaş", "Bakı"];
        names.sort_by(|a, b| az_compare(a, b));
        assert_eq!(names, vec!["Ağdaş", "Bakı", "Ənzəli", "Zeytun"]);
    }

    #[test]
    fn azerbaijani_alphabet_orders_diacritics_in_place() {
        let mut names = vec!["Təbriz", "Şəkər", "Süd", "Çay", "Ceyran"];
        names.sort_by(|a, b| az_compare(a, b));
        assert_eq!(names, vec!["Ceyran", "Çay", "Süd", "Şəkər", "Təbriz"]);
    }

    #[test]
    fn digits_sort_before_letters_and_cyrillic_after() {
        let mut names = vec!["Яблоко", "7А", "Береза", "8А"];
        names.sort_by(|a, b| az_compare(a, b));
        assert_eq!(names[0], "7А");
        assert_eq!(names[1], "8А");
        assert_eq!(names[2], "Береза");
        assert_eq!(names[3], "Яблоко");
    }

    #[test]
    fn rejects_impossible_and_future_dates() {
        assert!(parse_issued_at(Lang::Az, "2026-02-31T10:00:00").is_err());
        assert!(parse_issued_at(Lang::Az, "2999-01-01T10:00:00").is_err());
        assert!(parse_issued_at(Lang::Az, "2026-12-10T25:00:00").is_err());
        assert!(parse_issued_at(Lang::Az, "10.12.2026 09:15").is_err());
    }

    #[test]
    fn accepts_past_dates_and_normalizes_format() {
        assert_eq!(
            parse_issued_at(Lang::Az, "2026-12-10T09:15:00").unwrap(),
            "2026-12-10T09:15:00"
        );
        assert_eq!(
            parse_issued_at(Lang::Az, " 2026-12-10T09:15:00 ").unwrap(),
            "2026-12-10T09:15:00"
        );
    }

    #[test]
    fn temperature_is_optional_and_bounded() {
        assert_eq!(validate_temperature(Lang::Az, None).unwrap(), None);
        assert_eq!(
            validate_temperature(Lang::Az, Some(36.6)).unwrap(),
            Some(36.6)
        );
        assert_eq!(
            validate_temperature(Lang::Az, Some(36.66)).unwrap(),
            Some(36.7)
        );
        assert!(validate_temperature(Lang::Az, Some(0.0)).is_err());
        assert!(validate_temperature(Lang::Az, Some(12.0)).is_err());
        assert!(validate_temperature(Lang::Az, Some(29.96)).is_err());
        assert!(validate_temperature(Lang::Az, Some(45.04)).is_err());
        assert!(validate_temperature(Lang::Az, Some(f64::NAN)).is_err());
        assert!(validate_temperature(Lang::Az, Some(f64::INFINITY)).is_err());
    }

    #[test]
    fn quantity_must_be_positive() {
        assert!(validate_quantity(Lang::Az, 0).is_err());
        assert!(validate_quantity(Lang::Az, -3).is_err());
        assert!(validate_quantity(Lang::Az, 1).is_ok());
    }

    #[test]
    fn empty_names_are_rejected() {
        assert!(validate_student(Lang::Az, "   ").is_err());
        assert!(validate_student(Lang::Az, "Иван Иванов").is_ok());
        assert!(validate_student(Lang::Az, "İnci Quliyeva").is_ok());
        assert!(validate_medication(Lang::Az, "  ").is_err());
    }

    #[test]
    fn birth_date_is_optional_and_normalized() {
        assert_eq!(validate_birth_date(Lang::Az, None).unwrap(), None);
        assert_eq!(validate_birth_date(Lang::Az, Some("   ")).unwrap(), None);
        assert_eq!(
            validate_birth_date(Lang::Az, Some(" 2013-09-01 ")).unwrap(),
            Some("2013-09-01".to_string())
        );
        assert_eq!(
            validate_birth_date(Lang::Az, Some("2012-02-29")).unwrap(),
            Some("2012-02-29".to_string())
        );
    }

    #[test]
    fn birth_date_rejects_invalid_and_future_dates() {
        assert!(validate_birth_date(Lang::Az, Some("2013-02-29")).is_err());
        assert!(validate_birth_date(Lang::Az, Some("2013-13-01")).is_err());
        assert!(validate_birth_date(Lang::Az, Some("01.09.2013")).is_err());
        assert!(validate_birth_date(Lang::Az, Some("2999-01-01")).is_err());

        let today = Local::now().date_naive().format("%Y-%m-%d").to_string();
        assert_eq!(
            validate_birth_date(Lang::Ru, Some(&today)).unwrap(),
            Some(today)
        );
    }

    #[test]
    fn birth_date_errors_follow_the_language() {
        assert_eq!(
            validate_birth_date(Lang::En, Some("01.09.2013")).unwrap_err(),
            "Invalid date of birth"
        );
        assert_eq!(
            validate_birth_date(Lang::Ru, Some("2999-01-01")).unwrap_err(),
            "Дата рождения не может быть в будущем"
        );
    }

    #[test]
    fn vaccination_date_is_optional_and_past_only() {
        assert_eq!(validate_vaccination_date(Lang::Az, None).unwrap(), None);
        assert_eq!(
            validate_vaccination_date(Lang::Az, Some("   ")).unwrap(),
            None
        );
        assert_eq!(
            validate_vaccination_date(Lang::Ru, Some(" 2012-05-10 ")).unwrap(),
            Some("2012-05-10".to_string())
        );
        let today = Local::now().date_naive().format("%Y-%m-%d").to_string();
        assert_eq!(
            validate_vaccination_date(Lang::Ru, Some(&today)).unwrap(),
            Some(today)
        );
    }

    #[test]
    fn vaccination_date_errors_follow_the_language() {
        assert_eq!(
            validate_vaccination_date(Lang::En, Some("31.02.2020")).unwrap_err(),
            "Invalid vaccination date"
        );
        assert_eq!(
            validate_vaccination_date(Lang::Ru, Some("2999-01-01")).unwrap_err(),
            "Дата прививки не может быть в будущем"
        );
    }

    #[test]
    fn validation_messages_follow_the_language() {
        assert_eq!(
            validate_quantity(Lang::En, 0).unwrap_err(),
            "The quantity must be a whole number of at least 1"
        );
        assert_eq!(
            validate_quantity(Lang::Az, 0).unwrap_err(),
            "Miqdar 1-dən kiçik olmayan tam ədəd olmalıdır"
        );
        assert_eq!(
            validate_quantity(Lang::Ru, 0).unwrap_err(),
            "Количество должно быть целым числом от 1"
        );
    }
}
