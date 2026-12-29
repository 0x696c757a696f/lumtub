//! How long until a scheduled stream or premiere starts
//! (lib/ui/upcoming_card.dart `startsIn`), and which plural form of a text a
//! count takes (CLDR's cardinal plural rules).

use nsh_core::prelude::*;

const DAY: u64 = 86_400;
/// Longest countdown named, about a year: a stream scheduled further away
/// is a placeholder and counts as that.
const LONGEST: f64 = 366.0 * DAY as f64;

/// How long until something starts: the English [text], which the interface
/// translates, and the numbers that fill it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Countdown {
    pub text: String,
    pub values: Vec<f64>,
}

/// How the interface counts and times things.
#[module]
pub struct Schedule;

#[module]
impl Schedule {
    /// The [left] seconds until a stream starts in their two largest units;
    /// without [left], or with less than a second of it, it starts soon.
    pub fn starts_in(left: Option<f64>) -> Countdown {
        let total = left
            .filter(|l| l.is_finite())
            .unwrap_or(0.0)
            .clamp(0.0, LONGEST) as u64;
        let (days, hours, minutes, seconds) =
            (total / DAY, total / 3600, total / 60 % 60, total % 60);
        let (text, values) = if days > 0 {
            ("Starts in {0} d {1} h", vec![days, hours % 24])
        } else if hours > 0 {
            ("Starts in {0} h {1} min", vec![hours, minutes])
        } else if minutes > 0 {
            ("Starts in {0} min {1} s", vec![minutes, seconds])
        } else if seconds > 0 {
            ("Starts in {0} s", vec![seconds])
        } else {
            ("Starting soon", Vec::new())
        };
        Countdown {
            text: text.to_owned(),
            values: values.into_iter().map(|v| v as f64).collect(),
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

    fn starts(left: Option<f64>) -> (String, Vec<f64>) {
        let Countdown { text, values } = Schedule::starts_in(left);
        (text, values)
    }

    #[test]
    fn names_the_two_largest_units() {
        for left in [None, Some(0.5), Some(-3.0), Some(f64::NAN)] {
            assert_eq!(starts(left), ("Starting soon".into(), Vec::new()));
        }
        assert_eq!(starts(Some(45.9)), ("Starts in {0} s".into(), vec![45.0]));
        assert_eq!(
            starts(Some(125.0)),
            ("Starts in {0} min {1} s".into(), vec![2.0, 5.0])
        );
        assert_eq!(
            starts(Some(3.0 * 3600.0 + 125.0)),
            ("Starts in {0} h {1} min".into(), vec![3.0, 2.0])
        );
        assert_eq!(
            starts(Some(2.0 * 86_400.0 + 26.0 * 3600.0)),
            ("Starts in {0} d {1} h".into(), vec![3.0, 2.0])
        );
    }

    #[test]
    fn a_far_start_is_capped() {
        assert_eq!(starts(Some(1e18)).1[0], 366.0);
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
