//! Carries the Flutter app's library over into the NSH app's storage: watch
//! history, playback positions, followed channels, groups, favorites, watch
//! later, playlists and searches. The Flutter files (`data/lumtub.db`, and
//! the JSON files of versions without it) are only read. What NSH holds is
//! kept; only what it lacks is added. Linear in the entries, each list
//! capped as NSH caps it.

use rusqlite::{Connection, ErrorCode, OpenFlags, params};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::Path;
use std::time::UNIX_EPOCH;

// The NSH storage keys.
const HISTORY: &str = "history";
const PROGRESS: &str = "progress";
const FOLLOWS: &str = "follows";
const GROUPS: &str = "groups";
const PLAYLISTS: &str = "playlists";
const SEARCHES: &str = "searches";
/// The storage keys [import] reads and may write.
pub const KEYS: [&str; 6] = [HISTORY, PROGRESS, FOLLOWS, GROUPS, PLAYLISTS, SEARCHES];

const MAX_HISTORY: usize = 5000;
const MAX_PROGRESS: usize = 500;
const MAX_FOLLOWS: usize = 5000;
const MAX_GROUPS: usize = 200;
const MAX_LISTS: usize = 200;
const MAX_ITEMS: usize = 5000;
const MAX_SEARCHES: usize = 50;
/// The largest row and the largest JSON file read, in bytes.
const MAX_BODY: usize = 64 << 10;
const MAX_FILE: u64 = 64 << 20;

/// What a video's kept entry says of its length and views: the clock and the
/// short count, from the seconds and the views.
pub type Labels<'a> = &'a dyn Fn(Option<f64>, Option<f64>) -> (String, String);

/// How many entries were added to each list.
#[derive(Debug, Default, PartialEq)]
pub struct Counts {
    pub history: usize,
    pub progress: usize,
    pub channels: usize,
    pub groups: usize,
    pub playlists: usize,
    pub videos: usize,
    pub searches: usize,
}

/// The storage entries to write and what they add.
#[derive(Debug, Default)]
pub struct Imported {
    pub writes: Vec<(&'static str, String)>,
    pub counts: Counts,
}

/// The database is there but cannot be read now; try again later.
#[derive(Debug, PartialEq)]
pub struct Busy;

/// The bytes the storage still takes. Only what is added is counted, so
/// nothing NSH holds is dropped to make room.
struct Room(usize);

impl Room {
    fn take(&mut self, entry: &Value) -> bool {
        match self.0.checked_sub(entry.to_string().len() + 1) {
            Some(left) => {
                self.0 = left;
                true
            }
            None => false,
        }
    }
}

struct Database {
    connection: Option<Connection>,
}

impl Database {
    fn open(path: &Path) -> Result<Self, Busy> {
        if !path.is_file() {
            return Ok(Self { connection: None });
        }
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| Busy)?;
        connection
            .busy_timeout(std::time::Duration::from_secs(2))
            .map_err(|_| Busy)?;
        // A locked file, or one with a half-done write only its owner may
        // roll back, is left for later; a damaged one is read as far as it
        // goes.
        let probe = connection.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()));
        match probe.err().and_then(|e| e.sqlite_error_code()) {
            Some(
                ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked
                | ErrorCode::ReadOnly
                | ErrorCode::CannotOpen
                | ErrorCode::PermissionDenied,
            ) => Err(Busy),
            _ => Ok(Self {
                connection: Some(connection),
            }),
        }
    }

    /// Up to [cap] entries of [list] as `(key, body)`, the first ones or,
    /// with [newest], the last ones newest first. Empty when the file, the
    /// table or the page cannot be read.
    fn list(&self, list: &str, cap: usize, newest: bool) -> Vec<(String, Value)> {
        let Some(connection) = &self.connection else {
            return Vec::new();
        };
        let order = if newest { "DESC" } else { "ASC" };
        let query = |tail: String| {
            let mut found = Vec::new();
            let sql = format!(
                "SELECT key, body FROM entry WHERE list = ?1 AND length(body) <= ?2 {tail} LIMIT ?3"
            );
            let mut statement = connection.prepare(&sql)?;
            let mut rows = statement.query(params![list, MAX_BODY as i64, cap as i64])?;
            // A row that cannot be read ends the list; what came stays.
            while let Ok(Some(row)) = rows.next() {
                if let (Ok(key), Ok(body)) = (row.get::<_, String>(0), row.get::<_, String>(1))
                    && let Ok(body) = serde_json::from_str(&body)
                {
                    found.push((key, body));
                }
            }
            Ok::<_, rusqlite::Error>(found)
        };
        // A table without positions still has its rows.
        query(format!("ORDER BY pos {order}"))
            .or_else(|_| query(String::new()))
            .unwrap_or_default()
    }

    /// Whether the app moved [what] into the database, after which its JSON
    /// file is stale.
    fn holds(&self, what: &str) -> bool {
        self.connection.as_ref().is_some_and(|c| {
            c.query_row("SELECT value FROM meta WHERE key = ?1", [what], |row| {
                row.get::<_, String>(0)
            })
            .is_ok_and(|v| v == "1")
        })
    }
}

fn json_file(path: &Path) -> Value {
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(MAX_FILE).read_to_end(&mut bytes));
    match read {
        Ok(_) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Value::Null,
    }
}

fn array(value: &Value) -> impl DoubleEndedIterator<Item = &Value> {
    value.as_array().map_or(&[][..], Vec::as_slice).iter()
}

/// The Flutter app's lists, in the database's shape and order.
#[derive(Default)]
struct Theirs {
    history: Vec<Value>,
    /// Oldest first.
    progress: Vec<(String, Value)>,
    /// Newest first.
    channels: Vec<Value>,
    groups: Vec<(String, Value)>,
    favorites: Vec<Value>,
    watch_later: Vec<Value>,
    playlists: Vec<(String, String, Vec<Value>)>,
}

fn bodies(entries: Vec<(String, Value)>) -> Vec<Value> {
    entries.into_iter().map(|(_, body)| body).collect()
}

impl Theirs {
    fn read(data: &Path, db: &Database) -> Self {
        let mut theirs = Self {
            history: bodies(db.list(HISTORY, MAX_HISTORY, false)),
            progress: db.list(PROGRESS, MAX_PROGRESS, true),
            channels: bodies(db.list("channels", MAX_FOLLOWS, true)),
            groups: db.list(GROUPS, MAX_GROUPS, false),
            favorites: bodies(db.list("favorites", MAX_ITEMS, false)),
            watch_later: bodies(db.list("watchLater", MAX_ITEMS, false)),
            playlists: db
                .list(PLAYLISTS, MAX_LISTS, false)
                .into_iter()
                .map(|(id, body)| {
                    let items = db.list(&format!("playlist:{id}"), MAX_ITEMS, false);
                    let name = body["name"].as_str().unwrap_or_default().to_owned();
                    (id, name, bodies(items))
                })
                .collect(),
        };
        theirs.progress.reverse();
        if theirs.history.is_empty() && !db.holds("history") {
            let file = json_file(&data.join("watch_history.json"));
            theirs.history = array(&file).take(MAX_HISTORY).cloned().collect();
        }
        if !db.holds("library") && theirs.no_library() {
            theirs.read_library(&json_file(&data.join("library.json")));
        }
        theirs
    }

    fn no_library(&self) -> bool {
        self.progress.is_empty()
            && self.channels.is_empty()
            && self.favorites.is_empty()
            && self.watch_later.is_empty()
            && self.playlists.is_empty()
    }

    fn read_library(&mut self, library: &Value) {
        let items = |v: &Value| array(v).take(MAX_ITEMS).cloned().collect::<Vec<_>>();
        self.favorites = items(&library["favorites"]);
        self.watch_later = items(&library["watchLater"]);
        self.channels = array(&library["channels"])
            .rev()
            .take(MAX_FOLLOWS)
            .cloned()
            .collect();
        self.groups = array(&library["groups"])
            .take(MAX_GROUPS)
            .filter_map(|g| Some((g["name"].as_str()?.to_owned(), g["channels"].clone())))
            .collect();
        self.playlists = array(&library["playlists"])
            .take(MAX_LISTS)
            .filter_map(|l| {
                let name = l["name"].as_str().unwrap_or_default().to_owned();
                Some((l["id"].as_str()?.to_owned(), name, items(&l["items"])))
            })
            .collect();
        // Added oldest first, the file's order.
        self.progress = library["progress"]
            .as_object()
            .into_iter()
            .flatten()
            .take(MAX_PROGRESS)
            .map(|(id, at)| (id.clone(), at.clone()))
            .collect();
    }
}

fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Seconds since 1970 of `2026-01-02T03:04:05[.ffffff]Z`, as Dart writes a
/// UTC time.
fn time(value: &Value) -> Option<f64> {
    let text = value.as_str()?;
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    // Days from the civil date (Howard Hinnant's algorithm).
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    Some((days * 86_400 + hour * 3600 + minute * 60 + second) as f64)
}

/// A video of the Flutter app's (`VideoItem.toJson`) as NSH keeps it.
fn video(item: &Value, labels: Labels) -> Option<Value> {
    let id = item["id"].as_str().filter(|id| is_video_id(id))?;
    let title = item["title"].as_str()?;
    let status = item["live_status"].as_str();
    let live = status == Some("is_live");
    let seconds = item["duration"].as_f64().filter(|_| !live);
    let views = item["view_count"]
        .as_f64()
        .or_else(|| item["concurrent_view_count"].as_f64());
    let (length, count) = labels(seconds, views);
    Some(json!({
        "id": id,
        "kind": "video",
        "title": title,
        "channel": item["channel"].as_str().unwrap_or_default(),
        "channelId": item["channel_id"].as_str().unwrap_or_default(),
        "seconds": seconds,
        "views": views,
        "live": live,
        "starts": time(&item["scheduled_start"]).filter(|_| status == Some("is_upcoming")),
        "published": time(&item["published"]),
        "members": item["availability"] == "subscriber_only",
        "length": length,
        "count": count,
        "thumbnail": format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
    }))
}

fn mine(here: &HashMap<&str, String>, key: &str) -> Vec<Value> {
    here.get(key)
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

fn id_of(entry: &Value) -> &str {
    entry["id"].as_str().unwrap_or_default()
}

/// Adds to [list] those of [new] whose key it lacks, while it has fewer than
/// [cap] and there is room; how many.
fn add(
    list: &mut Vec<Value>,
    new: impl IntoIterator<Item = Value>,
    key: fn(&Value) -> &str,
    cap: usize,
    room: &mut Room,
) -> usize {
    let mut known: HashSet<String> = list.iter().map(|v| key(v).to_owned()).collect();
    let before = list.len();
    for entry in new {
        if list.len() >= cap {
            break;
        }
        if !known.contains(key(&entry)) && room.take(&entry) {
            known.insert(key(&entry).to_owned());
            list.push(entry);
        }
    }
    list.len() - before
}

fn text_of(entry: &Value) -> &str {
    entry.as_str().unwrap_or_default()
}

impl Imported {
    fn write(&mut self, key: &'static str, list: Vec<Value>, added: usize) {
        if added > 0 {
            self.writes.push((key, Value::Array(list).to_string()));
        }
    }

    fn follows(&mut self, here: &HashMap<&str, String>, channels: Vec<Value>, room: &mut Room) {
        let theirs = channels.iter().filter_map(|c| {
            let id = c["id"]
                .as_str()
                .filter(|id| id.len() == 24 && id.starts_with("UC"))?;
            let avatar = c["avatar"].as_str().filter(|a| a.starts_with("https://"));
            Some(json!({
                "id": id,
                "name": c["name"].as_str().unwrap_or_default(),
                "avatar": avatar.unwrap_or_default(),
                "subscribers": "",
            }))
        });
        let mut all = mine(here, FOLLOWS);
        self.counts.channels = add(&mut all, theirs, id_of, MAX_FOLLOWS, room);
        self.write(FOLLOWS, all, self.counts.channels);
    }

    /// Groups of the same name become one.
    fn groups(
        &mut self,
        here: &HashMap<&str, String>,
        theirs: Vec<(String, Value)>,
        room: &mut Room,
    ) {
        let mut all = mine(here, GROUPS);
        let mut at: HashMap<String, usize> = HashMap::new();
        for (index, group) in all.iter().enumerate() {
            at.entry(text_of(&group["name"]).to_owned())
                .or_insert(index);
        }
        let mut changed = 0;
        for (name, channels) in theirs {
            let name: String = name.trim().chars().take(100).collect();
            if name.is_empty() {
                continue;
            }
            let index = match at.get(&name) {
                Some(&index) => index,
                None => {
                    let group = json!({"name": name, "channels": []});
                    if all.len() >= MAX_GROUPS || !room.take(&group) {
                        continue;
                    }
                    at.insert(name, all.len());
                    all.push(group);
                    self.counts.groups += 1;
                    changed += 1;
                    all.len() - 1
                }
            };
            if let Some(members) = all[index]["channels"].as_array_mut() {
                let new = array(&channels).filter(|c| c.is_string()).cloned();
                changed += add(members, new, text_of, MAX_FOLLOWS, room);
            }
        }
        self.write(GROUPS, all, changed);
    }

    fn playlists(
        &mut self,
        here: &HashMap<&str, String>,
        theirs: &Theirs,
        labels: Labels,
        room: &mut Room,
    ) {
        let mut all = mine(here, PLAYLISTS);
        let mut at: HashMap<String, usize> = HashMap::new();
        for (index, list) in all.iter().enumerate() {
            at.entry(id_of(list).to_owned()).or_insert(index);
        }
        let mut own = all
            .iter()
            .filter(|l| !["favorites", "watch-later"].contains(&id_of(l)))
            .count();
        let fixed = [
            ("favorites", "", &theirs.favorites),
            ("watch-later", "", &theirs.watch_later),
        ];
        let others = theirs
            .playlists
            .iter()
            // Copies of the YouTube account's playlists come with signing in.
            .filter(|(id, ..)| !id.starts_with("yt:"))
            .map(|(id, name, items)| (id.as_str(), name.as_str(), items));
        let mut changed = 0;
        for (id, name, items) in fixed.into_iter().chain(others) {
            let fixed = ["favorites", "watch-later"].contains(&id);
            let index = match at.get(id) {
                Some(&index) => index,
                None => {
                    let name = if fixed || !name.trim().is_empty() {
                        name
                    } else {
                        "Playlist"
                    };
                    let list = json!({"id": id, "name": name, "items": []});
                    if (fixed && items.is_empty())
                        || (!fixed && own >= MAX_LISTS)
                        || !room.take(&list)
                    {
                        continue;
                    }
                    if !fixed {
                        own += 1;
                        self.counts.playlists += 1;
                        changed += 1;
                    }
                    at.insert(id.to_owned(), all.len());
                    all.push(list);
                    all.len() - 1
                }
            };
            if let Some(kept) = all[index]["items"].as_array_mut() {
                let new = items.iter().filter_map(|item| video(item, labels));
                let added = add(kept, new, id_of, MAX_ITEMS, room);
                self.counts.videos += added;
                changed += added;
            }
        }
        self.write(PLAYLISTS, all, changed);
    }

    fn searches(&mut self, here: &HashMap<&str, String>, theirs: &Value, room: &mut Room) {
        let mut all = mine(here, SEARCHES);
        let new = array(theirs)
            .filter(|q| !text_of(q).trim().is_empty())
            .take(MAX_SEARCHES)
            .cloned();
        self.counts.searches = add(&mut all, new, text_of, MAX_SEARCHES, room);
        self.write(SEARCHES, all, self.counts.searches);
    }

    /// A position has no time of its own: NSH's is kept unless the Flutter
    /// app played the video later, as the histories say.
    fn progress(
        &mut self,
        here: &HashMap<&str, String>,
        theirs: Vec<(String, Value)>,
        newer: &HashSet<String>,
        room: &mut Room,
    ) {
        let kept = mine(here, PROGRESS);
        let held: HashSet<&str> = kept.iter().map(|e| text_of(&e[0])).collect();
        let mut taken: HashMap<String, Value> = HashMap::new();
        let mut added = Vec::new();
        // Newest first, so the room goes to the latest.
        for (id, at) in theirs.into_iter().rev() {
            let (Some(position), Some(long)) = (at[0].as_f64(), at[1].as_f64()) else {
                continue;
            };
            let entry = json!([id, [position, long]]);
            if held.contains(id.as_str()) {
                if newer.contains(&id) {
                    taken.insert(id, entry);
                }
            } else if is_video_id(&id) && room.take(&entry) {
                added.push(entry);
            }
        }
        added.truncate(MAX_PROGRESS.saturating_sub(kept.len()));
        added.reverse();
        let changed = added.len() + taken.len();
        self.counts.progress = changed;
        // The Flutter app's own go first, as the older ones.
        added.extend(
            kept.iter()
                .map(|e| taken.get(text_of(&e[0])).unwrap_or(e).clone()),
        );
        self.write(PROGRESS, added, changed);
    }

    /// Each video once with its latest time, newest first. Returns the
    /// videos NSH had too that the Flutter app played later.
    fn history(
        &mut self,
        here: &HashMap<&str, String>,
        theirs: &[Value],
        mut at: f64,
        labels: Labels,
        room: &mut Room,
    ) -> HashSet<String> {
        let mut all = mine(here, HISTORY);
        let held: HashMap<String, usize> = all
            .iter()
            .enumerate()
            .map(|(index, e)| (id_of(&e["video"]).to_owned(), index))
            .collect();
        let mut newer = HashSet::new();
        let mut seen = HashSet::new();
        for item in theirs {
            let watched = time(&item["watched_at"]).map(|s| s * 1000.0);
            // An entry without a time comes right after the one before it.
            at = watched.unwrap_or(at - 1.0);
            let Some(video) = video(item, labels) else {
                continue;
            };
            let id = id_of(&video).to_owned();
            if !seen.insert(id.clone()) {
                continue;
            }
            match held.get(&id) {
                Some(&index) => {
                    if watched.is_some_and(|w| w > all[index]["at"].as_f64().unwrap_or_default()) {
                        all[index]["at"] = json!(at);
                        newer.insert(id);
                    }
                }
                None => {
                    let entry = json!({"video": video, "at": at});
                    if room.take(&entry) {
                        all.push(entry);
                        self.counts.history += 1;
                    }
                }
            }
        }
        let changed = self.counts.history + newer.len();
        let time = |e: &Value| e["at"].as_f64().unwrap_or_default();
        all.sort_by(|a, b| time(b).total_cmp(&time(a)));
        all.truncate(MAX_HISTORY);
        self.write(HISTORY, all, changed);
        newer
    }
}

/// What the Flutter app's data under [root] adds to the storage entries
/// [here] (by key, of [KEYS]), in at most [room] more bytes. A missing or
/// damaged file adds what can be read of it.
pub fn import(
    root: &Path,
    here: &HashMap<&str, String>,
    room: usize,
    labels: Labels,
) -> Result<Imported, Busy> {
    let data = root.join("data");
    let path = data.join("lumtub.db");
    let db = Database::open(&path)?;
    let theirs = Theirs::read(&data, &db);
    drop(db);
    let written = std::fs::metadata(&path)
        .or_else(|_| std::fs::metadata(data.join("watch_history.json")))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0.0, |d| d.as_millis() as f64);

    let mut imported = Imported::default();
    let mut room = Room(room);
    // The history comes last, as the one list that can be cut short.
    imported.follows(here, theirs.channels.clone(), &mut room);
    imported.groups(here, theirs.groups.clone(), &mut room);
    imported.playlists(here, &theirs, labels, &mut room);
    imported.searches(
        here,
        &json_file(&data.join("search_history.json")),
        &mut room,
    );
    let newer = imported.history(here, &theirs.history, written, labels, &mut room);
    imported.progress(here, theirs.progress, &newer, &mut room);
    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const A: &str = "aaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbb";
    const C: &str = "ccccccccccc";
    const UC: &str = "UC0000000000000000000000";
    const UD: &str = "UC1111111111111111111111";

    fn root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lumtub-carry-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).unwrap();
        dir
    }

    fn database(root: &Path, schema: &str, rows: &[(&str, &str, Value)]) {
        let db = Connection::open(root.join("data/lumtub.db")).unwrap();
        db.execute_batch(schema).unwrap();
        for (pos, (list, key, body)) in rows.iter().enumerate() {
            db.execute(
                "INSERT INTO entry(list, key, body) VALUES (?1, ?2, ?3)",
                params![list, key, body.to_string()],
            )
            .unwrap();
            let _ = db.execute(
                "UPDATE entry SET pos = ?1 WHERE list = ?2 AND key = ?3",
                params![pos as i64, list, key],
            );
        }
    }

    const SCHEMA: &str =
        "CREATE TABLE entry(list TEXT, key TEXT, pos REAL, body TEXT, PRIMARY KEY(list, key));
        CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);
        INSERT INTO meta VALUES ('library', '1'), ('history', '1');";

    fn item(id: &str) -> Value {
        json!({"id": id, "title": "T", "channel": "C", "channel_id": UC, "duration": 100})
    }

    fn watched(id: &str, at: &str) -> Value {
        let mut item = item(id);
        item["watched_at"] = json!(at);
        item
    }

    fn labels(seconds: Option<f64>, _: Option<f64>) -> (String, String) {
        (
            seconds.map(|s| s.to_string()).unwrap_or_default(),
            String::new(),
        )
    }

    fn run(root: &Path, here: &HashMap<&str, String>) -> Imported {
        import(root, here, 1 << 20, &labels).unwrap()
    }

    fn written(imported: &Imported, key: &str) -> Value {
        let (_, text) = imported.writes.iter().find(|(k, _)| *k == key).unwrap();
        serde_json::from_str(text).unwrap()
    }

    fn full(root: &Path) {
        database(
            root,
            SCHEMA,
            &[
                ("history", A, watched(A, "1970-01-01T00:00:20.000Z")),
                ("history", B, watched(B, "1970-01-01T00:00:10.000Z")),
                ("progress", A, json!([30, 100])),
                ("progress", B, json!([40, 100])),
                ("channels", UC, json!({"id": UC, "name": "Old"})),
                (
                    "channels",
                    UD,
                    json!({"id": UD, "name": "New", "avatar": "https://a"}),
                ),
                ("groups", "News", json!([UC])),
                ("favorites", A, item(A)),
                ("watchLater", B, item(B)),
                ("playlists", "list-1", json!({"name": "Mine"})),
                ("playlists", "yt:x", json!({"name": "Account"})),
                ("playlist:list-1", C, item(C)),
            ],
        );
        std::fs::write(root.join("data/search_history.json"), r#"["one","two"]"#).unwrap();
    }

    #[test]
    fn every_list_is_carried_over_and_the_files_stay() {
        let root = root("all");
        full(&root);
        let before = std::fs::read(root.join("data/lumtub.db")).unwrap();
        let got = run(&root, &HashMap::new());
        assert_eq!(
            got.counts,
            Counts {
                history: 2,
                progress: 2,
                channels: 2,
                groups: 1,
                playlists: 1,
                videos: 3,
                searches: 2,
            }
        );
        let history = written(&got, HISTORY);
        assert_eq!(history[0]["at"], 20_000.0);
        assert_eq!(history[0]["video"]["channelId"], UC);
        assert_eq!(history[0]["video"]["length"], "100");
        assert_eq!(
            written(&got, PROGRESS),
            json!([[A, [30.0, 100.0]], [B, [40.0, 100.0]]])
        );
        assert_eq!(written(&got, FOLLOWS)[0]["id"], UD);
        assert_eq!(
            written(&got, GROUPS),
            json!([{"name": "News", "channels": [UC]}])
        );
        let lists = written(&got, PLAYLISTS);
        let ids: Vec<&str> = array(&lists).map(id_of).collect();
        assert_eq!(ids, ["favorites", "watch-later", "list-1"]);
        assert_eq!(lists[2]["items"][0]["id"], C);
        assert_eq!(written(&got, SEARCHES), json!(["one", "two"]));
        assert_eq!(std::fs::read(root.join("data/lumtub.db")).unwrap(), before);
    }

    #[test]
    fn what_nsh_holds_is_kept_and_the_newer_watch_wins() {
        let root = root("merge");
        full(&root);
        let video = |id: &str| json!({"id": id, "title": "Here"});
        let here: HashMap<&str, String> = [
            (
                HISTORY,
                json!([{"video": video(C), "at": 30_000}, {"video": video(B), "at": 15_000},
                    {"video": video(A), "at": 5_000}]),
            ),
            (PROGRESS, json!([[A, [1, 100]], [B, [2, 100]]])),
            (FOLLOWS, json!([{"id": UC, "name": "Here"}])),
            (GROUPS, json!([{"name": "News", "channels": [UD]}])),
            (
                PLAYLISTS,
                json!([{"id": "favorites", "name": "", "items": [video(A)]}]),
            ),
            (SEARCHES, json!(["two", "three"])),
        ]
        .into_iter()
        .map(|(k, v)| (k, v.to_string()))
        .collect();
        let got = run(&root, &here);
        let history = written(&got, HISTORY);
        let order: Vec<&str> = array(&history).map(|e| id_of(&e["video"])).collect();
        assert_eq!(order, [C, A, B]);
        assert_eq!(history[1]["at"], 20_000.0);
        // A was played later there, B later here.
        assert_eq!(
            written(&got, PROGRESS),
            json!([[A, [30.0, 100.0]], [B, [2, 100]]])
        );
        assert_eq!(written(&got, FOLLOWS)[0]["name"], "Here");
        assert_eq!(got.counts.channels, 1);
        assert_eq!(
            written(&got, GROUPS),
            json!([{"name": "News", "channels": [UD, UC]}])
        );
        assert_eq!(written(&got, PLAYLISTS)[0]["items"], json!([video(A)]));
        assert_eq!(written(&got, SEARCHES), json!(["two", "three", "one"]));
        // A second run over its own result adds nothing.
        let mut after = here.clone();
        after.extend(got.writes.iter().cloned());
        assert!(run(&root, &after).writes.is_empty());
    }

    #[test]
    fn a_missing_old_or_damaged_file_does_not_fail() {
        let missing = root("missing");
        assert!(run(&missing, &HashMap::new()).writes.is_empty());
        assert!(!missing.join("data/lumtub.db").exists());

        // No positions, no meta table: the rows there are, and the JSON
        // files of the version before for the rest.
        let old = root("old");
        database(
            &old,
            "CREATE TABLE entry(list TEXT, key TEXT, body TEXT)",
            &[("favorites", A, item(A))],
        );
        std::fs::write(
            old.join("data/watch_history.json"),
            json!([item(B)]).to_string(),
        )
        .unwrap();
        let got = run(&old, &HashMap::new());
        assert_eq!((got.counts.videos, got.counts.history), (1, 1));

        let json_only = root("json");
        std::fs::write(
            json_only.join("data/library.json"),
            json!({"channels": [{"id": UC, "name": "n"}], "progress": {A: [1, 2]},
                "playlists": [{"id": "p", "name": "P", "items": [item(A)]}]})
            .to_string(),
        )
        .unwrap();
        let got = run(&json_only, &HashMap::new());
        assert_eq!(
            (got.counts.channels, got.counts.progress, got.counts.videos),
            (1, 1, 1)
        );

        let broken = root("broken");
        let junk = b"not a database, not even close to one, at all.....";
        std::fs::write(broken.join("data/lumtub.db"), junk).unwrap();
        assert!(run(&broken, &HashMap::new()).writes.is_empty());
        assert_eq!(std::fs::read(broken.join("data/lumtub.db")).unwrap(), junk);
    }

    #[test]
    fn a_locked_file_is_left_for_later() {
        let root = root("locked");
        full(&root);
        let other = Connection::open(root.join("data/lumtub.db")).unwrap();
        other.execute_batch("BEGIN EXCLUSIVE").unwrap();
        assert_eq!(
            import(&root, &HashMap::new(), 1 << 20, &labels).unwrap_err(),
            Busy
        );
    }

    #[test]
    fn only_what_fits_is_added() {
        let root = root("room");
        full(&root);
        let got = import(&root, &HashMap::new(), 0, &labels).unwrap();
        assert!(got.writes.is_empty());
    }
}
