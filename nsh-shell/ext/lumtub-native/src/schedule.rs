//! When a scheduled stream or premiere starts (lib/ui/upcoming_card.dart
//! `startsIn`), and which plural form of a text a count takes. The words,
//! numbers and dates themselves are the interface language's, written by
//! `Intl` where they are shown; this decides which units a countdown names
//! and which form of a text a language uses (CLDR's cardinal plural rules).

use nsh_core::prelude::*;

const DAY: u64 = 86_400;
/// Longest countdown named, about a year: a stream scheduled further away
/// is a placeholder and counts as that.
const LONGEST: f64 = 366.0 * DAY as f64;

/// One unit of a countdown, as `Intl.NumberFormat`'s `unit` names it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Span {
    pub unit: String,
    pub value: f64,
}

fn span(unit: &str, value: u64) -> Span {
    Span {
        unit: unit.to_owned(),
        value: value as f64,
    }
}

/// How the interface counts and times things.
#[module]
pub struct Schedule;

#[module]
impl Schedule {
    /// The two largest units of the [left] seconds until a stream starts
    /// (days and hours, hours and minutes, minutes and seconds, or seconds);
    /// none when it is not known or starts within a second.
    pub fn starts_in(left: Option<f64>) -> Vec<Span> {
        let Some(left) = left.filter(|l| l.is_finite() && *l >= 1.0) else {
            return Vec::new();
        };
        let total = left.min(LONGEST) as u64;
        let (days, hours, minutes, seconds) =
            (total / DAY, total / 3600, total / 60 % 60, total % 60);
        if days > 0 {
            vec![span("day", days), span("hour", hours % 24)]
        } else if hours > 0 {
            vec![span("hour", hours), span("minute", minutes)]
        } else if minutes > 0 {
            vec![span("minute", minutes), span("second", seconds)]
        } else {
            vec![span("second", seconds)]
        }
    }

    /// The plural category (`zero`, `one`, `two`, `few`, `many` or `other`)
    /// the whole number [count] takes in [language], a BCP 47 tag.
    pub fn plural(language: String, count: f64) -> String {
        category(&language, count).to_owned()
    }
}

/// CLDR's cardinal rule of [language] for the whole number [count]; the
/// languages not listed here have one form (the `other` rule).
fn category(language: &str, count: f64) -> &'static str {
    let n = if count.is_finite() { count.abs() } else { 0.0 };
    let whole = n.fract() == 0.0;
    let i = n.min(1e15) as u64;
    let (m10, m100) = (i % 10, i % 100);
    let lang = language.split(['-', '_']).next().unwrap_or("");
    match lang {
        // `one` for exactly 1.
        "en" | "de" | "nl" | "sv" | "nb" | "nn" | "no" | "fi" | "et" | "it" | "ca" | "gl"
        | "el" | "hu" | "tr" | "az" | "bg" | "eu" | "ka" | "kk" | "ky" | "mn" | "sq" | "sw"
        | "uz" | "tk" | "ur" | "eo" | "la" | "af" | "ta" | "te" | "ml" | "mr" | "ne" | "or" => {
            if n == 1.0 { "one" } else { "other" }
        }
        // `one` for 0 and 1.
        "fr" | "pt" | "hy" | "hi" | "bn" | "gu" | "kn" | "as" | "fa" | "zu" | "am" | "ti"
        | "fil" | "si" | "pa" => {
            if n < 2.0 && (whole || n < 1.0 || lang == "fr" || lang == "pt") {
                "one"
            } else {
                "other"
            }
        }
        "es" => match () {
            _ if n == 1.0 => "one",
            _ if whole && i != 0 && i.is_multiple_of(1_000_000) => "many",
            _ => "other",
        },
        "is" => {
            if whole && m10 == 1 && m100 != 11 {
                "one"
            } else {
                "other"
            }
        }
        "ru" | "uk" | "be" => match () {
            _ if !whole => "other",
            _ if m10 == 1 && m100 != 11 => "one",
            _ if (2..=4).contains(&m10) && !(12..=14).contains(&m100) => "few",
            _ => "many",
        },
        "sr" | "hr" | "bs" => match () {
            _ if !whole => "other",
            _ if m10 == 1 && m100 != 11 => "one",
            _ if (2..=4).contains(&m10) && !(12..=14).contains(&m100) => "few",
            _ => "other",
        },
        "pl" => match () {
            _ if !whole => "other",
            _ if i == 1 => "one",
            _ if (2..=4).contains(&m10) && !(12..=14).contains(&m100) => "few",
            _ => "many",
        },
        "cs" | "sk" => match () {
            _ if !whole => "many",
            _ if i == 1 => "one",
            _ if (2..=4).contains(&i) => "few",
            _ => "other",
        },
        "lt" => match () {
            _ if !whole => "many",
            _ if m10 == 1 && !(11..=19).contains(&m100) => "one",
            _ if (2..=9).contains(&m10) && !(11..=19).contains(&m100) => "few",
            _ => "other",
        },
        "lv" => match () {
            _ if !whole => "other",
            _ if m10 == 0 || (11..=19).contains(&m100) => "zero",
            _ if m10 == 1 && m100 != 11 => "one",
            _ => "other",
        },
        "sl" => match () {
            _ if !whole => "few",
            _ if m100 == 1 => "one",
            _ if m100 == 2 => "two",
            _ if m100 == 3 || m100 == 4 => "few",
            _ => "other",
        },
        "ro" => match () {
            _ if i == 1 && whole => "one",
            _ if !whole || i == 0 || (2..=19).contains(&m100) => "few",
            _ => "other",
        },
        "he" => match () {
            _ if i == 1 && whole => "one",
            _ if i == 2 && whole => "two",
            _ => "other",
        },
        "ar" => match () {
            _ if !whole => "other",
            _ if i == 0 => "zero",
            _ if i == 1 => "one",
            _ if i == 2 => "two",
            _ if (3..=10).contains(&m100) => "few",
            _ if (11..=99).contains(&m100) => "many",
            _ => "other",
        },
        "mk" => {
            if whole && m10 == 1 && m100 != 11 {
                "one"
            } else {
                "other"
            }
        }
        "da" if n == 1.0 || (!whole && i <= 1) => "one",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(left: f64) -> Vec<(String, f64)> {
        Schedule::starts_in(Some(left))
            .into_iter()
            .map(|s| (s.unit, s.value))
            .collect()
    }

    #[test]
    fn names_the_two_largest_units() {
        assert!(Schedule::starts_in(None).is_empty());
        assert!(Schedule::starts_in(Some(0.5)).is_empty());
        assert!(Schedule::starts_in(Some(f64::NAN)).is_empty());
        assert_eq!(units(45.9), [("second".into(), 45.0)]);
        assert_eq!(
            units(125.0),
            [("minute".into(), 2.0), ("second".into(), 5.0)]
        );
        assert_eq!(
            units(3.0 * 3600.0 + 125.0),
            [("hour".into(), 3.0), ("minute".into(), 2.0)]
        );
        assert_eq!(
            units(2.0 * 86_400.0 + 26.0 * 3600.0),
            [("day".into(), 3.0), ("hour".into(), 2.0)]
        );
    }

    #[test]
    fn a_far_start_is_capped() {
        let far = units(1e18);
        assert_eq!(far[0], ("day".into(), 366.0));
    }

    #[test]
    fn plural_forms_follow_cldr() {
        let p = |l: &str, n: f64| Schedule::plural(l.to_owned(), n);
        assert_eq!(
            (p("en", 1.0), p("en", 0.0), p("en", 2.0)),
            ("one".into(), "other".into(), "other".into())
        );
        assert_eq!(p("fr", 0.0), "one");
        assert_eq!(p("ja", 1.0), "other");
        assert_eq!(
            (
                p("ru", 1.0),
                p("ru", 3.0),
                p("ru", 5.0),
                p("ru", 11.0),
                p("ru", 21.0)
            ),
            (
                "one".into(),
                "few".into(),
                "many".into(),
                "many".into(),
                "one".into()
            )
        );
        assert_eq!(
            (p("pl", 22.0), p("pl", 12.0)),
            ("few".into(), "many".into())
        );
        assert_eq!(
            (
                p("ar", 0.0),
                p("ar", 2.0),
                p("ar", 7.0),
                p("ar", 15.0),
                p("ar", 100.0)
            ),
            (
                "zero".into(),
                "two".into(),
                "few".into(),
                "many".into(),
                "other".into()
            )
        );
        assert_eq!(p("zh-Hans", 1.0), "other");
        assert_eq!(p("de-CH", 1.0), "one");
        assert_eq!(p("en", f64::NAN), "other");
    }
}
