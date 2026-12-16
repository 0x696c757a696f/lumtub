//! What Wander's collections page and pool page show and change, as the
//! Flutter app's (lib/ui/wander/wander_collections_page.dart): the
//! collections turned on or off, added, updated and removed through the
//! core's store, a collection looked at before it is added, the favourites
//! written out as one to share, and how the pool is spread.

use lumtub_core::{wander, wander_store};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::wander::{BUILT_IN, WAYS, blocking, choices, core, open, strings};

/// Most groups of one dimension the pool page lists.
const MOST_SHARES: usize = 30;
/// Most videos written into a shared collection.
const MOST_SHARED: usize = 500;
/// The dimensions the pool page lists, in its order.
const GROUPS: [&str; 6] = [
    "languages",
    "topics",
    "regions",
    "decades",
    "sources",
    "heats",
];

/// A collection built into Lumtub.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderBuiltIn {
    pub id: String,
    pub title: String,
    pub author: String,
    pub videos: f64,
    pub enabled: bool,
}

/// A collection the user added: from a file, or subscribed to at an address.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderAdded {
    pub id: String,
    pub title: String,
    pub author: String,
    pub videos: f64,
    /// The host it is subscribed at; the file name it was imported from
    /// when it has no address.
    pub place: String,
    /// The address it is subscribed at; empty for one imported from a file.
    pub url: String,
    pub enabled: bool,
    pub related: Vec<WanderRelated>,
}

/// Another collection a curator recommends.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderRelated {
    pub url: String,
    pub title: String,
    /// Its host and the curator's note.
    pub detail: String,
}

/// The collections as the page lists them.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderCollections {
    pub built_in: Vec<WanderBuiltIn>,
    pub sources: Vec<WanderAdded>,
    /// The most collections the user may add.
    pub max_sources: f64,
    /// Why a collection was not read; empty when all were.
    pub problems: Vec<String>,
    /// The rule picks follow: `pure`, `diverse` or `free`.
    pub mode: String,
}

/// A collection checked and waiting to be added, or why it cannot be.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderPreview {
    pub error: String,
    pub text: String,
    pub url: String,
    pub origin: String,
    pub etag: String,
    pub last_modified: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub videos: f64,
    pub host: String,
}

/// The collections after asking the servers for newer versions.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderRefreshed {
    pub collections: WanderCollections,
    /// What went wrong, one line for each; empty when all went well.
    pub failed: Vec<String>,
}

/// How many of the pool's videos are in a group, and the chance the next
/// pick lands in it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderShare {
    pub key: String,
    pub chance: f64,
    pub count: f64,
}

/// One dimension's groups, the likeliest first.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderGroup {
    /// `languages`, `topics`, `regions`, `decades`, `sources` or `heats`.
    pub kind: String,
    pub shares: Vec<WanderShare>,
}

/// What the pool holds and the chance of each group at the next pick.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct WanderPool {
    pub videos: f64,
    pub languages: f64,
    pub channels: f64,
    pub collections: f64,
    pub groups: Vec<WanderGroup>,
}

fn text(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn number(value: &Value, pointer: &str) -> f64 {
    value
        .pointer(pointer)
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

/// The host of address [url], empty when it has none.
fn host(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}

fn related(summary: &Value) -> Vec<WanderRelated> {
    let listed = summary.get("related").and_then(Value::as_array);
    listed
        .into_iter()
        .flatten()
        .map(|r| {
            let url = text(r, "/url");
            let title = text(r, "/title");
            let note = text(r, "/note");
            let place = host(&url);
            let mut detail = vec![if place.is_empty() { url.clone() } else { place }];
            detail.extend(Some(note).filter(|n| !n.is_empty()));
            WanderRelated {
                title: if title.is_empty() { url.clone() } else { title },
                detail: detail.join(" · "),
                url,
            }
        })
        .collect()
}

/// The core's view as the page lists it.
fn collections(view: &Value) -> WanderCollections {
    let listed = |key: &str| {
        view.get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let built = listed("built_in");
    WanderCollections {
        built_in: BUILT_IN
            .iter()
            .filter_map(|(id, _)| built.iter().find(|b| text(b, "/id") == *id))
            .map(|b| WanderBuiltIn {
                id: text(b, "/id"),
                title: text(b, "/collection/title"),
                author: text(b, "/collection/author"),
                videos: number(b, "/collection/videos"),
                enabled: b.get("enabled").and_then(Value::as_bool) != Some(false),
            })
            .collect(),
        sources: listed("sources")
            .iter()
            .map(|s| {
                let url = text(s, "/url");
                WanderAdded {
                    id: text(s, "/id"),
                    title: text(s, "/collection/title"),
                    author: text(s, "/collection/author"),
                    videos: number(s, "/collection/videos"),
                    place: if url.is_empty() {
                        text(s, "/origin")
                    } else {
                        host(&url)
                    },
                    url,
                    enabled: s.get("enabled").and_then(Value::as_bool) != Some(false),
                    related: s.get("collection").map(related).unwrap_or_default(),
                }
            })
            .collect(),
        max_sources: number(view, "/max_sources"),
        problems: strings(view.get("problems")),
        mode: text(view, "/mode/kind"),
    }
}

/// The view in core answer [answer], or why the core refused.
fn changed(answer: &Value) -> Result<WanderCollections, String> {
    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.to_owned()),
        None if answer.is_null() => Err("Wander is not open".to_owned()),
        None => Ok(collections(answer)),
    }
}

fn checked(
    text_: String,
    url: String,
    origin: String,
    etag: String,
    last_modified: String,
) -> WanderPreview {
    let answer = core(wander::lumtub_wander_check, &json!({ "text": text_ }));
    if let Some(error) = answer.get("error").and_then(Value::as_str) {
        return WanderPreview {
            error: error.to_owned(),
            ..WanderPreview::default()
        };
    }
    let collection = answer.get("collection").unwrap_or(&Value::Null);
    WanderPreview {
        title: text(collection, "/title"),
        author: text(collection, "/author"),
        description: text(collection, "/description"),
        videos: collection
            .get("entries")
            .and_then(Value::as_array)
            .map_or(0.0, |e| e.len() as f64),
        host: host(&url),
        text: text_,
        url,
        origin,
        etag,
        last_modified,
        error: String::new(),
    }
}

/// Checks [text], a collection's file, named [origin].
pub(crate) async fn check(text: String, origin: String) -> WanderPreview {
    blocking(move || checked(text, String::new(), origin, String::new(), String::new()))
        .await
        .unwrap_or_default()
}

/// Fetches the collection at [url] to look at; nothing is kept.
pub(crate) async fn look(url: String) -> WanderPreview {
    let work = move || {
        let url = url.trim().to_owned();
        let answer = core(
            lumtub_core::wander_fetch::lumtub_wander_fetch,
            &json!({ "url": url }),
        );
        if let Some(error) = answer.get("error").and_then(Value::as_str) {
            return WanderPreview {
                error: error.to_owned(),
                ..WanderPreview::default()
            };
        }
        if text(&answer, "/status") != "ok" {
            return WanderPreview {
                error: "the server sent nothing".to_owned(),
                ..WanderPreview::default()
            };
        }
        checked(
            text(&answer, "/text"),
            url,
            String::new(),
            text(&answer, "/etag"),
            text(&answer, "/last_modified"),
        )
    };
    blocking(work).await.unwrap_or_default()
}

/// The collections, for the page.
pub(crate) async fn list() -> Result<WanderCollections, String> {
    blocking(|| changed(&open()))
        .await
        .unwrap_or_else(|| Err("Wander is not open".to_owned()))
}

/// Changes the store with core call [call] asking [ask]; the view after it.
pub(crate) async fn change(
    call: crate::wander::CoreCall,
    ask: Value,
) -> Result<WanderCollections, String> {
    let work = move || {
        if open().is_null() {
            return Err("Wander is not open".to_owned());
        }
        changed(&core(call, &ask))
    };
    blocking(work)
        .await
        .unwrap_or_else(|| Err("Wander is not open".to_owned()))
}

/// Adds a collection looked at.
pub(crate) async fn add(preview: WanderPreview) -> Result<WanderCollections, String> {
    change(
        wander_store::lumtub_wander_add,
        json!({
            "text": preview.text,
            "url": preview.url,
            "origin": preview.origin,
            "etag": preview.etag,
            "last_modified": preview.last_modified,
        }),
    )
    .await
}

/// Asks the servers of [ids] for newer versions.
pub(crate) async fn refresh(ids: Vec<String>) -> Result<WanderRefreshed, String> {
    let work = move || {
        if open().is_null() {
            return Err("Wander is not open".to_owned());
        }
        let answer = core(wander_store::lumtub_wander_refresh, &json!({ "ids": ids }));
        let view = answer.get("view").unwrap_or(&answer);
        Ok(WanderRefreshed {
            collections: changed(view)?,
            failed: strings(answer.get("failed")),
        })
    };
    blocking(work)
        .await
        .unwrap_or_else(|| Err("Wander is not open".to_owned()))
}

/// Reads the feeds of the channels the collections follow, when due; how
/// many were read.
pub(crate) async fn follow() -> f64 {
    let work = || {
        if open().is_null() {
            return 0.0;
        }
        number(
            &core(wander_store::lumtub_wander_follow, &json!({})),
            "/read",
        )
    };
    blocking(work).await.unwrap_or(0.0)
}

/// Writes the videos in [videos], a JSON list of `{id, title, channel,
/// channelId}`, as a collection to share in the download folder; its path.
pub(crate) async fn export(
    title: String,
    author: String,
    description: String,
    videos: String,
    today: String,
) -> Result<String, String> {
    let listed: Vec<Value> = serde_json::from_str(&videos).map_err(|e| e.to_string())?;
    let entries: Vec<Value> = listed
        .iter()
        .take(MOST_SHARED)
        .map(|v| {
            let id = text(v, "/id");
            let title = text(v, "/title");
            let mut entry = json!({
                "video_id": id,
                "title": if title.is_empty() { &id } else { &title },
            });
            for (key, name) in [("channel", "/channel"), ("channel_id", "/channelId")] {
                let value = text(v, name);
                if !value.is_empty() {
                    entry[key] = value.into();
                }
            }
            entry
        })
        .collect();
    let mut collection = json!({
        "schema_version": 1,
        "title": title,
        "author": author,
        "entries": entries,
    });
    if !description.is_empty() {
        collection["description"] = description.into();
    }
    crate::youtube::on_core(async move {
        let answer = core(wander::lumtub_wander_export, &collection);
        if let Some(error) = answer.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        let folder = std::path::PathBuf::from(crate::downloads::directory());
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let path = folder.join(format!("Lumtub_collection_{today}.json"));
        std::fs::write(&path, text(&answer, "/text")).map_err(|e| e.to_string())?;
        Ok(path.display().to_string())
    })
    .await
}

/// How the pool under the page's choices is spread.
pub(crate) async fn spread(
    way: String,
    topic: String,
    language: String,
    source: String,
    today: String,
) -> Result<WanderPool, String> {
    if !WAYS.contains(&way.as_str()) {
        return Err(format!("there is no way called {way}"));
    }
    let work = move || {
        if open().is_null() {
            return Err("Wander is not open".to_owned());
        }
        let asked = choices(&way, topic, language, source, &today);
        let answer = core(
            wander_store::lumtub_wander_spread,
            &json!({ "choices": asked }),
        );
        if let Some(error) = answer.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        let count = |name: &str| {
            answer
                .pointer(&format!("/spread/{name}"))
                .and_then(Value::as_object)
                .map_or(0.0, |m| m.len() as f64)
        };
        let groups = GROUPS
            .iter()
            .map(|kind| {
                let counts = answer.pointer(&format!("/spread/{kind}"));
                let mut shares: Vec<WanderShare> = counts
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                    .map(|(key, n)| WanderShare {
                        key: key.clone(),
                        count: n.as_f64().unwrap_or(0.0),
                        chance: number(&answer, &format!("/chances/{kind}/{key}")).clamp(0.0, 1.0),
                    })
                    .collect();
                shares.sort_by(|a, b| b.chance.total_cmp(&a.chance));
                shares.truncate(MOST_SHARES);
                WanderGroup {
                    kind: (*kind).to_owned(),
                    shares,
                }
            })
            .filter(|group| !group.shares.is_empty())
            .collect();
        Ok(WanderPool {
            videos: number(&answer, "/spread/videos"),
            languages: count("languages"),
            channels: number(&answer, "/spread/creators"),
            collections: count("sources"),
            groups,
        })
    };
    blocking(work)
        .await
        .unwrap_or_else(|| Err("Wander is not open".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_collection_is_checked_before_it_is_added() {
        let good = r#"{"schema_version":1,"title":"T","author":"A","entries":[{"video_id":"dQw4w9WgXcQ","title":"X"}]}"#;
        let preview = checked(
            good.into(),
            "https://example.org/a.json".into(),
            String::new(),
            String::new(),
            String::new(),
        );
        assert_eq!(preview.error, "");
        assert_eq!(preview.videos, 1.0);
        assert_eq!(preview.host, "example.org");
        let bad = checked(
            "nope".into(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        );
        assert!(!bad.error.is_empty());
    }

    #[test]
    fn a_related_collection_shows_its_host_and_note() {
        let summary = json!({"related": [
            {"url": "https://example.org/b.json", "title": "", "note": "Birds"},
            {"url": "https://example.org/c.json", "title": "C", "note": ""},
        ]});
        let listed = related(&summary);
        assert_eq!(listed[0].title, "https://example.org/b.json");
        assert_eq!(listed[0].detail, "example.org · Birds");
        assert_eq!(listed[1].detail, "example.org");
    }

    #[test]
    fn the_view_lists_the_built_in_collections_in_order() {
        let view = json!({
            "built_in": [
                {"id": "radio", "enabled": false, "collection": {"title": "R", "videos": 2}},
                {"id": "daily-life", "enabled": true, "collection": {"title": "D", "videos": 3}},
            ],
            "sources": [{"id": "mine", "url": "", "origin": "mine.json", "enabled": true,
                         "collection": {"title": "M", "author": "Me", "videos": 1}}],
            "max_sources": 32,
            "mode": {"kind": "diverse"},
        });
        let listed = collections(&view);
        assert_eq!(listed.built_in[0].id, "daily-life");
        assert!(!listed.built_in[1].enabled);
        assert_eq!(listed.sources[0].place, "mine.json");
        assert!(listed.sources[0].url.is_empty());
        assert_eq!(listed.mode, "diverse");
    }
}
