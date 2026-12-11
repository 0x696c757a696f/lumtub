//! A channel's posts tab and community post pages: the `ytInitialData` a
//! YouTube page embeds, the posts in it or in a browse response, and a post
//! page's comment section token.

use serde::Serialize;
use serde_json::Value;
use std::os::raw::c_char;

use crate::comments::{Rating, button_rating, display, find_string, https, plain_text, token};
use crate::innertube::at;
use crate::taste::{give_json, outside};

/// The `ytInitialData` object embedded in a YouTube page.
pub fn initial_data(html: &str) -> Option<Value> {
    let marker = ["var ytInitialData", "window[\"ytInitialData\"]"]
        .iter()
        .filter_map(|m| html.find(m).map(|at| (at, m.len())))
        .min()?;
    let after = html[marker.0 + marker.1..].trim_start();
    let after = after.strip_prefix('=')?.trim_start();
    let start = html.len() - after.len();
    let bytes = html.as_bytes();
    let (mut depth, mut in_string, mut i) = (0usize, false, html[start..].find('{')? + start);
    let open = i;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_string => i += 1,
            b'"' => in_string = !in_string,
            b'{' if !in_string => depth += 1,
            b'}' if !in_string => {
                depth -= 1;
                if depth == 0 {
                    return serde_json::from_str(&html[open..=i]).ok();
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[derive(Serialize, Debug, PartialEq)]
pub struct AttachedVideo {
    pub id: String,
    pub title: String,
    pub channel: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Post {
    pub id: String,
    pub text: String,
    pub published: String,
    pub likes: String,
    pub comments: String,
    pub images: Vec<String>,
    pub video: Option<AttachedVideo>,
    pub poll: Vec<String>,
    /// The poll's choices with their votes, in pages loaded signed in.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<PollChoice>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub votes: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<Rating>,
}

/// A poll choice; [select] and [deselect] are the comment actions that
/// vote for it and take the vote back.
#[derive(Serialize, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PollChoice {
    pub text: String,
    pub selected: bool,
    /// The share of votes, 0 to 1, once the user voted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub percent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub select: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deselect: Option<String>,
}

#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Page {
    pub posts: Vec<Post>,
    pub continuation: Option<String>,
}

fn image(renderer: Option<&Value>) -> Option<String> {
    https(
        at(renderer?, &["image", "thumbnails"])?
            .as_array()?
            .last()?
            .get("url"),
    )
}

fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn post(post: &Value) -> Option<Post> {
    let id = post.get("postId").map(display).unwrap_or_default();
    if id.is_empty() {
        return None;
    }
    let attachment = post.get("backstageAttachment").filter(|v| !v.is_null());
    let of = |path: &[&str]| attachment.and_then(|a| at(a, path));
    let mut images: Vec<String> = image(of(&["backstageImageRenderer"])).into_iter().collect();
    if let Some(Value::Array(multi)) = of(&["postMultiImageRenderer", "images"]) {
        images.extend(
            multi
                .iter()
                .filter_map(|item| image(item.get("backstageImageRenderer"))),
        );
    }
    let video = of(&["videoRenderer"]).and_then(|renderer| {
        let id = renderer
            .get("videoId")?
            .as_str()
            .filter(|id| is_video_id(id))?
            .to_owned();
        let length = plain_text(renderer.get("lengthText"));
        let parts: Option<Vec<u32>> = length.split(':').map(|n| n.parse().ok()).collect();
        Some(AttachedVideo {
            id,
            title: plain_text(renderer.get("title")),
            channel: plain_text(renderer.get("ownerText")),
            duration: parts.and_then(|parts| {
                parts
                    .iter()
                    .try_fold(0u32, |total, &n| total.checked_mul(60)?.checked_add(n))
            }),
        })
    });
    let poll = match of(&["pollRenderer", "choices"]) {
        Some(Value::Array(choices)) => choices
            .iter()
            .map(|c| plain_text(c.get("text")))
            .filter(|t| !t.is_empty())
            .collect(),
        _ => Vec::new(),
    };
    let action = |choice: &Value, key: &str| choice.get(key).and_then(|e| find_string(e, "action"));
    let choices: Vec<PollChoice> = match of(&["pollRenderer", "choices"]) {
        Some(Value::Array(choices)) => choices
            .iter()
            .map(|c| PollChoice {
                text: plain_text(c.get("text")),
                selected: c.get("selected") == Some(&Value::Bool(true)),
                ratio: c.get("voteRatio").and_then(Value::as_f64),
                percent: plain_text(c.get("votePercentage")),
                select: action(c, "selectServiceEndpoint"),
                deselect: action(c, "deselectServiceEndpoint"),
            })
            .filter(|c| !c.text.is_empty())
            .collect(),
        _ => Vec::new(),
    };
    let votable = choices.iter().any(|c| c.select.is_some());
    Some(Post {
        id,
        text: plain_text(post.get("contentText")),
        published: plain_text(post.get("publishedTimeText")),
        likes: plain_text(post.get("voteCount")),
        comments: plain_text(at(
            post,
            &[
                "actionButtons",
                "commentActionButtonsRenderer",
                "replyButton",
                "buttonRenderer",
                "text",
            ],
        )),
        images,
        video,
        poll,
        choices: if votable { choices } else { Vec::new() },
        votes: plain_text(of(&["pollRenderer", "totalVotes"])),
        rating: button_rating(at(post, &["actionButtons", "commentActionButtonsRenderer"])),
    })
}

/// Posts and the continuation token anywhere in a browse response or
/// `ytInitialData`. The tree is walked instead of followed by path, so
/// layout changes around the posts do not break reading them.
pub fn page(data: &Value) -> Page {
    fn walk(node: &Value, page: &mut Page) {
        match node {
            Value::Array(list) => {
                for child in list {
                    walk(child, page);
                }
            }
            Value::Object(map) => {
                if let Some(renderer) = map
                    .get("backstagePostRenderer")
                    .filter(|v| !v.is_null())
                    .or_else(|| map.get("postRenderer"))
                    .filter(|v| v.is_object())
                {
                    if let Some(found) = post(renderer)
                        && !page.posts.iter().any(|p| p.id == found.id)
                    {
                        page.posts.push(found);
                    }
                    return;
                }
                if let Some(Value::String(token)) = at(
                    node,
                    &[
                        "continuationItemRenderer",
                        "continuationEndpoint",
                        "continuationCommand",
                        "token",
                    ],
                ) {
                    page.continuation = Some(token.clone());
                }
                for value in map.values() {
                    if value.is_object() || value.is_array() {
                        walk(value, page);
                    }
                }
            }
            _ => {}
        }
    }
    let mut page = Page::default();
    walk(data, &mut page);
    page
}

/// The comment section's continuation token in a page's `ytInitialData`.
pub fn section_token(data: &Value) -> Option<String> {
    match data {
        Value::Array(list) => list.iter().find_map(section_token),
        Value::Object(map) => {
            if let Some(section) = map.get("itemSectionRenderer").filter(|v| v.is_object())
                && section.get("sectionIdentifier").and_then(Value::as_str)
                    == Some("comment-item-section")
            {
                return token(section.get("contents"));
            }
            map.values()
                .filter(|v| v.is_object() || v.is_array())
                .find_map(section_token)
        }
        _ => None,
    }
}

/// [page] of a browse response, or of the `ytInitialData` of the HTML page
/// [body], as JSON; null when there is neither.
///
/// # Safety
/// [body] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_youtube_posts(body: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `body` points to `length` readable bytes, per this function's `# Safety`.
    let body = unsafe { outside(body, length) };
    let data = if body.trim_start().starts_with('{') {
        serde_json::from_str(body).ok()
    } else {
        initial_data(body)
    };
    data.map_or(std::ptr::null_mut(), |data| give_json(&page(&data)))
}

/// The comment section token of a community post's HTML page, as a JSON
/// string or null.
///
/// # Safety
/// [html] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_youtube_post_comments(
    html: *const u8,
    length: usize,
) -> *mut c_char {
    // SAFETY: `html` points to `length` readable bytes, per this function's `# Safety`.
    give_json(&initial_data(unsafe { outside(html, length) }).and_then(|data| section_token(&data)))
}

/// What a channel's or a post's HTML page says besides its posts: the
/// channel that wrote the post (the first author link, with the name
/// before it) and the client settings later pages are asked with.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageFacts {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_id: Option<String>,
    pub author_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visitor_data: Option<String>,
}

/// How far around the author link its id and name are looked for, in
/// characters.
const AUTHOR_REACH: usize = 2000;

/// The byte offset [count] characters after [at] in [text], or its end.
fn chars_after(text: &str, at: usize, count: usize) -> usize {
    text[at..]
        .char_indices()
        .nth(count)
        .map_or(text.len(), |(offset, _)| at + offset)
}

/// The byte offset [count] characters before [at] in [text], or 0.
fn chars_before(text: &str, at: usize, count: usize) -> usize {
    text[..at]
        .char_indices()
        .rev()
        .nth(count.saturating_sub(1))
        .map_or(0, |(offset, _)| offset)
}

/// [PageFacts] of [html]. Linear in its length.
pub fn page_facts(html: &str) -> PageFacts {
    use regex::Regex;
    use std::sync::LazyLock;
    static CHANNEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#""browseId":"(UC[A-Za-z0-9_-]{22})""#).expect("a constant pattern compiles")
    });
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#""authorText":\{"runs":\[\{"text":"((?:[^"\\]|\\.)*)""#)
            .expect("a constant pattern compiles")
    });
    static SETTING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#""(INNERTUBE_API_KEY|INNERTUBE_CLIENT_VERSION|VISITOR_DATA)":"([^"]+)""#)
            .expect("a constant pattern compiles")
    });
    let mut facts = PageFacts::default();
    if let Some(at) = html.find("\"authorEndpoint\"") {
        let near = &html[at..chars_after(html, at, AUTHOR_REACH)];
        facts.author_id = CHANNEL
            .captures(near)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_owned());
        if facts.author_id.is_some() {
            let before = &html[chars_before(html, at, AUTHOR_REACH)..at];
            facts.author_name = NAME
                .captures_iter(before)
                .last()
                .and_then(|c| c.get(1))
                .and_then(|m| serde_json::from_str(&format!("\"{}\"", m.as_str())).ok())
                .unwrap_or_default();
        }
    }
    for setting in SETTING.captures_iter(html) {
        let slot = match &setting[1] {
            "INNERTUBE_API_KEY" => &mut facts.api_key,
            "INNERTUBE_CLIENT_VERSION" => &mut facts.client_version,
            _ => &mut facts.visitor_data,
        };
        if slot.is_none() {
            *slot = Some(setting[2].to_owned());
        }
    }
    facts
}

/// [page_facts] for Dart. Free the text with `lumtub_string_free`.
///
/// It keeps no state: any thread may call it, and the answer is the caller's.
///
/// # Safety
/// [html] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_post_page_facts(html: *const u8, length: usize) -> *mut c_char {
    // SAFETY: The caller passes `html` pointing at `length` readable bytes, per this function's
    // `# Safety`.
    give_json(&page_facts(unsafe { outside(html, length) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_the_initial_data() {
        let html = r#"<script>var ytInitialData = {"a":"};{","b":{"c":1},"d":"\"}"};</script>"#;
        assert_eq!(
            initial_data(html),
            Some(json!({"a": "};{", "b": {"c": 1}, "d": "\"}"}))
        );
        assert_eq!(
            initial_data(r#"window["ytInitialData"]={"x":[1]};"#),
            Some(json!({"x": [1]}))
        );
        assert_eq!(initial_data("<html></html>"), None);
    }

    #[test]
    fn reads_posts_and_the_next_token() {
        let data = json!({"contents": [
            {"backstagePostThreadRenderer": {"post": {"backstagePostRenderer": {
                "postId": "P1",
                "contentText": {"runs": [{"text": "你好 "}, {"text": "世界"}]},
                "publishedTimeText": {"runs": [{"text": "3天前"}]},
                "voteCount": {"simpleText": "12"},
                "actionButtons": {"commentActionButtonsRenderer": {"replyButton": {"buttonRenderer": {"text": {"simpleText": "4"}}}}},
                "backstageAttachment": {"postMultiImageRenderer": {"images": [
                    {"backstageImageRenderer": {"image": {"thumbnails": [{"url": "//small"}, {"url": "//yt3.ggpht.com/big"}]}}},
                    {"backstageImageRenderer": {"image": {"thumbnails": [{"url": "http://insecure"}]}}}
                ]}}
            }}}},
            {"postRenderer": {"postId": "P2", "backstageAttachment": {"videoRenderer": {
                "videoId": "dQw4w9WgXcQ", "title": {"runs": [{"text": "视频"}]}, "ownerText": {"runs": [{"text": "频道"}]}, "lengthText": {"simpleText": "1:02:03"}
            }}}},
            {"postRenderer": {"postId": "P3", "backstageAttachment": {"pollRenderer": {"choices": [{"text": {"runs": [{"text": "是"}]}}, {"text": {}}]}}}},
            {"postRenderer": {"postId": "P1"}},
            {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "NEXT"}}}}
        ]});
        let page = page(&data);
        assert_eq!(page.continuation.as_deref(), Some("NEXT"));
        assert_eq!(page.posts.len(), 3);
        let first = &page.posts[0];
        assert_eq!(
            (
                first.text.as_str(),
                first.published.as_str(),
                first.likes.as_str(),
                first.comments.as_str()
            ),
            ("你好 世界", "3天前", "12", "4")
        );
        assert_eq!(first.images, ["https://yt3.ggpht.com/big"]);
        assert_eq!(
            page.posts[1].video,
            Some(AttachedVideo {
                id: "dQw4w9WgXcQ".into(),
                title: "视频".into(),
                channel: "频道".into(),
                duration: Some(3723)
            })
        );
        assert_eq!(page.posts[2].poll, ["是"]);
        assert!(page.posts[2].choices.is_empty());
    }

    #[test]
    fn reads_a_poll_that_can_be_voted_in() {
        let vote = |action: &str| json!({"commandExecutorCommand": {"commands": [{"performCommentActionEndpoint": {"action": action}}]}});
        let data = json!({"contents": [{"postRenderer": {"postId": "P", "backstageAttachment": {"pollRenderer": {
            "totalVotes": {"simpleText": "1.2K 票"},
            "choices": [
                {"text": {"runs": [{"text": "是"}]}, "selected": true, "voteRatio": 0.75, "votePercentage": {"simpleText": "75%"}, "selectServiceEndpoint": vote("S1"), "deselectServiceEndpoint": vote("D1")},
                {"text": {"runs": [{"text": "否"}]}, "selected": false, "selectServiceEndpoint": vote("S2"), "deselectServiceEndpoint": vote("D2")}
            ]
        }}}}]});
        let post = &page(&data).posts[0];
        assert_eq!(post.votes, "1.2K 票");
        assert_eq!(
            post.choices[0],
            PollChoice {
                text: "是".into(),
                selected: true,
                ratio: Some(0.75),
                percent: "75%".into(),
                select: Some("S1".into()),
                deselect: Some("D1".into())
            }
        );
        assert_eq!(
            (post.choices[1].selected, post.choices[1].select.as_deref()),
            (false, Some("S2"))
        );
    }

    #[test]
    fn finds_the_comment_section_of_a_post_page() {
        let continuation = |token: &str| json!({"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": token}}}});
        let data = json!({"contents": [
            {"itemSectionRenderer": {"sectionIdentifier": "other", "contents": [continuation("NO")]}},
            {"itemSectionRenderer": {"sectionIdentifier": "comment-item-section", "contents": [continuation("POST-COMMENTS")]}}
        ]});
        assert_eq!(section_token(&data).as_deref(), Some("POST-COMMENTS"));
        assert_eq!(section_token(&json!({})), None);
    }

    #[test]
    fn page_facts_find_the_author_and_settings() {
        let html = r#"{"INNERTUBE_API_KEY":"key","VISITOR_DATA":"v1"}"authorText":{"runs":[{"text":"Old"}]}x"authorText":{"runs":[{"text":"Tom \u0026 \"J\""}]}"authorEndpoint":{"browseEndpoint":{"browseId":"UCaaaaaaaaaaaaaaaaaaaaaa"}}"VISITOR_DATA":"v2""#;
        let facts = page_facts(html);
        assert_eq!(facts.author_id.as_deref(), Some("UCaaaaaaaaaaaaaaaaaaaaaa"));
        assert_eq!(facts.author_name, "Tom & \"J\"");
        assert_eq!(facts.api_key.as_deref(), Some("key"));
        assert_eq!(facts.visitor_data.as_deref(), Some("v1"));
        assert_eq!(facts.client_version, None);
        assert_eq!(page_facts("é\"authorEndpoint\"é"), PageFacts::default());
        assert_eq!(chars_before("ééé", 4, 1), 2);
        assert_eq!(chars_before("ééé", 4, 9), 0);
        assert_eq!(chars_after("ééé", 2, 1), 4);
    }
}
