//! Деньги хранятся в копейках (i64), процент вознаграждения – в сотых долях процента.

use crate::error::{invalid, Result};

/// Верхняя граница цены изделия: 10 000 000,00 руб.
pub const MAX_PRICE_KOP: i64 = 1_000_000_000;

/// Разбор десятичного числа «1 234,56» в целое с заданным числом знаков после запятой.
fn parse_fixed(text: &str, scale: u32, what: &str) -> Result<i64> {
    let s: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{a0}')
        .collect();
    if s.is_empty() {
        return invalid(format!("Введите {what}"));
    }
    let s = s.replace(',', ".");
    let neg = s.starts_with('-');
    let body = s.trim_start_matches(['-', '+']);
    let (int_part, frac_part) = match body.split_once('.') {
        Some((a, b)) => (a, b),
        None => (body, ""),
    };
    if int_part.is_empty() && frac_part.is_empty()
        || !int_part.chars().all(|c| c.is_ascii_digit())
        || !frac_part.chars().all(|c| c.is_ascii_digit())
        || body.matches('.').count() > 1
    {
        return invalid(format!("Введите число: {what}"));
    }
    if frac_part.len() > scale as usize {
        return invalid(format!("Не более {scale} знаков после запятой: {what}"));
    }
    if int_part.len() > 12 {
        return invalid(format!("Слишком большое значение: {what}"));
    }
    let mut frac = frac_part.to_string();
    while frac.len() < scale as usize {
        frac.push('0');
    }
    let int_v: i64 = if int_part.is_empty() {
        0
    } else {
        int_part.parse().unwrap()
    };
    let frac_v: i64 = if frac.is_empty() {
        0
    } else {
        frac.parse().unwrap()
    };
    let v = int_v * 10_i64.pow(scale) + frac_v;
    Ok(if neg { -v } else { v })
}

/// Цена или сумма в рублях -> копейки. Значение должно быть больше нуля.
pub fn parse_rub(text: &str) -> Result<i64> {
    let v = parse_fixed(text, 2, "сумму")?;
    if v <= 0 {
        return invalid("Сумма должна быть больше нуля");
    }
    Ok(v)
}

/// Цена изделия: больше нуля и не больше 10 000 000,00 руб. (ТН-2)
pub fn parse_price(text: &str) -> Result<i64> {
    let v = parse_fixed(text, 2, "цену")?;
    if v <= 0 {
        return invalid("Цена должна быть больше нуля");
    }
    if v > MAX_PRICE_KOP {
        return invalid("Цена не может быть больше 10 000 000,00 руб.");
    }
    Ok(v)
}

/// Процент вознаграждения 0..100 с точностью до сотых -> сотые доли процента (ТН-1)
pub fn parse_percent(text: &str) -> Result<i64> {
    let v = parse_fixed(text, 2, "процент")?;
    if !(0..=10_000).contains(&v) {
        return invalid("Процент должен быть от 0 до 100");
    }
    Ok(v)
}

/// Масса в граммах с точностью до миллиграмма -> миллиграммы
pub fn parse_grams(text: &str) -> Result<i64> {
    let v = parse_fixed(text, 3, "массу")?;
    if v <= 0 {
        return invalid("Масса должна быть больше нуля");
    }
    Ok(v)
}

/// Миллиграммы -> масса в граммах для поля ввода: 5200 -> «5,2»
pub fn format_grams(mg: i64) -> String {
    let t = format!("{}.{:03}", mg / 1000, mg % 1000);
    t.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

/// Вознаграждение магазина, формула (1): В = Ц * кол * p / 100.
/// Округление до копейки, половина копейки округляется вверх.
pub fn commission(price_kop: i64, qty: i64, bp: i64) -> i64 {
    let total = price_kop as i128 * qty as i128 * bp as i128;
    ((total + 5_000) / 10_000) as i64
}

/// Сумма мастеру, формула (2): К = Ц * кол - В
pub fn master_amount(price_kop: i64, qty: i64, bp: i64) -> i64 {
    price_kop * qty - commission(price_kop, qty, bp)
}

/// 123456 -> "1 234,56"
pub fn format_rub(kop: i64) -> String {
    let neg = kop < 0;
    let kop = kop.abs();
    let rub = (kop / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in rub.chars().enumerate() {
        if i > 0 && (rub.len() - i).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(ch);
    }
    format!("{}{},{:02}", if neg { "-" } else { "" }, grouped, kop % 100)
}

pub fn format_percent(bp: i64) -> String {
    if bp % 100 == 0 {
        (bp / 100).to_string()
    } else {
        format!("{},{:02}", bp / 100, bp % 100)
            .trim_end_matches('0')
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ТН-1: процент вознаграждения
    #[test]
    fn tn1_percent() {
        assert!(parse_percent("-1").is_err());
        assert_eq!(parse_percent("0").unwrap(), 0);
        assert_eq!(parse_percent("25").unwrap(), 2500);
        assert_eq!(parse_percent("12,5").unwrap(), 1250);
        assert_eq!(parse_percent("100").unwrap(), 10_000);
        assert!(parse_percent("100,01").is_err());
        assert!(parse_percent("12,555").is_err());
        assert!(parse_percent("").is_err());
        assert!(parse_percent("abc").is_err());
    }

    // ТН-2: цена изделия
    #[test]
    fn tn2_price() {
        assert!(parse_price("0").is_err());
        assert_eq!(parse_price("0,01").unwrap(), 1);
        assert_eq!(parse_price("4 750").unwrap(), 475_000);
        assert_eq!(parse_price("10 000 000").unwrap(), MAX_PRICE_KOP);
        assert!(parse_price("10 000 000,01").is_err());
        assert!(parse_price("-100").is_err());
        assert!(parse_price("99,999").is_err());
    }

    // ТН-3: расчет по формулам (1) и (2)
    #[test]
    fn tn3_commission() {
        let cases = [
            (320_000, 1, 2500, 80_000, 240_000),
            (18_000, 2, 3000, 10_800, 25_200),
            (9_999, 1, 1500, 1_500, 8_499),
            (1_001, 1, 1250, 125, 876),
            (1, 1, 5000, 1, 0),
            (100_000, 1, 0, 0, 100_000),
            (100_000, 1, 10_000, 100_000, 0),
        ];
        for (price, qty, bp, c, m) in cases {
            assert_eq!(commission(price, qty, bp), c, "В для {price} x{qty} {bp}");
            assert_eq!(
                master_amount(price, qty, bp),
                m,
                "К для {price} x{qty} {bp}"
            );
        }
    }

    #[test]
    fn grams_and_format() {
        assert_eq!(parse_grams("6,8").unwrap(), 6_800);
        assert_eq!(parse_grams("0,001").unwrap(), 1);
        assert!(parse_grams("0").is_err());
        assert_eq!(format_rub(645_200), "6 452,00");
        assert_eq!(format_rub(5), "0,05");
        assert_eq!(format_rub(100_000_000), "1 000 000,00");
        assert_eq!(format_percent(2500), "25");
        assert_eq!(format_percent(1250), "12,5");
        assert_eq!(format_grams(5_200), "5,2");
        assert_eq!(format_grams(1), "0,001");
        assert_eq!(format_grams(7_000), "7");
    }
}
