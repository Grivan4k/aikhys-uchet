use crate::error::{invalid, Result};

/// Обязательная строка с ограничением длины. Возвращает обрезанное значение.
pub fn required(value: &str, field: &str, max: usize) -> Result<String> {
    let v = value.trim();
    if v.is_empty() {
        return invalid(format!("Заполните поле «{field}»"));
    }
    if v.chars().count() > max {
        return invalid(format!("Поле «{field}»: не более {max} символов"));
    }
    Ok(v.to_string())
}

pub fn optional(value: Option<&str>, field: &str, max: usize) -> Result<Option<String>> {
    match value.map(str::trim) {
        None | Some("") => Ok(None),
        Some(v) => required(v, field, max).map(Some),
    }
}

/// ИНН физического лица: пусто или 12 цифр (ТН-6)
pub fn inn(value: Option<&str>) -> Result<Option<String>> {
    match value.map(str::trim) {
        None | Some("") => Ok(None),
        Some(v) if v.len() == 12 && v.chars().all(|c| c.is_ascii_digit()) => {
            Ok(Some(v.to_string()))
        }
        Some(_) => invalid("ИНН физического лица состоит из 12 цифр"),
    }
}

/// УИН ГИИС ДМДК: цифры и латинские буквы, от 1 до 32 символов (ТН-5)
pub fn uin(value: Option<&str>) -> Result<Option<String>> {
    match value.map(str::trim) {
        None | Some("") => Ok(None),
        Some(v) if !v.chars().all(|c| c.is_ascii_alphanumeric()) => {
            invalid("УИН содержит недопустимые символы")
        }
        Some(v) if v.len() > 32 => invalid("УИН не может быть длиннее 32 символов"),
        Some(v) => Ok(Some(v.to_string())),
    }
}

/// Проба драгоценного металла: 100..999 (ТН-5)
pub fn fineness(v: i64) -> Result<i64> {
    if (100..=999).contains(&v) {
        Ok(v)
    } else {
        invalid("Проба должна быть от 100 до 999")
    }
}

pub fn quantity(v: i64) -> Result<i64> {
    if v > 0 {
        Ok(v)
    } else {
        invalid("Количество должно быть больше нуля")
    }
}

/// Пароль не короче 8 символов (ТН-9)
pub fn password(v: &str) -> Result<()> {
    if v.chars().count() < 8 {
        return invalid("Пароль не короче 8 символов");
    }
    Ok(())
}

/// Дата в формате ГГГГ-ММ-ДД
pub fn date(v: &str) -> Result<String> {
    let ok = v.len() == 10
        && v.as_bytes()[4] == b'-'
        && v.as_bytes()[7] == b'-'
        && v.chars()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !ok {
        return invalid("Неверная дата");
    }
    let m: u32 = v[5..7].parse().unwrap();
    let d: u32 = v[8..10].parse().unwrap();
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return invalid("Неверная дата");
    }
    Ok(v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tn6_inn() {
        assert_eq!(inn(None).unwrap(), None);
        assert_eq!(inn(Some("")).unwrap(), None);
        assert!(inn(Some("190100000000")).unwrap().is_some());
        assert!(inn(Some("19010000000")).is_err());
        assert!(inn(Some("1901000000001")).is_err());
        assert!(inn(Some("19010000000a")).is_err());
    }

    #[test]
    fn tn5_uin_and_fineness() {
        assert_eq!(uin(Some("")).unwrap(), None);
        assert!(uin(Some("A1B2C3")).unwrap().is_some());
        assert!(uin(Some(&"1".repeat(32))).is_ok());
        assert!(uin(Some(&"1".repeat(33))).is_err());
        assert!(uin(Some("12 34")).is_err());
        assert!(uin(Some("12АБ")).is_err());
        assert!(fineness(99).is_err());
        assert!(fineness(100).is_ok());
        assert!(fineness(999).is_ok());
        assert!(fineness(1000).is_err());
    }

    #[test]
    fn tn9_password_and_misc() {
        assert!(password("1234567").is_err());
        assert!(password("12345678").is_ok());
        assert!(required("  ", "Фамилия", 50).is_err());
        assert!(required(&"я".repeat(51), "Фамилия", 50).is_err());
        assert!(date("2026-12-21").is_ok());
        assert!(date("21.12.2026").is_err());
        assert!(date("2026-13-01").is_err());
    }
}
