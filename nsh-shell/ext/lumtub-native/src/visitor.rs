//! Who a signed-out start asks YouTube as, as the Flutter app asks
//! (lib/youtube_player_probe.dart `addVisitor`): the visitor YouTube's own
//! page names, its visitor data and cookies. Without one, YouTube answers
//! `/player` for most videos with "Sign in to confirm you're not a bot",
//! and every start waits for yt-dlp. A start refused even so asks again at
//! once as the visitor the refusal names, which starts keep from then on.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use lumtub_net::http;
use serde_json::Value;

/// The cookies every signed-out request carries.
pub(crate) const CONSENT: &str = "CONSENT=YES+cb; SOCS=CAI";
/// How long a visitor from the page is used before the page is opened again.
const KEEP: Duration = Duration::from_secs(30 * 60);
/// How long after the page named none it is tried again.
const RETRY: Duration = Duration::from_secs(5 * 60);
/// The page's cookies that name the visitor.
const COOKIES: [&str; 4] = [
    "VISITOR_INFO1_LIVE",
    "VISITOR_PRIVACY_METADATA",
    "YSC",
    "__Secure-ROLLOUT_TOKEN",
];

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Visitor {
    pub data: String,
    pub cookies: String,
}

impl Visitor {
    /// Puts this visitor on an InnerTube request's [headers] and [body].
    pub(crate) fn add(&self, headers: &mut Vec<(String, String)>, body: &mut Value) {
        headers.retain(|(k, _)| k != "X-Goog-Visitor-Id" && k != "Cookie");
        headers.push(("X-Goog-Visitor-Id".into(), self.data.clone()));
        headers.push(("Cookie".into(), self.cookies.clone()));
        if let Some(client) = body
            .pointer_mut("/context/client")
            .and_then(Value::as_object_mut)
        {
            client.insert("visitorData".into(), Value::String(self.data.clone()));
        }
    }
}

/// The page's visitor and when the page was opened.
static PAGE: Mutex<Option<(Instant, Option<Visitor>)>> = Mutex::new(None);
/// The visitor a refused start named, kept for starts from then on.
static PLAYING: Mutex<Option<Visitor>> = Mutex::new(None);
/// Starts that need the page at once share one request for it.
static OPENING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The visitor a start asks as: the one a refusal named, else the page's,
/// opening the page when it was not opened lately.
pub(crate) async fn for_start() -> Option<Visitor> {
    if let Some(own) = PLAYING.lock().ok()?.clone() {
        return Some(own);
    }
    of_page().await
}

/// The visitor a lookup for a list asks as: the page's, so that YouTube
/// tiring of the lookups leaves the one playback asks as alone; else, when
/// the page names none, the one an answer named.
pub(crate) async fn for_list() -> Option<Visitor> {
    let page = of_page().await;
    page.or_else(|| PLAYING.lock().expect("lock poisoned by a panic").clone())
}

/// The visitor YouTube's page names, opening it when it was not opened
/// lately.
async fn of_page() -> Option<Visitor> {
    if let Some(visitor) = from_page() {
        return visitor;
    }
    let _one = OPENING.lock().await;
    if let Some(visitor) = from_page() {
        return visitor;
    }
    let visitor = open_page().await;
    if let Ok(mut page) = PAGE.lock() {
        *page = Some((Instant::now(), visitor.clone()));
    }
    visitor
}

/// The visitor a start asks as now; none while the page has to be opened.
fn in_use() -> Option<Visitor> {
    let own = PLAYING.lock().expect("lock poisoned by a panic").clone();
    own.or_else(|| from_page().flatten())
}

/// [forget], unless another start already took a new visitor in the place
/// of [refused]: two starts at once would else each drop the other's.
pub(crate) fn forget_only(refused: Option<&Visitor>) {
    if in_use().as_ref() == refused {
        forget();
    }
}

/// Drops the visitors in use, so the next start opens the page for a new
/// one (`YoutubePlayerProbe.forgetVisitor`).
pub(crate) fn forget() {
    *PLAYING.lock().expect("lock poisoned by a panic") = None;
    *PAGE.lock().expect("lock poisoned by a panic") = None;
}

/// What the page opened lately named; none when it has to be opened.
fn from_page() -> Option<Option<Visitor>> {
    let (at, visitor) = PAGE.lock().ok()?.clone()?;
    let age = at.elapsed();
    (age < KEEP && (visitor.is_some() || age < RETRY)).then_some(visitor)
}

/// Keeps the visitor a refused start's answer named for the starts after
/// it; None when it names none or the same one.
pub(crate) fn from_refusal(answer: &Value, asked_as: Option<&Visitor>) -> Option<Visitor> {
    let data = answer.pointer("/responseContext/visitorData")?.as_str()?;
    if data.is_empty() || asked_as.is_some_and(|v| v.data == data) {
        return None;
    }
    let visitor = Visitor {
        data: data.to_owned(),
        cookies: CONSENT.to_owned(),
    };
    if let Ok(mut own) = PLAYING.lock() {
        *own = Some(visitor.clone());
    }
    Some(visitor)
}

/// Whether [answer] is YouTube taking the asker for a bot.
pub(crate) fn bot_check(answer: &Value) -> bool {
    let status = &answer["playabilityStatus"];
    status["status"] == "LOGIN_REQUIRED"
        && status["reason"].as_str().is_some_and(|r| r.contains("bot"))
}

/// Opens YouTube's page and reads the visitor it names.
async fn open_page() -> Option<Visitor> {
    let response = http::client()
        .get("https://www.youtube.com/")
        .header("User-Agent", crate::search::USER_AGENT)
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        )
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Cookie", CONSENT)
        .timeout(Duration::from_secs(15))
        .send()
        .await;
    let response = match response {
        Ok(response) => response,
        Err(_) => {
            crate::app_warn!("Could not open the YouTube page for visitor data");
            return None;
        }
    };
    let status = response.status().as_u16();
    let cookies: Vec<String> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|v| v.split(';').next())
        .filter(|pair| {
            COOKIES
                .iter()
                .any(|name| pair.starts_with(&format!("{name}=")))
        })
        .map(str::to_owned)
        .collect();
    let bytes = http::read_capped(response).await.unwrap_or_default();
    let page = String::from_utf8_lossy(&bytes);
    let Some(data) = data_in(&page) else {
        crate::app_warn!(
            "YouTube page gave no visitor data (HTTP {status}, {} characters)",
            page.len()
        );
        return None;
    };
    crate::app_debug!(
        "YouTube visitor from the page, with {} cookies",
        cookies.len()
    );
    Some(Visitor {
        data,
        cookies: std::iter::once(CONSENT.to_owned())
            .chain(cookies)
            .collect::<Vec<_>>()
            .join("; "),
    })
}

/// The visitor data a page or answer names (`"VISITOR_DATA":"…"` or
/// `"visitorData":"…"`), its JSON escapes read.
fn data_in(text: &str) -> Option<String> {
    ["\"VISITOR_DATA\"", "\"visitorData\""]
        .iter()
        .find_map(|key| {
            let after = &text[text.find(key)? + key.len()..];
            let after = after.trim_start().strip_prefix(':')?.trim_start();
            let rest = after.strip_prefix('"')?;
            let mut end = 0;
            let bytes = rest.as_bytes();
            while end < bytes.len() && bytes[end] != b'"' {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            let raw = rest.get(..end)?;
            let data: String = serde_json::from_str(&format!("\"{raw}\"")).ok()?;
            (10..=4000).contains(&data.len()).then_some(data)
        })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_visitor_data_is_read_from_a_page() {
        let page = r#"ytcfg.set({"VISITOR_DATA": "Cgt2aXNpdG9yXzEyMyiA%3D%3D", "X":1})"#;
        assert_eq!(data_in(page).as_deref(), Some("Cgt2aXNpdG9yXzEyMyiA%3D%3D"));
        assert_eq!(
            data_in(r#"{"visitorData":"CgtBQUFBQUFBQUFBQSiA\u003d"}"#).as_deref(),
            Some("CgtBQUFBQUFBQUFBQSiA=")
        );
        assert_eq!(data_in(r#"{"visitorData":"short"}"#), None);
        assert_eq!(data_in("no data"), None);
    }

    #[test]
    fn a_visitor_goes_on_the_request() {
        let mut headers = vec![("Cookie".to_owned(), "old".to_owned())];
        let mut body = json!({"context": {"client": {"clientName": "X"}}});
        let visitor = Visitor {
            data: "Cgt2aXNpdG9y".into(),
            cookies: format!("{CONSENT}; YSC=abc"),
        };
        visitor.add(&mut headers, &mut body);
        assert_eq!(body["context"]["client"]["visitorData"], "Cgt2aXNpdG9y");
        assert!(headers.contains(&("Cookie".to_owned(), format!("{CONSENT}; YSC=abc"))));
        assert_eq!(headers.iter().filter(|(k, _)| k == "Cookie").count(), 1);
    }

    #[test]
    fn a_refusal_names_the_visitor_to_ask_as() {
        let refusal = json!({
            "playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in to confirm you’re not a bot"},
            "responseContext": {"visitorData": "CgtOZXdWaXNpdG9y"}
        });
        assert!(bot_check(&refusal));
        let same = Visitor {
            data: "CgtOZXdWaXNpdG9y".into(),
            cookies: CONSENT.into(),
        };
        assert_eq!(from_refusal(&refusal, Some(&same)), None);
        assert_eq!(from_refusal(&refusal, None), Some(same.clone()));
        // Two starts whose streams would be cut short: the second leaves
        // the visitor the first took meanwhile.
        let old = Visitor {
            data: "CgtPbGRWaXNpdG9y".into(),
            cookies: CONSENT.into(),
        };
        forget_only(Some(&old));
        assert_eq!(in_use(), Some(same.clone()));
        forget_only(Some(&same));
        assert_ne!(in_use(), Some(same));
        assert!(!bot_check(&json!({"playabilityStatus": {"status": "OK"}})));
    }
}
