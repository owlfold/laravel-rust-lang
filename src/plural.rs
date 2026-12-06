//! Laravel's `MessageSelector`: which form of a `|`-separated line fits a number.

use std::sync::LazyLock;

/// `MessageSelector::choose()`: an explicit `{n}` or `[from,to]` segment first; otherwise the
/// form the locale's plural rule picks; a form the line does not have falls back to the first.
///
/// ```
/// use owlfold_laravel_lang::plural::choose;
///
/// assert_eq!(choose("apple|apples", 1, "en"), "apple");
/// assert_eq!(choose("{0} none|[1,9] some|[10,*] many", 12, "en"), "many");
/// assert_eq!(choose("файл|файла|файлов", 22, "ru"), "файла");
/// ```
pub fn choose(line: &str, number: i64, locale: &str) -> String {
    static CONDITION: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?s)^[\t\n\x0B\x0C\r ]*[\{\[][\t\n\x0B\x0C\r ]*([-?0-9|*,.]*)[\t\n\x0B\x0C\r ]*[\}\]](.*)",
        )
        .expect("a valid regex")
    });

    let segments: Vec<&str> = line.split('|').collect();
    for part in &segments {
        if let Some(found) = CONDITION.captures(part)
            && let Some(value) = matches_condition(&found[1], &found[2], number)
        {
            return php_trim(value).to_owned();
        }
    }

    let stripped: Vec<&str> = segments
        .iter()
        .map(|part| {
            CONDITION
                .captures(part)
                .and_then(|found| found.get(2))
                .map_or(*part, |m| m.as_str())
        })
        .collect();
    let index = plural_index(locale, number);
    if stripped.len() == 1 || index >= stripped.len() {
        return stripped[0].to_owned();
    }
    stripped[index].to_owned()
}

/// `MessageSelector::extractFromString()` for one segment: `{n}`, `[from,to]`, `[*,to]`,
/// `[from,*]`.
#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
fn matches_condition<'a>(condition: &str, value: &'a str, number: i64) -> Option<&'a str> {
    let n = number as f64;
    if let Some((from, to)) = condition.split_once(',') {
        let from_n = from.parse::<f64>().ok();
        let to_n = to.parse::<f64>().ok();
        if to == "*" && from_n.is_some_and(|f| n >= f) {
            return Some(value);
        }
        if from == "*" && to_n.is_some_and(|t| n <= t) {
            return Some(value);
        }
        if let (Some(f), Some(t)) = (from_n, to_n)
            && n >= f
            && n <= t
        {
            return Some(value);
        }
    }
    // `$condition == $number`: a numeric string equal to the number.
    condition
        .parse::<f64>()
        .ok()
        .filter(|c| *c == n)
        .map(|_| value)
}

/// PHP's `trim()`.
fn php_trim(text: &str) -> &str {
    text.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}

/// `MessageSelector::getPluralIndex()`: the index of the plural form for a number, by the same
/// rules and the same locale codes as Laravel (`en`, `en_US`, `pt_BR`, …). An unknown locale
/// has one form (index 0), as in Laravel.
pub fn plural_index(locale: &str, number: i64) -> usize {
    let n = number.unsigned_abs();
    let n10 = n % 10;
    let n100 = n % 100;
    match family(locale) {
        Family::One => 0,
        Family::OneOther => usize::from(n != 1),
        Family::ZeroOneOther => usize::from(n > 1),
        Family::Slavic => {
            if n10 == 1 && n100 != 11 {
                0
            } else if (2..=4).contains(&n10) && !(10..20).contains(&n100) {
                1
            } else {
                2
            }
        }
        Family::CzechSlovak => match n {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        },
        Family::Irish => match n {
            1 => 0,
            2 => 1,
            _ => 2,
        },
        Family::Lithuanian => {
            if n10 == 1 && n100 != 11 {
                0
            } else if n10 >= 2 && !(10..20).contains(&n100) {
                1
            } else {
                2
            }
        }
        Family::Slovenian => match n100 {
            1 => 0,
            2 => 1,
            3 | 4 => 2,
            _ => 3,
        },
        Family::Macedonian => usize::from(n10 != 1),
        Family::Maltese => {
            if n == 1 {
                0
            } else if n == 0 || (2..=10).contains(&n100) {
                1
            } else if (11..=19).contains(&n100) {
                2
            } else {
                3
            }
        }
        Family::Latvian => {
            if n == 0 {
                0
            } else if n10 == 1 && n100 != 11 {
                1
            } else {
                2
            }
        }
        Family::Polish => {
            if n == 1 {
                0
            } else if (2..=4).contains(&n10) && !(12..=14).contains(&n100) {
                1
            } else {
                2
            }
        }
        Family::Welsh => match n {
            1 => 0,
            2 => 1,
            8 | 11 => 2,
            _ => 3,
        },
        Family::Romanian => {
            if n == 1 {
                0
            } else if n == 0 || (1..20).contains(&n100) {
                1
            } else {
                2
            }
        }
        Family::Arabic => match n {
            0 => 0,
            1 => 1,
            2 => 2,
            _ if (3..=10).contains(&n100) => 3,
            _ if (11..=99).contains(&n100) => 4,
            _ => 5,
        },
    }
}

#[derive(Clone, Copy)]
enum Family {
    One,
    OneOther,
    ZeroOneOther,
    Slavic,
    CzechSlovak,
    Irish,
    Lithuanian,
    Slovenian,
    Macedonian,
    Maltese,
    Latvian,
    Polish,
    Welsh,
    Romanian,
    Arabic,
}

/// The locale codes of each rule, exactly as in Laravel's `getPluralIndex()`.
fn family(locale: &str) -> Family {
    const ONE: &[&str] = &[
        "az", "az_AZ", "bo", "bo_CN", "bo_IN", "dz", "dz_BT", "id", "id_ID", "ja", "ja_JP", "jv",
        "ka", "ka_GE", "km", "km_KH", "kn", "kn_IN", "ko", "ko_KR", "ms", "ms_MY", "th", "th_TH",
        "tr", "tr_CY", "tr_TR", "vi", "vi_VN", "zh", "zh_CN", "zh_HK", "zh_SG", "zh_TW",
    ];
    const ONE_OTHER: &[&str] = &[
        "af", "af_ZA", "bn", "bn_BD", "bn_IN", "bg", "bg_BG", "ca", "ca_AD", "ca_ES", "ca_FR",
        "ca_IT", "da", "da_DK", "de", "de_AT", "de_BE", "de_CH", "de_DE", "de_LI", "de_LU", "el",
        "el_CY", "el_GR", "en", "en_AG", "en_AU", "en_BW", "en_CA", "en_DK", "en_GB", "en_HK",
        "en_IE", "en_IN", "en_NG", "en_NZ", "en_PH", "en_SG", "en_US", "en_ZA", "en_ZM", "en_ZW",
        "eo", "eo_US", "es", "es_AR", "es_BO", "es_CL", "es_CO", "es_CR", "es_CU", "es_DO",
        "es_EC", "es_ES", "es_GT", "es_HN", "es_MX", "es_NI", "es_PA", "es_PE", "es_PR", "es_PY",
        "es_SV", "es_US", "es_UY", "es_VE", "et", "et_EE", "eu", "eu_ES", "eu_FR", "fa", "fa_IR",
        "fi", "fi_FI", "fo", "fo_FO", "fur", "fur_IT", "fy", "fy_DE", "fy_NL", "gl", "gl_ES", "gu",
        "gu_IN", "ha", "ha_NG", "he", "he_IL", "hu", "hu_HU", "is", "is_IS", "it", "it_CH",
        "it_IT", "ku", "ku_TR", "lb", "lb_LU", "ml", "ml_IN", "mn", "mn_MN", "mr", "mr_IN", "nah",
        "nb", "nb_NO", "ne", "ne_NP", "nl", "nl_AW", "nl_BE", "nl_NL", "nn", "nn_NO", "no", "om",
        "om_ET", "om_KE", "or", "or_IN", "pa", "pa_IN", "pa_PK", "pap", "pap_AN", "pap_AW",
        "pap_CW", "ps", "ps_AF", "pt", "pt_BR", "pt_PT", "so", "so_DJ", "so_ET", "so_KE", "so_SO",
        "sq", "sq_AL", "sq_MK", "sv", "sv_FI", "sv_SE", "sw", "sw_KE", "sw_TZ", "ta", "ta_IN",
        "ta_LK", "te", "te_IN", "tk", "tk_TM", "ur", "ur_IN", "ur_PK", "zu", "zu_ZA",
    ];
    const ZERO_ONE_OTHER: &[&str] = &[
        "am", "am_ET", "bh", "fil", "fil_PH", "fr", "fr_BE", "fr_CA", "fr_CH", "fr_FR", "fr_LU",
        "gun", "hi", "hi_IN", "hy", "hy_AM", "ln", "ln_CD", "mg", "mg_MG", "nso", "nso_ZA", "ti",
        "ti_ER", "ti_ET", "wa", "wa_BE", "xbr",
    ];
    const SLAVIC: &[&str] = &[
        "be", "be_BY", "bs", "bs_BA", "hr", "hr_HR", "ru", "ru_RU", "ru_UA", "sr", "sr_ME",
        "sr_RS", "uk", "uk_UA",
    ];
    const ARABIC: &[&str] = &[
        "ar", "ar_AE", "ar_BH", "ar_DZ", "ar_EG", "ar_IN", "ar_IQ", "ar_JO", "ar_KW", "ar_LB",
        "ar_LY", "ar_MA", "ar_OM", "ar_QA", "ar_SA", "ar_SD", "ar_SS", "ar_SY", "ar_TN", "ar_YE",
    ];
    let is = |list: &[&str]| list.contains(&locale);
    if is(ONE) {
        Family::One
    } else if is(ONE_OTHER) {
        Family::OneOther
    } else if is(ZERO_ONE_OTHER) {
        Family::ZeroOneOther
    } else if is(SLAVIC) {
        Family::Slavic
    } else if is(ARABIC) {
        Family::Arabic
    } else {
        match locale {
            "cs" | "cs_CZ" | "sk" | "sk_SK" => Family::CzechSlovak,
            "ga" | "ga_IE" => Family::Irish,
            "lt" | "lt_LT" => Family::Lithuanian,
            "sl" | "sl_SI" => Family::Slovenian,
            "mk" | "mk_MK" => Family::Macedonian,
            "mt" | "mt_MT" => Family::Maltese,
            "lv" | "lv_LV" => Family::Latvian,
            "pl" | "pl_PL" => Family::Polish,
            "cy" | "cy_GB" => Family::Welsh,
            "ro" | "ro_RO" => Family::Romanian,
            _ => Family::One,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_of_some_languages() {
        let ru: Vec<usize> = [0, 1, 2, 5, 11, 21, 22, 25, 111]
            .iter()
            .map(|n| plural_index("ru", *n))
            .collect();
        assert_eq!(ru, [2, 0, 1, 2, 2, 0, 1, 2, 2]);
        assert_eq!(plural_index("en", 0), 1);
        assert_eq!(plural_index("fr", 0), 0);
        assert_eq!(plural_index("pl", 12), 2);
        assert_eq!(plural_index("pl", 22), 1);
        assert_eq!(plural_index("ar", 102), 5);
        assert_eq!(plural_index("ja", 5), 0);
        assert_eq!(
            plural_index("en-US", 5),
            0,
            "Laravel knows en_US, not en-US"
        );
        assert_eq!(plural_index("en", -1), 0);
    }

    #[test]
    fn conditions_come_first() {
        let line = "{0} none|[1,4] few|[5,*] lots";
        assert_eq!(choose(line, 0, "en"), "none");
        assert_eq!(choose(line, 3, "en"), "few");
        assert_eq!(choose(line, 50, "en"), "lots");
        assert_eq!(choose("[*,0] none|[1,*] some", -5, "en"), "none");
        assert_eq!(choose(" { 1 } exactly one | other", 1, "en"), "exactly one");
        assert_eq!(choose("one|many", 0, "fr"), "one");
        assert_eq!(choose("only", 7, "ru"), "only");
    }
}
