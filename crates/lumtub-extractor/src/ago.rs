//! How long ago YouTube says something was published, in any language a
//! search is asked in: a listing gives no date, only "3 years ago" or "il
//! y a 3 ans", and the app shows dates in the language of its interface.

/// The words of a language that say "ago" (none where the units hold it),
/// and its words for a minute, an hour, a day, a week, a month and a year
/// in the forms YouTube uses, lower case. The words for "ago" also tell
/// languages apart: "години" are hours in Ukrainian and years in Bulgarian.
type Words = (&'static str, [&'static str; 6]);

/// The seconds of the units of [Words].
const UNITS: [u64; 6] = [60, 3_600, 86_400, 7 * 86_400, 30 * 86_400, 365 * 86_400];

/// The words of every language Explore asks YouTube in but English, one
/// entry for each.
const LANGUAGES: &[Words] = &[
    ("", ["分前", "時間前", "日前", "週間前", "か月前", "年前"]),
    (
        "",
        [
            "分钟前 分鐘前",
            "小时前 小時前",
            "天前",
            "周前 週前",
            "个月前 個月前",
            "年前",
        ],
    ),
    ("전", ["분", "시간", "일", "주", "개월", "년"]),
    (
        "hace",
        [
            "minuto minutos",
            "hora horas",
            "día días",
            "semana semanas",
            "mes meses",
            "año años",
        ],
    ),
    (
        "hai",
        [
            "minuto minutos",
            "hora horas",
            "día días",
            "semana semanas",
            "mes meses",
            "ano anos",
        ],
    ),
    (
        "há",
        [
            "minuto minutos",
            "hora horas",
            "dia dias",
            "semana semanas",
            "mês meses",
            "ano anos",
        ],
    ),
    (
        "il",
        [
            "minute minutes",
            "heure heures",
            "jour jours",
            "semaine semaines",
            "mois",
            "an ans",
        ],
    ),
    (
        "fa",
        [
            "minuto minuti",
            "ora ore",
            "giorno giorni",
            "settimana settimane",
            "mese mesi",
            "anno anni",
        ],
    ),
    (
        "acum",
        [
            "minut minute",
            "oră ore",
            "zi zile",
            "săptămână săptămâni",
            "lună luni",
            "an ani",
        ],
    ),
    (
        "vor",
        [
            "minute minuten",
            "stunde stunden",
            "tag tagen",
            "woche wochen",
            "monat monaten",
            "jahr jahren",
        ],
    ),
    (
        "geleden",
        [
            "minuut minuten",
            "uur",
            "dag dagen",
            "week weken",
            "maand maanden",
            "jaar",
        ],
    ),
    (
        "gelede",
        [
            "minuut minute",
            "uur",
            "dag dae",
            "week weke",
            "maand maande",
            "jaar",
        ],
    ),
    (
        "sedan",
        [
            "minut minuter",
            "timme timmar",
            "dag dagar",
            "vecka veckor",
            "månad månader",
            "år",
        ],
    ),
    (
        "siden",
        [
            "minutt minutter",
            "time timer",
            "dag døgn",
            "uke uker",
            "måned måneder",
            "år",
        ],
    ),
    (
        "siden",
        [
            "minut minutter",
            "time timer",
            "dag dage",
            "uge uger",
            "måned måneder",
            "år",
        ],
    ),
    (
        "fyrir",
        [
            "mínútu mínútum",
            "klukkustund klukkustundum",
            "degi dögum",
            "viku vikum",
            "mánuði mánuðum",
            "ári árum",
        ],
    ),
    (
        "sitten",
        [
            "minuutti minuuttia",
            "tunti tuntia",
            "päivä päivää",
            "viikko viikkoa",
            "kuukausi kuukautta",
            "vuosi vuotta",
        ],
    ),
    (
        "eest",
        ["minuti", "tunni", "päeva", "nädala", "kuu", "aasta"],
    ),
    (
        "prieš",
        [
            "minutę minutes minučių",
            "valandą valandas valandų",
            "dieną dienas dienų",
            "savaitę savaites",
            "mėnesį mėnesius mėnesių",
            "metus metų",
        ],
    ),
    (
        "pirms",
        [
            "minūtes minūtēm",
            "stundas stundām",
            "dienas dienām",
            "nedēļas nedēļām",
            "mēneša mēnešiem",
            "gada gadiem",
        ],
    ),
    (
        "temu",
        [
            "minutę minuty minut",
            "godzinę godziny godzin",
            "dzień dni",
            "tydzień tygodnie tygodni",
            "miesiąc miesiące miesięcy",
            "rok lata lat",
        ],
    ),
    (
        "před",
        [
            "minutou minutami",
            "hodinou hodinami",
            "dnem dny",
            "týdnem týdny",
            "měsícem měsíci",
            "rokem lety",
        ],
    ),
    (
        "pred",
        [
            "minútou minútami",
            "hodinou hodinami",
            "dňom dňami",
            "týždňom týždňami",
            "mesiacom mesiacmi",
            "rokom rokmi",
        ],
    ),
    (
        "назад",
        [
            "минуту минуты минут",
            "час часа часов",
            "день дня дней",
            "неделю недели недель",
            "месяц месяца месяцев",
            "год года лет",
        ],
    ),
    (
        "тому",
        [
            "хвилину хвилини хвилин",
            "годину години годин",
            "день дні днів",
            "тиждень тижні тижнів",
            "місяць місяці місяців",
            "рік роки років",
        ],
    ),
    (
        "таму",
        [
            "хвіліну хвіліны хвілін",
            "гадзіну гадзіны гадзін",
            "дзень дні дзён",
            "тыдзень тыдні тыдняў",
            "месяц месяцы месяцаў",
            "год гады гадоў",
        ],
    ),
    (
        "преди",
        [
            "минута минути",
            "час часа",
            "ден дни",
            "седмица седмици",
            "месец месеца",
            "година години",
        ],
    ),
    (
        "пред",
        [
            "минута минути",
            "час часа",
            "ден дена",
            "седмица седмици",
            "месец месеци",
            "година години",
        ],
    ),
    (
        "πριν",
        [
            "λεπτό λεπτά",
            "ώρα ώρες",
            "ημέρα ημέρες",
            "εβδομάδα εβδομάδες",
            "μήνα μήνες",
            "έτος έτη",
        ],
    ),
    (
        "parë",
        ["minutë minuta", "orë", "ditë", "javë", "muaj", "vit vjet"],
    ),
    (
        "ezelőtt",
        ["perccel", "órával", "nappal", "héttel", "hónappal", "évvel"],
    ),
    (
        "duela",
        ["minutu", "ordu", "egun", "aste", "hilabete", "urte"],
    ),
    ("önce", ["dakika", "saat", "gün", "hafta", "ay", "yıl"]),
    ("əvvəl", ["dəqiqə", "saat", "gün", "həftə", "ay", "il"]),
    ("oldin", ["daqiqa", "soat", "kun", "hafta", "oy", "yil"]),
    ("lalu", ["menit", "jam", "hari", "minggu", "bulan", "tahun"]),
    ("lalu", ["minit", "jam", "hari", "minggu", "bulan", "tahun"]),
    (
        "nakalipas",
        ["minuto", "oras", "araw", "linggo", "buwan", "taon"],
    ),
    ("trước", ["phút", "giờ", "ngày", "tuần", "tháng", "năm"]),
    (
        "iliyopita zilizopita uliopita",
        [
            "dakika",
            "saa",
            "siku",
            "wiki",
            "mwezi miezi",
            "mwaka miaka",
        ],
    ),
    (
        "قبل",
        [
            "دقيقة دقائق دقيقتين",
            "ساعة ساعات ساعتين",
            "يوم أيام يومًا يومين",
            "أسبوع أسابيع أسبوعًا أسبوعين",
            "شهر أشهر شهرًا شهرين",
            "سنة سنوات سنتين",
        ],
    ),
    (
        "לפני",
        [
            "דקה דקות",
            "שעה שעות שעתיים",
            "יום ימים יומיים",
            "שבוע שבועות שבועיים",
            "חודש חודשים חודשיים",
            "שנה שנים שנתיים",
        ],
    ),
    ("پیش", ["دقیقه", "ساعت", "روز", "هفته", "ماه", "سال"]),
    (
        "پہلے",
        [
            "منٹ",
            "گھنٹہ گھنٹے",
            "دن دنوں",
            "ہفتہ ہفتے",
            "مہینہ مہینے",
            "سال",
        ],
    ),
    ("पहले", ["मिनट", "घंटा घंटे", "दिन", "सप्ताह", "माह", "वर्ष"]),
    ("पहिले अघि", ["मिनेट", "घण्टा", "दिन", "हप्ता", "महिना", "वर्ष"]),
    (
        "",
        [
            "मिनिटापूर्वी मिनिटांपूर्वी",
            "तासापूर्वी तासांपूर्वी",
            "दिवसापूर्वी दिवसांपूर्वी",
            "आठवड्यापूर्वी आठवड्यांपूर्वी",
            "महिन्यापूर्वी महिन्यांपूर्वी",
            "वर्षापूर्वी वर्षांपूर्वी",
        ],
    ),
    ("আগে পূর্বে", ["মিনিট", "ঘণ্টা", "দিন", "সপ্তাহ", "মাস", "বছর"]),
    (
        "ਪਹਿਲਾਂ",
        ["ਮਿੰਟ", "ਘੰਟਾ ਘੰਟੇ", "ਦਿਨ", "ਹਫ਼ਤਾ ਹਫ਼ਤੇ", "ਮਹੀਨਾ ਮਹੀਨੇ", "ਸਾਲ"],
    ),
    (
        "પહેલાં",
        ["મિનિટ", "કલાક", "દિવસ", "અઠવાડિયા", "મહિના", "વર્ષ"],
    ),
    (
        "முன்",
        [
            "நிமிடத்திற்கு நிமிடங்களுக்கு",
            "மணிநேரம்",
            "நாளுக்கு நாட்களுக்கு",
            "வாரத்திற்கு வாரங்களுக்கு",
            "மாதத்துக்கு மாதங்களுக்கு",
            "ஆண்டிற்கு ஆண்டுகளுக்கு",
        ],
    ),
    (
        "క్రితం",
        [
            "నిమిషం నిమిషాల",
            "గంట గంటల",
            "రోజు రోజుల",
            "వారం వారాల",
            "నెల నెలల",
            "సంవత్సరం సంవత్సరాల",
        ],
    ),
    (
        "ಹಿಂದೆ",
        [
            "ನಿಮಿಷದ ನಿಮಿಷಗಳ",
            "ಗಂಟೆ ಗಂಟೆಗಳ",
            "ದಿನದ ದಿನಗಳ",
            "ವಾರದ ವಾರಗಳ",
            "ತಿಂಗಳ ತಿಂಗಳುಗಳ",
            "ವರ್ಷದ ವರ್ಷಗಳ",
        ],
    ),
    ("മുമ്പ്", ["മിനിറ്റ്", "മണിക്കൂർ", "ദിവസം", "ആഴ്ച", "മാസം", "വർഷം"]),
    ("පෙර", ["මිනිත්තු", "පැය", "දින", "සති", "මාස", "වසර"]),
    (
        "",
        [
            "นาทีที่ผ่านมา",
            "ชั่วโมงที่ผ่านมา",
            "วันที่ผ่านมา",
            "สัปดาห์ที่ผ่านมา",
            "เดือนที่ผ่านมา",
            "ปีที่แล้ว",
        ],
    ),
    (
        "",
        ["ນາທີກ່ອນ", "ຊົ່ວໂມງກ່ອນ", "ມື້ກ່ອນ", "ອາທິດກ່ອນ", "ເດືອນກ່ອນ", "ປີກ່ອນ"],
    ),
    ("", ["នាទី", "ម៉ោង", "ថ្ងៃ", "សប្ដាហ៍", "ខែមុន", "ឆ្នាំ"]),
    ("ပြီးခဲ့သည့်", ["မိနစ်", "နာရီ", "ရက်", "ပတ်", "လ", "နှစ်"]),
    (
        "በፊት",
        [
            "ደቂቃ ደቂቃዎች",
            "ሰዓት ሰዓቶች",
            "ቀን ቀናት",
            "ሳምንት ሳምንታት",
            "ወር ወራት",
            "ዓመት ዓመታት",
        ],
    ),
    ("առաջ", ["րոպե", "ժամ", "օր", "շաբաթ", "ամիս", "տարի"]),
    ("წინ", ["წუთის", "საათის", "დღის", "კვირის", "თვის", "წლის"]),
    (
        "өмнө",
        ["минутын", "цагийн", "өдрийн", "долоо", "сарын", "жилийн"],
    ),
];

/// The word each language marks a past live stream's age with.
const STREAMED: &[&str] = &[
    "diffusé",
    "distrim",
    "emitido",
    "emitiuse",
    "gestreamd",
    "gestreamt",
    "gestroom",
    "igorri",
    "ilitiririshwa",
    "nai-stream",
    "otseülekanne",
    "phát",
    "srautu",
    "straumēts",
    "streamat",
    "streamed",
    "streamelve",
    "streamet",
    "streaming",
    "streamované",
    "streymt",
    "striimattu",
    "strømmet",
    "translatsiya",
    "transmetuar",
    "transmis",
    "transmisja",
    "transmitido",
    "trasmesso",
    "vysíláno",
    "yayım",
    "yayınlandı",
    "μεταδόθηκε",
    "дамжууллаа",
    "предавано",
    "стримувано",
    "трансляция",
    "трансляцыя",
    "трансляція",
    "հեռարձակումն",
    "שודר",
    "البث",
    "سلسلہ",
    "پخش",
    "प्रवाहित",
    "स्ट्रिम",
    "स्ट्रीम",
    "স্ট্রীম",
    "ਸਟ੍ਰੀਮ",
    "સ્ટ્રીમ",
    "ஸ்ட்ரீம்",
    "స్ట్రీమ్",
    "ಸ್ಟ್ರೀಮ್",
    "ചെയ്തു",
    "කළේ",
    "สตรีมแล้วเมื่อ",
    "ຖ່າຍທອດເມື່ອ",
    "ထုတ်လွှင့်ခဲ့သည်",
    "სტრიმინგი",
    "የተለቀቀው",
    "ផ្សាយផ្ទាល់",
    "に配信済み",
    "直播时间",
    "直播時間",
    "스트리밍",
];

/// Words that say two of a unit by themselves.
const TWO: [&str; 11] = [
    "دقيقتين",
    "ساعتين",
    "يومين",
    "أسبوعين",
    "شهرين",
    "سنتين",
    "שעתיים",
    "יומיים",
    "שבועיים",
    "חודשיים",
    "שנתיים",
];

/// How long ago `text` says, in seconds: "3 days ago", "Streamed 2 weeks
/// ago", "1.2M views • 15 years ago", "il y a 3 ans", and the short form
/// beside a video's related ones, "5mo ago". Linear in the text.
pub fn ago(text: &str) -> Option<u64> {
    in_english(text).or_else(|| elsewhere(text))
}

/// Whether `text`, the age of a video, says it was a live stream:
/// "Streamed 2 weeks ago", "Diffusé il y a 2 semaines".
pub fn was_streamed(text: &str) -> bool {
    words(text).iter().any(|w| STREAMED.contains(&w.as_str()))
}

fn in_english(text: &str) -> Option<u64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let at = words.iter().position(|w| w.eq_ignore_ascii_case("ago"))?;
    let last = words.get(at.checked_sub(1)?)?;
    let digits = last.bytes().take_while(u8::is_ascii_digit).count();
    let (number, unit) = if digits == 0 {
        (*words.get(at.checked_sub(2)?)?, *last)
    } else {
        last.split_at(digits)
    };
    let n: u64 = number.parse().ok()?;
    let unit = unit.to_ascii_lowercase();
    let unit = unit.trim_end_matches('.');
    let seconds = unit == "s";
    let unit = match unit.trim_end_matches('s') {
        _ if seconds => 1,
        "second" | "sec" => 1,
        "minute" | "min" | "m" => 60,
        "hour" | "hr" | "h" => 3_600,
        "day" | "d" => 86_400,
        "week" | "wk" | "w" => 7 * 86_400,
        "month" | "mo" => 30 * 86_400,
        "year" | "yr" | "y" => 365 * 86_400,
        _ => return None,
    };
    n.checked_mul(unit)
}

fn elsewhere(text: &str) -> Option<u64> {
    let words = words(text);
    LANGUAGES.iter().find_map(|(ago, units)| {
        if !ago.is_empty() && !words.iter().any(|w| ago.split(' ').any(|a| a == w)) {
            return None;
        }
        let unit = |word: &String| {
            let at = units.iter().position(|u| u.split(' ').any(|u| u == word))?;
            Some(UNITS[at])
        };
        let found: Vec<(usize, u64)> = (words.iter().enumerate())
            .filter_map(|(at, word)| Some((at, unit(word)?)))
            .collect();
        // The number stands before its unit, in Swahili and Sinhala after
        // it, and one or two may be said without any.
        let number = |at: usize| words.get(at)?.parse::<u64>().ok();
        let counted = |beside: fn(usize) -> Option<usize>| {
            (found.iter()).find_map(|(at, unit)| number(beside(*at)?)?.checked_mul(*unit))
        };
        counted(|at| at.checked_sub(1))
            .or_else(|| counted(|at| Some(at + 1)))
            .or_else(|| {
                let (at, unit) = found.first()?;
                let two = TWO.contains(&words[*at].as_str());
                Some(if two { 2 * unit } else { *unit })
            })
    })
}

/// The words and numbers of `text` in lower case, a number apart from
/// letters it is written against ("3日前", "ከ3 ቀናት"). Without "de", which
/// Romanian puts between a number and its unit.
fn words(text: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut digits = false;
    for c in text.chars() {
        let digit = c.is_ascii_digit();
        let breaks = c.is_whitespace() || "\u{200b}(),.:：•".contains(c);
        if breaks || digit != digits {
            words.push(String::new());
        }
        digits = digit;
        if !breaks && let Some(word) = words.last_mut() {
            word.extend(c.to_lowercase());
        }
    }
    words.retain(|w| !w.is_empty() && w != "de");
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_ages_are_read_in_their_long_and_short_forms() {
        assert_eq!(ago("3 days ago"), Some(3 * 86_400));
        assert_eq!(ago("Streamed 2 weeks ago"), Some(14 * 86_400));
        assert_eq!(ago("1.7B views • 15 years ago"), Some(15 * 365 * 86_400));
        assert_eq!(ago("1 hour ago"), Some(3_600));
        assert_eq!(ago("Premiered Jan 3, 2020"), None);
        assert_eq!(ago("ago"), None);
        // The short form beside a video's related ones.
        assert_eq!(ago("5mo ago"), Some(5 * 30 * 86_400));
        assert_eq!(ago("2y ago"), Some(2 * 365 * 86_400));
        assert_eq!(ago("Streamed 3h ago"), Some(3 * 3_600));
        assert_eq!(ago("6d ago"), Some(6 * 86_400));
        assert_eq!(ago("2w ago"), Some(14 * 86_400));
        assert_eq!(ago("10min ago"), Some(600));
        assert_eq!(ago("30s ago"), Some(30));
        assert_eq!(ago("3 hr. ago"), Some(3 * 3_600));
        assert_eq!(ago("5x ago"), None);
        assert_eq!(ago("mo ago"), None);
        assert_eq!(ago("5 ago"), None);
    }

    /// What YouTube wrote for the same videos in each language, collected
    /// from its search on 2027-01-02.
    #[test]
    fn ages_are_read_in_every_language_a_search_is_asked_in() {
        const NAMES: [&str; 6] = ["minute", "hour", "day", "week", "month", "year"];
        let mut read = 0;
        for line in include_str!("../testdata/ages.tsv").lines() {
            let [language, age, live, text] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("not four columns: {line}");
            };
            let (n, unit) = age.split_once(' ').expect("a number and a unit");
            let unit = NAMES.iter().position(|u| *u == unit).expect("a unit");
            let seconds = n.parse::<u64>().expect("a number") * UNITS[unit];
            assert_eq!(ago(text), Some(seconds), "{language}: {text}");
            assert_eq!(was_streamed(text), live == "live", "{language}: {text}");
            read += 1;
        }
        assert!(read > 500, "{read}");
    }

    #[test]
    fn a_count_before_the_age_is_not_taken_for_it() {
        let years = |n: u64| Some(n * 365 * 86_400);
        assert_eq!(ago("1,2 M de vues • il y a 15 ans"), years(15));
        assert_eq!(ago("3 Mio. Aufrufe • vor 2 Jahren"), years(2));
        assert_eq!(ago("12 345 просмотров • 4 года назад"), years(4));
        assert_eq!(ago("Première le 3 janv. 2020"), None);
        assert_eq!(ago(""), None);
    }
}
