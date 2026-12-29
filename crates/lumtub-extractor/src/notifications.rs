//! The account's YouTube notifications (the bell), read with the browser
//! sign-in as the website reads them: the inbox page by page
//! (`notification/get_notification_menu`), the count not yet seen
//! (`notification/get_unseen_count`), and the record that one was opened
//! (`notification/record_interactions`), which marks it read.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::innertube::{at, text_of};
use crate::web_account::{Request, signed};
use lumtub_ffi::text;
use lumtub_net::http::{Item, post, runtime};

/// The most nodes and depth walked in one answer.
const MAX_NODES: usize = 200_000;
const MAX_DEPTH: usize = 64;

/// The most notifications taken from one page; the website shows about 20.
pub const MAX_NOTICES: usize = 200;

/// The most characters kept of a message or a time.
const MAX_TEXT: usize = 500;

/// The longest continuation or interaction token passed back to YouTube.
const MAX_TOKEN: usize = 8192;

/// The longest address kept for a picture or a link.
const MAX_URL: usize = 2048;

/// One notification as the bell's list shows it.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// YouTube's id of the notification; empty when it has none.
    pub id: String,
    /// What it says, such as "Channel uploaded: Title".
    pub message: String,
    /// When it came, as YouTube words it ("2 hours ago").
    pub sent: String,
    /// The sender's picture, an https address.
    pub avatar: Option<String>,
    /// The video's or post's picture, an https address.
    pub picture: Option<String>,
    /// Whether the user opened it before.
    pub read: bool,
    /// The youtube.com address it opens.
    pub link: Option<String>,
    /// The opaque record to send when it is opened, which marks it read.
    pub record: Option<String>,
}

/// One page of the inbox and the token for the next page.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inbox {
    pub notices: Vec<Notice>,
    pub more: Option<String>,
}

/// Whether [token] can go back to YouTube: a continuation or a record,
/// which are base64 with URL escapes. Linear in its length.
pub fn valid_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= MAX_TOKEN
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'=' | b'%' | b'.'))
}

/// The https address of a picture in a `{"thumbnails": [...]}` node: the
/// last, which is the largest.
fn picture(node: Option<&Value>) -> Option<String> {
    let url = node?
        .get("thumbnails")?
        .as_array()?
        .last()?
        .get("url")?
        .as_str()?;
    let url = match url.strip_prefix("//") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_owned(),
    };
    (url.starts_with("https://") && url.len() <= MAX_URL && !url.contains(char::is_whitespace))
        .then_some(url)
}

/// The youtube.com address [endpoint] opens: its web address when that is
/// a path on the site, else the video it plays.
pub fn link(endpoint: Option<&Value>) -> Option<String> {
    let endpoint = endpoint?;
    let path = at(endpoint, &["commandMetadata", "webCommandMetadata", "url"])
        .and_then(Value::as_str)
        .filter(|path| {
            path.starts_with('/')
                && !path.starts_with("//")
                && path.len() <= MAX_URL
                && !path.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\')
        });
    if let Some(path) = path {
        return Some(format!("https://www.youtube.com{path}"));
    }
    let id = at(endpoint, &["watchEndpoint", "videoId"]).and_then(Value::as_str)?;
    (id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| format!("https://www.youtube.com/watch?v={id}"))
}

fn short(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT).collect()
}

fn notice(renderer: &Value) -> Option<Notice> {
    let message = short(&text_of(renderer.get("shortMessage")));
    if message.is_empty() {
        return None;
    }
    let record = at(
        renderer,
        &[
            "recordClickEndpoint",
            "recordNotificationInteractionsEndpoint",
            "serializedInteractionsRequest",
        ],
    )
    .and_then(Value::as_str)
    .filter(|token| valid_token(token))
    .map(str::to_owned);
    let id = match renderer.get("notificationId") {
        Some(Value::String(id)) => id.chars().take(100).collect(),
        Some(Value::Number(id)) => id.to_string(),
        _ => String::new(),
    };
    Some(Notice {
        id,
        message,
        sent: short(&text_of(renderer.get("sentTimeText"))),
        avatar: picture(renderer.get("thumbnail")),
        picture: picture(renderer.get("videoThumbnail")),
        read: renderer
            .get("read")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        link: link(renderer.get("navigationEndpoint")),
        record,
    })
}

/// The notifications in a `notification/get_notification_menu` answer, the
/// first page or a later one, in its order, each once, and the token for
/// the next page. Linear in the answer, within [MAX_NODES], [MAX_DEPTH] and
/// [MAX_NOTICES].
pub fn inbox(answer: &Value) -> Inbox {
    let mut out = Inbox::default();
    let mut stack = vec![(answer, 0usize)];
    let mut visited = 0usize;
    while let Some((node, depth)) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES || depth > MAX_DEPTH || out.notices.len() >= MAX_NOTICES {
            break;
        }
        match node {
            Value::Object(map) => {
                if let Some(renderer @ Value::Object(_)) = map.get("notificationRenderer") {
                    if let Some(found) = notice(renderer)
                        && (found.id.is_empty() || !out.notices.iter().any(|n| n.id == found.id))
                    {
                        out.notices.push(found);
                    }
                    continue;
                }
                if let Some(renderer) = map.get("continuationItemRenderer") {
                    let token = at(
                        renderer,
                        &[
                            "continuationEndpoint",
                            "getNotificationMenuEndpoint",
                            "ctoken",
                        ],
                    )
                    .or_else(|| {
                        at(
                            renderer,
                            &["continuationEndpoint", "continuationCommand", "token"],
                        )
                    })
                    .and_then(Value::as_str)
                    .filter(|token| valid_token(token));
                    if let Some(token) = token {
                        out.more = Some(token.to_owned());
                    }
                    continue;
                }
                // Pushed in reverse so the walk keeps the answer's order.
                for value in map.values().rev() {
                    stack.push((value, depth + 1));
                }
            }
            Value::Array(list) => {
                for value in list.iter().rev() {
                    stack.push((value, depth + 1));
                }
            }
            _ => {}
        }
    }
    out
}

/// The count of notifications not yet seen in a
/// `notification/get_unseen_count` answer: at its top, or in an
/// `updateNotificationsUnseenCountAction`.
pub fn unseen(answer: &Value) -> Option<u32> {
    let count = answer.get("unseenCount").or_else(|| {
        answer
            .get("actions")?
            .as_array()?
            .iter()
            .take(100)
            .find_map(|action| {
                at(
                    action,
                    &["updateNotificationsUnseenCountAction", "unseenCount"],
                )
            })
    })?;
    count
        .as_u64()
        .or_else(|| count.as_str()?.trim().parse().ok())
        .map(|n| u32::try_from(n).unwrap_or(u32::MAX))
}

/// What Dart asks of the bell.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "action")]
enum Ask {
    /// The first page of the inbox, or the page after [more].
    Inbox { more: Option<String> },
    /// The count not yet seen.
    Unseen,
    /// The record of opening one notification.
    Read { record: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Asked {
    #[serde(flatten)]
    what: Ask,
    #[serde(default)]
    hl: String,
    #[serde(default)]
    language: String,
    client_version: String,
    /// The user opened the bell: Windows Hello may ask to open the sign-in.
    /// Counts and records never ask.
    #[serde(default)]
    ask: bool,
}

/// The InnerTube request for [asked], or why it cannot be made.
fn request(asked: Asked) -> Result<Request, String> {
    let ask = asked.ask && matches!(asked.what, Ask::Inbox { .. });
    let (endpoint, body) = match asked.what {
        Ask::Inbox { more: None } => (
            "notification/get_notification_menu",
            json!({"notificationsMenuRequestType": "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX"}),
        ),
        Ask::Inbox { more: Some(token) } if valid_token(&token) => (
            "notification/get_notification_menu",
            json!({
                "notificationsMenuRequestType": "NOTIFICATIONS_MENU_REQUEST_TYPE_INBOX",
                "ctoken": token,
            }),
        ),
        Ask::Unseen => ("notification/get_unseen_count", json!({})),
        Ask::Read { record } if valid_token(&record) => (
            "notification/record_interactions",
            json!({"serializedRecordNotificationInteractionsRequest": record}),
        ),
        Ask::Inbox { .. } | Ask::Read { .. } => return Err("bad token".into()),
    };
    Ok(Request {
        endpoint: endpoint.to_owned(),
        body,
        hl: asked.hl,
        language: asked.language,
        client_version: asked.client_version,
        ask,
    })
}

/// What a successful answer of [endpoint] posts back: the inbox page or
/// the count as JSON, nothing for a record.
fn answer_of(endpoint: &str, body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    match endpoint {
        "notification/get_notification_menu" => serde_json::to_string(&inbox(&value)).ok(),
        "notification/get_unseen_count" => Some(json!({"unseen": unseen(&value)}).to_string()),
        _ => None,
    }
}

async fn bell(port: i64, request: Request) {
    let endpoint = request.endpoint.clone();
    let items = match signed(request).await {
        Ok((status, body)) if (200..300).contains(&status) => {
            // Parsed here, off Dart's UI thread.
            let parsed = runtime()
                .spawn_blocking(move || answer_of(&endpoint, &body))
                .await
                .ok()
                .flatten();
            let mut items = vec![Item::Int(i64::from(status))];
            items.extend(parsed.map(Item::Text));
            items
        }
        Ok((status, _)) => vec![Item::Int(i64::from(status))],
        Err(unsent) => unsent.items(),
    };
    post(port, items);
}

/// Asks YouTube about the bell with the browser sign-in; [json] is
/// `{"action": "inbox", "more"?}`, `{"action": "unseen"}` or
/// `{"action": "read", "record"}`, with `"hl"`, `"language"`,
/// `"clientVersion"` and, for the inbox the user opened, `"ask": true`. Answers on [port] once: `[status, json]` with an
/// [Inbox] or `{"unseen"}` for a 2xx answer (no json for a record),
/// `[status]` for another status, `[-1]` signed out, `[-4]` Windows Hello
/// was closed, or `[-3, why]`. Returns false, posting nothing, when [json]
/// cannot be read. Any thread may call it; the work runs on the core's
/// runtime, and Dart closes its port to stop listening.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8, read before this returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_web_notifications(
    port: i64,
    json: *const u8,
    length: usize,
) -> bool {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(asked) = serde_json::from_str::<Asked>(unsafe { text(json, length) }) else {
        return false;
    };
    match request(asked) {
        Ok(request) => {
            runtime().spawn(bell(port, request));
        }
        Err(why) => {
            post(port, vec![Item::Int(-3), Item::Text(why)]);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer(id: &str, read: bool) -> Value {
        json!({"notificationRenderer": {
            "thumbnail": {"thumbnails": [{"url": "https://yt3.ggpht.com/a=s48"},
                                         {"url": "https://yt3.ggpht.com/a=s88"}]},
            "videoThumbnail": {"thumbnails": [{"url": "//i.ytimg.com/vi/dQw4w9WgXcQ/hq.jpg"}]},
            "shortMessage": {"simpleText": "Channel uploaded: A title"},
            "sentTimeText": {"simpleText": "2 hours ago"},
            "navigationEndpoint": {
                "commandMetadata": {"webCommandMetadata": {"url": "/watch?v=dQw4w9WgXcQ"}},
                "watchEndpoint": {"videoId": "dQw4w9WgXcQ"}
            },
            "recordClickEndpoint": {"recordNotificationInteractionsEndpoint":
                {"serializedInteractionsRequest": "CAEQAhgD"}},
            "read": read,
            "notificationId": id
        }})
    }

    #[test]
    fn reads_the_first_page_in_order() {
        let answer = json!({"actions": [{"openPopupAction": {"popup": {"multiPageMenuRenderer": {
            "sections": [{"multiPageMenuNotificationSectionRenderer": {"items": [
                renderer("1", false),
                renderer("2", true),
                renderer("1", false),
                {"continuationItemRenderer": {"continuationEndpoint":
                    {"getNotificationMenuEndpoint": {"ctoken": "next_page%3D"}}}}
            ]}}]
        }}}}]});
        let page = inbox(&answer);
        assert_eq!(page.notices.len(), 2);
        assert_eq!(page.notices[0].id, "1");
        assert!(!page.notices[0].read);
        assert!(page.notices[1].read);
        assert_eq!(page.notices[0].message, "Channel uploaded: A title");
        assert_eq!(page.notices[0].sent, "2 hours ago");
        assert_eq!(
            page.notices[0].avatar.as_deref(),
            Some("https://yt3.ggpht.com/a=s88")
        );
        assert_eq!(
            page.notices[0].picture.as_deref(),
            Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hq.jpg")
        );
        assert_eq!(
            page.notices[0].link.as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );
        assert_eq!(page.notices[0].record.as_deref(), Some("CAEQAhgD"));
        assert_eq!(page.more.as_deref(), Some("next_page%3D"));
    }

    #[test]
    fn reads_a_later_page() {
        let answer = json!({"actions": [{"appendContinuationItemsAction": {
            "continuationItems": [renderer("7", false)]
        }}]});
        let page = inbox(&answer);
        assert_eq!(page.notices.len(), 1);
        assert_eq!(page.more, None);
    }

    #[test]
    fn links_stay_on_youtube() {
        let to = |url: &str| {
            link(Some(
                &json!({"commandMetadata": {"webCommandMetadata": {"url": url}}}),
            ))
        };
        assert_eq!(
            to("/post/UgkxAbc").as_deref(),
            Some("https://www.youtube.com/post/UgkxAbc")
        );
        assert_eq!(to("//evil.example/x"), None);
        assert_eq!(to("https://evil.example/x"), None);
        assert_eq!(to("/watch?v=a b"), None);
        assert_eq!(to("/\\evil.example"), None);
        assert_eq!(
            link(Some(&json!({"watchEndpoint": {"videoId": "dQw4w9WgXcQ"}}))).as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );
        assert_eq!(
            link(Some(&json!({"watchEndpoint": {"videoId": "../x"}}))),
            None
        );
    }

    #[test]
    fn skips_what_is_not_a_notice() {
        let answer = json!([
            {"notificationRenderer": {"shortMessage": {"simpleText": "  "}}},
            {"notificationRenderer": {"shortMessage": {"runs": [{"text": "Hi"}]},
                                      "thumbnail": {"thumbnails": [{"url": "http://x/y"}]},
                                      "recordClickEndpoint": {"recordNotificationInteractionsEndpoint":
                                          {"serializedInteractionsRequest": "bad token!"}}}},
            {"continuationItemRenderer": {"continuationEndpoint":
                {"getNotificationMenuEndpoint": {"ctoken": "a b"}}}}
        ]);
        let page = inbox(&answer);
        assert_eq!(page.notices.len(), 1);
        assert_eq!(page.notices[0].avatar, None);
        assert_eq!(page.notices[0].record, None);
        assert_eq!(page.more, None);
    }

    #[test]
    fn bounds_a_huge_answer() {
        let items: Vec<Value> = (0..MAX_NOTICES + 50)
            .map(|i| renderer(&i.to_string(), false))
            .collect();
        assert_eq!(inbox(&json!(items)).notices.len(), MAX_NOTICES);
        let mut deep = json!({});
        for _ in 0..(MAX_DEPTH + 10) {
            deep = json!({"a": deep});
        }
        assert_eq!(inbox(&deep), Inbox::default());
    }

    #[test]
    fn reads_the_unseen_count() {
        assert_eq!(unseen(&json!({"unseenCount": 3})), Some(3));
        assert_eq!(
            unseen(&json!({"actions": [{"updateNotificationsUnseenCountAction":
                {"unseenCount": 12, "timeoutMs": 1800000}}]})),
            Some(12)
        );
        assert_eq!(unseen(&json!({"unseenCount": "5"})), Some(5));
        assert_eq!(unseen(&json!({"unseenCount": -1})), None);
        assert_eq!(unseen(&json!({})), None);
        assert_eq!(unseen(&json!({"unseenCount": 1u64 << 40})), Some(u32::MAX));
    }

    #[test]
    fn builds_only_valid_requests() {
        let asked = |text: &str| request(serde_json::from_str(text).expect("valid json"));
        let first = asked(r#"{"action":"inbox","clientVersion":"2"}"#).expect("inbox");
        assert_eq!(first.endpoint, "notification/get_notification_menu");
        assert_eq!(first.body.get("ctoken"), None);
        assert!(!first.ask);
        let opened = asked(r#"{"action":"inbox","ask":true,"clientVersion":"2"}"#).expect("ask");
        assert!(opened.ask);
        let counted = asked(r#"{"action":"unseen","ask":true,"clientVersion":"2"}"#).expect("n");
        assert!(!counted.ask);
        let next = asked(r#"{"action":"inbox","more":"abc","clientVersion":"2"}"#).expect("more");
        assert_eq!(next.body["ctoken"], "abc");
        let read = asked(r#"{"action":"read","record":"CAE=","clientVersion":"2"}"#).expect("read");
        assert_eq!(read.endpoint, "notification/record_interactions");
        assert_eq!(
            read.body["serializedRecordNotificationInteractionsRequest"],
            "CAE="
        );
        assert!(asked(r#"{"action":"read","record":"a\"b","clientVersion":"2"}"#).is_err());
        assert!(asked(r#"{"action":"inbox","more":"","clientVersion":"2"}"#).is_err());
        assert_eq!(
            asked(r#"{"action":"unseen","clientVersion":"2"}"#)
                .expect("unseen")
                .endpoint,
            "notification/get_unseen_count"
        );
        assert!(
            serde_json::from_str::<Asked>(r#"{"action":"delete","clientVersion":"2"}"#).is_err()
        );
    }

    #[test]
    fn answers_carry_json() {
        assert_eq!(
            answer_of("notification/get_unseen_count", br#"{"unseenCount":2}"#).as_deref(),
            Some(r#"{"unseen":2}"#)
        );
        assert_eq!(answer_of("notification/record_interactions", b"{}"), None);
        assert_eq!(
            answer_of("notification/get_notification_menu", b"not json"),
            None
        );
        let page = answer_of("notification/get_notification_menu", b"{}").expect("page");
        assert_eq!(page, r#"{"notices":[],"more":null}"#);
    }
}
