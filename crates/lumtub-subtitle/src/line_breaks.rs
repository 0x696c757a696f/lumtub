//! How good a place to end a line of captions is, in any language: after a
//! stop or a comma, else before the word that begins a phrase, and never
//! between such a word and what it belongs to ("of | the house"). The few
//! hundred short words that begin phrases are listed for the languages
//! whose automatic captions come without punctuation; a language not
//! listed ends its lines at its punctuation, at pauses and between words.

use std::collections::HashSet;
use std::sync::LazyLock;

use crate::caption_lines::{clause_tail, sentence_end};
use crate::vtt::word_edge;

/// Words that begin a clause: conjunctions, relatives and the pronouns a
/// verb follows. One that is a common word of another kind in another
/// language ("men", "ha", "de") is left out: the text's own is not known.
const CLAUSE: &str = "
and but or because that which who whom whose when where while if than although though until unless \
since whether so i you he she it we they what how why
et mais ou car que qu qui dont où quand lorsque lorsqu puisque puisqu si comme donc je j tu il elle \
nous vous ils elles ce c ça
e ed ma o oppure perché che chi cui quando dove mentre se come quindi però anche io lui lei noi voi \
loro
y pero u porque quien quienes cuando donde mientras como pues aunque yo tú él ella nosotros ellos ellas
mas ou porque quem quando onde enquanto embora então eu ele ela nós eles elas
und aber oder weil dass ob wenn als während denn sondern ich du er es wir ihr sie wer wie wo
maar omdat dat als toen terwijl want ik jij je hij zij ze wij we wie wat
i ale lub albo bo ponieważ że który która które którzy kiedy gdy gdzie jeśli jak więc ja ty on ona \
wy oni
и а но или потому что который которая которое которые когда где если как чтобы поэтому я ты он она \
мы вы они
і й та але або бо що який яка яке які коли де якщо як щоб тому я ти він вона ми ви вони
și dar sau pentru că când unde dacă cum deci eu ea noi voi ei
ale nebo protože že který která které když kde jestli jak takže já on ona my vy oni
och eller för att som när där om jag du han hon vi ni
og eller fordi som når hvor hvis jeg du han hun vi dere
ja mutta tai koska että joka kun missä jos minä sinä hän
és vagy mert hogy aki ami amikor ahol én ő ők
και κι αλλά ή γιατί ότι που όταν όπου αν πως εγώ εσύ αυτός αυτή εμείς εσείς αυτοί
ve ama veya çünkü ki eğer ben sen o biz siz onlar
dan tetapi tapi atau karena bahwa yang ketika jika saya kamu dia kami kita mereka
và nhưng hoặc vì rằng mà khi nếu tôi bạn anh em họ chúng
و لكن أو لأن لأنه لأنها أن الذي التي الذين عندما حيث إذا كما أنا أنت هو هي نحن هم
אבל או כי ש אשר כאשר איפה אם כמו אני אתה הוא היא אנחנו הם
که اما یا چون وقتی اگر تو او شما آنها
और लेकिन या क्योंकि कि जो जिसे जिसने जिसका जिसकी जब जहाँ अगर मैं तुम आप वह हम वे
اور لیکن یا کیونکہ کہ جو جب جہاں اگر میں تم آپ وہ ہم";

/// Words that belong to the one after them: articles, prepositions, and
/// the verbs and negations another verb follows.
const LINK: &str = "
a an the of to in on at by for with from into about over under between my your his her its our their \
this these those is are was were be been am has have had do does did will would can could should may \
might must not no very as to i'm
le la les l un une des du de d à au aux en dans sur sous par pour avec sans chez vers entre mon ma mes \
ton ta tes son sa ses notre nos votre vos leur leurs cet cette ces est sont était étaient être a ont ai \
as avons avez avait avaient va vont ne n pas plus très s se me m te t y
il lo gli un uno una di del dello della dell dei degli delle da dal dallo dalla dall dai dalle al allo \
alla all ai agli alle in nel nello nella nell nei negli nelle su sul sullo sulla sull sui sulle con per \
tra fra mio mia suo sua nostro nostra questo questa quello quella è sono era erano essere ha ho hai \
hanno abbiamo aveva avevano non più molto si mi ti ci vi
el los las unos unas al del con por para sin sobre entre hasta desde mi su sus nuestro nuestra este \
esta ese esa es son está están fue ser he ha han hemos había no muy más lo les nos
os as um uma uns umas do da dos das ao à no na nos nas em com por pelo pela para sem sobre entre meu \
minha seu sua este esse essa é são está estão foi ser tem têm tinha não muito mais
der die das den dem des ein eine einen einem einer eines von vom zu zum zur im am auf aus bei mit nach \
für über unter vor durch gegen ohne um mein meine sein seine unser unsere dieser diese dieses ist sind \
war waren bin hat habe haben hatte wird werden kann nicht kein keine sehr
de het een van naar op met voor bij uit over onder door tegen zonder mijn zijn haar ons onze deze die \
dit is was waren heeft hebben had wordt kan niet geen zeer
w we z ze do na o od dla po przy przez przed bez pod nad jest są był była było nie się to ten ta te
в во на с со к ко о об от до из у за по под над при для без через не ни это этот эта эти мой моя наш его \
её их был была было были
в у на з із зі до від для по під над при без через не це цей ця ці мій моя наш його її їх був була було
un o la de din în cu pe pentru fără spre prin este sunt a au am ai nu mai
v ve na s se z ze do k ke o od pro po při bez pod nad je jsou byl byla bylo ne
en ett den det av från till på med utan under över är var har hade inte
et den det av fra til på med uten under over er var har hadde ikke af uden ikke
on ovat oli ei
a az egy nem is
ο η το οι τα τον την του της των ένας μια ένα σε στο στη στην στον στα από με για χωρίς είναι ήταν έχει \
δεν να θα μην
bir bu şu çok
di ke dari pada untuk dengan oleh adalah akan telah tidak sebuah para
của về ở trong trên với cho từ đến là có đã đang sẽ không một những các
في من إلى على عن مع بين هذا هذه ذلك تلك قد لا لم لن ما كان كانت هل
של את על אל עם בין ב ל מ לא זה זאת היה הייתה
در از به با بر برای این آن نمی
यह ये एक नहीं बहुत कोई सब का के की
یہ ایک نہیں بہت کوئی سب کا کے کی
nobody everyone personne nessuno nadie ninguém niemand niemanden nikt niemand nimeni ingen kimse никто \
никого ніхто hiç لا 한 큰 그 이 저 모든 아주 너무 안 못";

/// Words that belong to the one before them: postpositions, particles and
/// the verbs that end a German clause.
const AFTER: &str = "
hat habe haben hatte hatten ist sind war waren wird werden wurde wurden
için ile gibi kadar göre mı mu mü
را
का के की को में से पर ने तक है हैं था थे थी हूँ भी ही
کا کے کی کو میں سے پر نے تک ہے ہیں تھا تھے تھی بھی ہی";

/// What begins a clause in the scripts written without spaces.
const CLAUSE_UNSPACED: &[&str] = &[
    "但",
    "因为",
    "因為",
    "所以",
    "而且",
    "如果",
    "虽然",
    "雖然",
    "不过",
    "不過",
    "然后",
    "然後",
    "可是",
    "并且",
    "並且",
    "或者",
    "于是",
    "於是",
    "就是",
    "けれど",
    "しかし",
    "なぜなら",
    "だから",
    "そして",
    "でも",
    "また",
    "それで",
    "และ",
    "แต่",
    "เพราะ",
    "ซึ่ง",
    "ถ้า",
    "เมื่อ",
    "ดังนั้น",
    "หรือ",
    "ที่",
    "ແລະ",
    "ແຕ່",
    "ເພາະ",
    "និង",
    "ប៉ុន្តែ",
    "ព្រោះ",
];

/// What no line ends with in those scripts: it goes with what follows.
const LINK_UNSPACED: &[&str] = &[
    "的",
    "很",
    "在",
    "把",
    "被",
    "和",
    "与",
    "與",
    "或",
    "从",
    "從",
    "向",
    "对",
    "對",
    "给",
    "給",
    "让",
    "讓",
    "是",
    "有",
    "一个",
    "一個",
    "这",
    "這",
    "那",
    "不",
    "没",
    "沒",
    "没有",
    "沒有",
    "の",
    "とても",
    "この",
    "その",
    "あの",
    "大きな",
    "小さな",
    "ที่",
    "ของ",
    "ใน",
    "และ",
    "แต่",
    "เพราะ",
    "จะ",
    "เป็น",
    "ไม่",
    "ไม่มี",
    "ให้",
    "กับ",
    "จาก",
    "มัน",
    "เขา",
    "ผม",
    "ฉัน",
    "เรา",
    "ซึ่ง",
    "ครั้ง",
    "ທີ່",
    "ຂອງ",
    "ໃນ",
    "ដែល",
    "របស់",
    "ក្នុង",
];

/// How a clause ends in Japanese and Korean, whose verbs come last.
const VERB_ENDS: &[&str] = &[
    "です",
    "ます",
    "でした",
    "ました",
    "ません",
    "けど",
    "から",
    "ので",
    "니다",
    "어요",
    "아요",
    "지만",
    "는데",
    "니까",
    "으면",
    "거든요",
];

/// The listed words by what they go with. A word in both of the first two
/// lists, in one language or another, begins a clause.
struct Words {
    clause: HashSet<&'static str>,
    link: HashSet<&'static str>,
    after: HashSet<&'static str>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let set = |list: &'static str| list.split_whitespace().collect();
    Words {
        clause: set(CLAUSE),
        link: set(LINK),
        after: set(AFTER),
    }
});

/// [word] in small letters without the marks round it.
fn bare(word: &str) -> String {
    word.trim_matches(|c: char| c.is_ascii_punctuation() || "¿¡«»“”‘’".contains(c))
        .to_lowercase()
}

/// How good a place to end a line between the words [before] and [after]
/// is, from 0 (only for want of another) to 4 (after a stop). [spaced]
/// when a space parts them; else they are of a script written without.
pub(crate) fn place(before: &str, after: &str, spaced: bool) -> f64 {
    if sentence_end(before) {
        return 4.0;
    }
    if clause_tail(before) || VERB_ENDS.iter().any(|end| before.ends_with(end)) {
        return 3.5;
    }
    if !spaced {
        let edge = before
            .chars()
            .next_back()
            .zip(after.chars().next())
            .is_some_and(|(last, next)| word_edge(last, next));
        return if LINK_UNSPACED.iter().any(|word| before.ends_with(word)) {
            0.0
        } else if CLAUSE_UNSPACED.iter().any(|word| after.starts_with(word)) {
            3.0
        } else if edge {
            2.0
        } else {
            1.0
        };
    }
    let (before, after) = (bare(before), bare(after));
    // What an elided word stands before counts at a line's end ("qu'il"),
    // the elided word itself at a line's start.
    let last = before.rsplit(['\'', '’']).next().unwrap_or(&before);
    let first = after.split(['\'', '’']).next().unwrap_or(&after);
    // Arabic and Hebrew write "and" onto the next word.
    let and = after.starts_with(['و', 'ו']) && after.chars().count() > 2;
    let words = &*WORDS;
    if words.clause.contains(last) || words.link.contains(last) {
        0.0
    } else if words.after.contains(first) {
        0.5
    } else if words.clause.contains(first) || and {
        3.0
    } else if words.link.contains(first) || words.after.contains(last) {
        1.7
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where [text] is best broken, its two halves apart.
    fn best(text: &str) -> Vec<(f64, String)> {
        let words: Vec<&str> = text.split(' ').collect();
        let mut out: Vec<(f64, String)> = (1..words.len())
            .map(|i| {
                let at = place(words[i - 1], words[i], true);
                (
                    at,
                    format!("{} | {}", words[..i].join(" "), words[i..].join(" ")),
                )
            })
            .collect();
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out
    }

    #[test]
    fn a_line_ends_before_a_phrase_and_never_inside_one() {
        for (text, wanted) in [
            (
                "we went home because it rained",
                "we went home | because it rained",
            ),
            (
                "l'homme raconte qu'il a commis",
                "l'homme raconte | qu'il a commis",
            ),
            (
                "sono sicuro che ha commesso",
                "sono sicuro | che ha commesso",
            ),
            ("él sabe que no viene", "él sabe | que no viene"),
            (
                "das Haus brennt weil es trocken ist",
                "das Haus brennt | weil es trocken ist",
            ),
            ("он сказал что не придёт", "он сказал | что не придёт"),
            (
                "wiem dobrze że nie przyjdzie",
                "wiem dobrze | że nie przyjdzie",
            ),
            ("قال الرجل إذا جاء", "قال الرجل | إذا جاء"),
            ("उसने कहा कि बारिश होगी", "उसने कहा | कि बारिश होगी"),
        ] {
            assert_eq!(best(text)[0].1, wanted);
        }
        for (before, after) in [
            ("of", "houses"),
            ("qu'il", "a"),
            ("a", "commis"),
            ("della", "casa"),
            ("für", "alle"),
            ("في", "البيت"),
        ] {
            assert_eq!(place(before, after, true), 0.0, "{before} {after}");
        }
        // A postposition stays with its noun.
        assert!(place("घर", "में", true) < place("में", "बारिश", true));
        assert!(place("evin", "için", true) < place("için", "geldi", true));
    }

    #[test]
    fn scripts_without_spaces_end_at_a_word() {
        assert!(place("我们回家", "但是", false) > place("我们", "回家", false));
        assert!(place("小村子的", "人", false) < place("小村子", "里", false));
        assert!(place("話をします", "ある", false) > place("男の人", "話", false));
        assert!(place("หมู่บ้าน", "และ", false) > place("และ", "วันหนึ่ง", false));
        // Korean has spaces, and its verbs come last.
        assert!(place("들려드리겠습니다", "그는", true) > place("아주", "큰", true));
        assert!(place("了。", "我们", false) > place("了，", "我们", false));
    }
}
