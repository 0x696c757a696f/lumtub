//! Keyboard shortcuts whose keys can be changed in Settings, as the Flutter
//! app keeps them (lib/shortcut_bindings.dart): each action's default keys,
//! the keys saved over them and what a saved change takes from other
//! actions. The saved form is the Flutter app's (`shortcutKeys`: action
//! name to `ctrl+shift+alt+meta+<Flutter key id>` texts), so both read one
//! another's; TSX gets NSH keystrokes (`ctrl+shift+k`, `left`).
//!
//! A key belongs to at most one player action and one page action; the
//! player's wins on the watch page. 0 to 9 always jump to tenths of the
//! video and cannot be given to an action.

use nsh_core::prelude::*;
use serde_json::{Map, Value};

/// The most keys one action keeps.
const MAX_KEYS: usize = 8;

/// The longest saved text read.
const MAX_SAVED: usize = 64 * 1024;

/// The actions, in the Flutter app's order (`PlayerAction`); from `search`
/// on they work on every page.
const ACTIONS: &[&str] = &[
    "playPause",
    "seekBack",
    "seekForward",
    "longSeekBack",
    "longSeekForward",
    "volumeUp",
    "volumeDown",
    "mute",
    "slower",
    "faster",
    "fullscreen",
    "exitFullscreen",
    "previous",
    "next",
    "frameBack",
    "frameForward",
    "start",
    "end",
    "lineBack",
    "lineNext",
    "lineReplay",
    "lineLoop",
    "shadow",
    "linePause",
    "revealTranslation",
    "copySubtitle",
    "saveNote",
    "theater",
    "fillWindow",
    "lightsOff",
    "screenshot",
    "stats",
    "captions",
    "captionsBigger",
    "captionsSmaller",
    "miniPlayer",
    "pip",
    "audioOnly",
    "danmaku",
    "chapterBack",
    "chapterNext",
    "search",
    "incognito",
    "back",
    "top",
    "bottom",
    "pageDown",
    "pageUp",
    "help",
];

/// Whether [action] works on every page rather than on the player.
fn page(action: &str) -> bool {
    let first = ACTIONS.iter().position(|a| *a == "search");
    ACTIONS.iter().position(|a| *a == action) >= first
}

/// One key with the modifiers held with it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Combo {
    ctrl: bool,
    alt: bool,
    shift: bool,
    cmd: bool,
    /// The key as NSH names it: a character of the US layout typed without
    /// Shift, or `space`, `left`, `f5` and the like.
    key: String,
}

/// Named keys: NSH's name, the Flutter app's logical key id.
const NAMED: &[(&str, u64)] = &[
    ("space", 0x20),
    ("enter", 0x1_0000_000d),
    ("escape", 0x1_0000_001b),
    ("tab", 0x1_0000_0009),
    ("backspace", 0x1_0000_0008),
    ("delete", 0x1_0000_007f),
    ("insert", 0x1_0000_0407),
    ("down", 0x1_0000_0301),
    ("left", 0x1_0000_0302),
    ("right", 0x1_0000_0303),
    ("up", 0x1_0000_0304),
    ("end", 0x1_0000_0305),
    ("home", 0x1_0000_0306),
    ("pagedown", 0x1_0000_0307),
    ("pageup", 0x1_0000_0308),
];

/// The Flutter app's id of F1; F2 on follow it.
const F1: u64 = 0x1_0000_0801;

/// Characters a key types without Shift on the US layout, besides letters
/// and digits.
const PUNCTUATION: &str = "`-=[]\\;',./";

/// DOM key codes of the punctuation keys, in [PUNCTUATION]'s order.
const PUNCTUATION_CODES: &[&str] = &[
    "Backquote",
    "Minus",
    "Equal",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "Semicolon",
    "Quote",
    "Comma",
    "Period",
    "Slash",
];

/// Whether NSH names a key [key].
fn known_key(key: &str) -> bool {
    let mut chars = key.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return c.is_ascii_lowercase() || c.is_ascii_digit() || PUNCTUATION.contains(c);
    }
    NAMED.iter().any(|(name, _)| *name == key) || function_key(key).is_some()
}

/// The number of function key [key] (`f5`), 1 to 24.
fn function_key(key: &str) -> Option<u64> {
    key.strip_prefix('f')
        .filter(|n| !n.starts_with('0'))
        .and_then(|n| n.parse::<u64>().ok())
        .filter(|n| (1..=24).contains(n))
}

impl Combo {
    fn plain(key: &str) -> Combo {
        Combo {
            ctrl: false,
            alt: false,
            shift: false,
            cmd: false,
            key: key.to_owned(),
        }
    }

    fn with(mut self, ctrl: bool, alt: bool, shift: bool, cmd: bool) -> Combo {
        self.ctrl = ctrl;
        self.alt = alt;
        self.shift = shift;
        self.cmd = cmd;
        self
    }

    /// As NSH writes keystrokes: `ctrl+alt+shift+cmd+key`.
    fn keystroke(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        for (held, name) in [
            (self.ctrl, "ctrl"),
            (self.alt, "alt"),
            (self.shift, "shift"),
            (self.cmd, "cmd"),
        ] {
            if held {
                parts.push(name);
            }
        }
        parts.push(&self.key);
        parts.join("+")
    }

    /// An NSH keystroke as written by [keystroke].
    fn of_keystroke(text: &str) -> Option<Combo> {
        let text = text.to_ascii_lowercase();
        // A trailing `+` is the key itself only as `shift+=`'s plus key,
        // which NSH writes `=`; `+` is never a key here.
        let mut parts: Vec<&str> = text.split('+').collect();
        let key = parts.pop()?;
        if !known_key(key) {
            return None;
        }
        let mut combo = Combo::plain(key);
        for part in parts {
            let held = match part {
                "ctrl" => &mut combo.ctrl,
                "alt" => &mut combo.alt,
                "shift" => &mut combo.shift,
                "cmd" => &mut combo.cmd,
                _ => return None,
            };
            if *held {
                return None;
            }
            *held = true;
        }
        Some(combo)
    }

    /// The Flutter app's saved form: `ctrl+shift+alt+meta+<key id>`.
    fn flutter_id(&self) -> String {
        let id = if let Some(&(_, id)) = NAMED.iter().find(|(name, _)| *name == self.key) {
            id
        } else if let Some(n) = function_key(&self.key) {
            F1 + n - 1
        } else {
            self.key.chars().next().map_or(0, u64::from)
        };
        let mut parts: Vec<String> = Vec::new();
        for (held, name) in [
            (self.ctrl, "ctrl"),
            (self.shift, "shift"),
            (self.alt, "alt"),
            (self.cmd, "meta"),
        ] {
            if held {
                parts.push(name.to_owned());
            }
        }
        parts.push(id.to_string());
        parts.join("+")
    }

    /// A key saved by the Flutter app; none for a key NSH cannot name (a
    /// numpad key, a media key).
    fn of_flutter_id(text: &str) -> Option<Combo> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let id: u64 = parts.pop()?.parse().ok()?;
        let key = if let Some(&(name, _)) = NAMED.iter().find(|(_, known)| *known == id) {
            name.to_owned()
        } else if (F1..F1 + 24).contains(&id) {
            format!("f{}", id - F1 + 1)
        } else {
            let c = char::from_u32(u32::try_from(id).ok()?)?;
            let c = c.to_ascii_lowercase();
            if !known_key(c.encode_utf8(&mut [0; 4])) {
                return None;
            }
            c.to_string()
        };
        let mut combo = Combo::plain(&key);
        for part in parts {
            match part {
                "ctrl" => combo.ctrl = true,
                "shift" => combo.shift = true,
                "alt" => combo.alt = true,
                "meta" => combo.cmd = true,
                _ => return None,
            }
        }
        Some(combo)
    }

    /// 0 to 9 alone always jump to tenths of the video.
    fn fixed(&self) -> bool {
        !(self.ctrl || self.alt || self.shift || self.cmd)
            && self.key.len() == 1
            && self.key.chars().all(|c| c.is_ascii_digit())
    }
}

/// The keys each action has out of the box (`defaultShortcutKeys`), on
/// Apple's keyboard ([mac]) or another.
fn defaults(mac: bool) -> Vec<(&'static str, Vec<Combo>)> {
    let key = Combo::plain;
    // Control elsewhere, Command on a Mac; Alt on a Mac for the chapters.
    let command = |k: &str| key(k).with(!mac, false, false, mac);
    let chapter = |k: &str| key(k).with(!mac, mac, false, false);
    let shift = |k: &str| key(k).with(false, false, true, false);
    // A remote's OK button, which arrives as Enter, plays and pauses; its up
    // and down move to the controls, as a TV sets the volume itself.
    let android = cfg!(target_os = "android");
    let mut play = vec![key("space"), key("k")];
    let (mut louder, mut quieter) = (vec![key("up")], vec![key("down")]);
    if android {
        play.push(key("enter"));
        louder.clear();
        quieter.clear();
    }
    vec![
        ("playPause", play),
        ("seekBack", vec![key("left")]),
        ("seekForward", vec![key("right")]),
        ("longSeekBack", vec![key("j")]),
        ("longSeekForward", vec![key("l")]),
        ("volumeUp", louder),
        ("volumeDown", quieter),
        ("mute", vec![key("m")]),
        ("slower", vec![shift(",")]),
        ("faster", vec![shift(".")]),
        ("fullscreen", vec![key("f")]),
        ("exitFullscreen", vec![key("escape")]),
        ("previous", vec![shift("p"), key("[")]),
        ("next", vec![shift("n"), key("]")]),
        ("frameBack", vec![key(",")]),
        ("frameForward", vec![key(".")]),
        ("start", vec![key("home")]),
        ("end", vec![key("end")]),
        ("lineBack", vec![key("a")]),
        ("lineNext", vec![key("d")]),
        ("lineReplay", vec![key("r")]),
        ("lineLoop", vec![shift("r")]),
        ("shadow", vec![key("e")]),
        ("linePause", vec![key("q")]),
        ("revealTranslation", vec![key("v")]),
        ("copySubtitle", vec![command("c")]),
        ("saveNote", vec![key("n")]),
        ("theater", vec![key("t")]),
        ("fillWindow", vec![key("w")]),
        ("lightsOff", vec![key("b")]),
        ("screenshot", vec![key("s")]),
        ("stats", vec![shift("i")]),
        ("captions", vec![key("c")]),
        // The Flutter app adds the numpad's + and -, which NSH does not
        // tell apart from = and -.
        ("captionsBigger", vec![shift("=")]),
        ("captionsSmaller", vec![key("-")]),
        ("miniPlayer", vec![key("i")]),
        ("pip", vec![key("p")]),
        ("audioOnly", vec![key("x")]),
        ("danmaku", vec![shift("d")]),
        ("chapterBack", vec![chapter("left")]),
        ("chapterNext", vec![chapter("right")]),
        ("search", vec![command("k"), key("/")]),
        ("incognito", vec![key("n").with(!mac, false, true, mac)]),
        ("back", {
            let mut keys = vec![key("left").with(false, true, false, false)];
            if mac {
                keys.push(key("[").with(false, false, false, true));
            }
            keys
        }),
        ("top", vec![key("home")]),
        ("bottom", vec![key("end")]),
        ("pageDown", vec![key("pagedown"), key("space")]),
        ("pageUp", vec![key("pageup"), shift("space")]),
        ("help", vec![shift("/")]),
    ]
}

fn on_mac() -> bool {
    cfg!(target_os = "macos")
}

/// The saved keys: action to keys, the actions named and the keys usable.
fn read_saved(saved: &str) -> Vec<(&'static str, Vec<Combo>)> {
    if saved.len() > MAX_SAVED {
        return Vec::new();
    }
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(saved) else {
        return Vec::new();
    };
    ACTIONS
        .iter()
        .filter_map(|action| {
            let list = map.get(*action)?.as_array()?;
            let keys = list
                .iter()
                .filter_map(Value::as_str)
                .filter_map(Combo::of_flutter_id)
                .filter(|c| !c.fixed())
                .take(MAX_KEYS)
                .collect();
            Some((*action, keys))
        })
        .collect()
}

/// Every action's keys (`shortcutKeys`): the saved ones where an action
/// was changed, else its defaults less any key a changed action of its
/// kind took.
fn keys_of(saved: &[(&'static str, Vec<Combo>)], mac: bool) -> Vec<(&'static str, Vec<Combo>)> {
    let taken = |kind: bool, combo: &Combo| {
        saved
            .iter()
            .any(|(action, keys)| page(action) == kind && keys.contains(combo))
    };
    defaults(mac)
        .into_iter()
        .map(
            |(action, keys)| match saved.iter().find(|(a, _)| *a == action) {
                Some((_, chosen)) => (action, chosen.clone()),
                None => (
                    action,
                    keys.into_iter()
                        .filter(|c| !taken(page(action), c))
                        .collect(),
                ),
            },
        )
        .collect()
}

/// [keys] as saved: only the actions that differ from their defaults less
/// the keys others of their kind hold (`_saved`).
fn to_saved(keys: &[(&'static str, Vec<Combo>)], mac: bool) -> String {
    let defaults = defaults(mac);
    let same = |a: &[Combo], b: &[Combo]| a.len() == b.len() && a.iter().all(|c| b.contains(c));
    let mut out = Map::new();
    for (action, value) in keys {
        let default = defaults
            .iter()
            .find(|(a, _)| a == action)
            .map(|(_, k)| k.as_slice())
            .unwrap_or_default();
        let left: Vec<Combo> = default
            .iter()
            .filter(|combo| {
                !keys.iter().any(|(other, held)| {
                    other != action && page(other) == page(action) && held.contains(combo)
                })
            })
            .cloned()
            .collect();
        if !same(value, &left) {
            out.insert(
                (*action).to_owned(),
                Value::Array(
                    value
                        .iter()
                        .map(|c| Value::String(c.flutter_id()))
                        .collect(),
                ),
            );
        }
    }
    Value::Object(out).to_string()
}

/// [saved] with [action] given [keys], taken off any other action of its
/// kind (`withShortcutKeys`).
fn with_keys(saved: &str, action: &str, keys: Vec<Combo>, mac: bool) -> String {
    let Some(action) = ACTIONS.iter().copied().find(|a| *a == action) else {
        return saved.to_owned();
    };
    let keys: Vec<Combo> = keys
        .into_iter()
        .filter(|c| !c.fixed())
        .take(MAX_KEYS)
        .collect();
    let mut now = keys_of(&read_saved(saved), mac);
    for (other, held) in &mut now {
        if *other == action {
            *held = keys.clone();
        } else if page(other) == page(action) {
            held.retain(|c| !keys.contains(c));
        }
    }
    to_saved(&now, mac)
}

/// One action and its keys, as NSH keystrokes.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ActionKeys {
    /// The Flutter app's name of the action, such as `seekBack`.
    pub action: String,
    /// It works on every page rather than on the player.
    pub page: bool,
    pub keys: Vec<String>,
}

/// Keyboard shortcuts for TSX.
#[module]
pub struct Shortcuts;

#[module]
impl Shortcuts {
    /// Every action's keys, from the keys [saved] (the Flutter app's
    /// `shortcutKeys`, as JSON text; empty for none).
    pub fn keys(saved: String) -> Vec<ActionKeys> {
        keys_of(&read_saved(&saved), on_mac())
            .into_iter()
            .map(|(action, keys)| ActionKeys {
                action: action.to_owned(),
                page: page(action),
                keys: keys.iter().map(Combo::keystroke).collect(),
            })
            .collect()
    }

    /// [saved] with [action] given [keys] (NSH keystrokes), which leave any
    /// other action of its kind; unusable keys are dropped.
    pub fn set(saved: String, action: String, keys: Vec<String>) -> String {
        let keys = keys.iter().filter_map(|k| Combo::of_keystroke(k)).collect();
        with_keys(&saved, &action, keys, on_mac())
    }

    /// [saved] with [action] back on its default keys, which leave any
    /// other action that took them.
    pub fn reset(saved: String, action: String) -> String {
        let defaults = defaults(on_mac());
        let Some((_, keys)) = defaults.into_iter().find(|(a, _)| *a == action) else {
            return saved;
        };
        with_keys(&saved, &action, keys, on_mac())
    }

    /// The keystroke a key press makes: the DOM's [code] (`KeyA`, `Comma`,
    /// `ArrowLeft`), else its [key], with the modifiers held; empty for a
    /// modifier alone, a key that cannot be given to an action or one NSH
    /// cannot name.
    pub fn pressed(
        key: String,
        code: String,
        ctrl: bool,
        alt: bool,
        shift: bool,
        cmd: bool,
    ) -> String {
        let named = key_of_code(&code).or_else(|| key_of_key(&key));
        match named {
            Some(name) => {
                let combo = Combo::plain(&name).with(ctrl, alt, shift, cmd);
                if combo.fixed() {
                    String::new()
                } else {
                    combo.keystroke()
                }
            }
            None => String::new(),
        }
    }
}

/// The key a DOM key code names.
fn key_of_code(code: &str) -> Option<String> {
    if let Some(letter) = code.strip_prefix("Key")
        && letter.len() == 1
    {
        return Some(letter.to_ascii_lowercase()).filter(|k| known_key(k));
    }
    if let Some(digit) = code.strip_prefix("Digit")
        && digit.len() == 1
    {
        return Some(digit.to_owned()).filter(|k| known_key(k));
    }
    if let Some(i) = PUNCTUATION_CODES.iter().position(|c| *c == code) {
        return PUNCTUATION.chars().nth(i).map(String::from);
    }
    if code.starts_with('F') {
        let lower = code.to_ascii_lowercase();
        if function_key(&lower).is_some() {
            return Some(lower);
        }
    }
    let name = match code {
        "Space" => "space",
        "Enter" | "NumpadEnter" => "enter",
        "Escape" => "escape",
        "Tab" => "tab",
        "Backspace" => "backspace",
        "Delete" => "delete",
        "Insert" => "insert",
        "ArrowUp" => "up",
        "ArrowDown" => "down",
        "ArrowLeft" => "left",
        "ArrowRight" => "right",
        "Home" => "home",
        "End" => "end",
        "PageUp" => "pageup",
        "PageDown" => "pagedown",
        _ => return None,
    };
    Some(name.to_owned())
}

/// The key a DOM key value names, for a source without key codes.
fn key_of_key(key: &str) -> Option<String> {
    let named = match key {
        " " => Some("space"),
        "Enter" => Some("enter"),
        "Escape" => Some("escape"),
        "Tab" => Some("tab"),
        "Backspace" => Some("backspace"),
        "Delete" => Some("delete"),
        "Insert" => Some("insert"),
        "ArrowUp" => Some("up"),
        "ArrowDown" => Some("down"),
        "ArrowLeft" => Some("left"),
        "ArrowRight" => Some("right"),
        "Home" => Some("home"),
        "End" => Some("end"),
        "PageUp" => Some("pageup"),
        "PageDown" => Some("pagedown"),
        _ => None,
    };
    if let Some(name) = named {
        return Some(name.to_owned());
    }
    let lower = key.to_ascii_lowercase();
    if known_key(&lower) && lower.chars().count() == 1 {
        return Some(lower);
    }
    function_key(&lower).map(|_| lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys_of_action(list: &[ActionKeys], action: &str) -> Vec<String> {
        list.iter()
            .find(|a| a.action == action)
            .map(|a| a.keys.clone())
            .unwrap_or_default()
    }

    #[test]
    fn flutter_ids_read_back_as_the_same_keys() {
        for text in [
            "shift+44",
            "4294968066",
            "ctrl+shift+110",
            "4294969345",
            "32",
        ] {
            let combo = Combo::of_flutter_id(text).expect(text);
            assert_eq!(combo.flutter_id(), text);
        }
        let left = Combo::of_flutter_id("4294968066").expect("left");
        assert_eq!(left.keystroke(), "left");
        assert_eq!(
            Combo::of_flutter_id("shift+44").expect("<").keystroke(),
            "shift+,"
        );
        // The numpad's plus has no NSH name.
        assert!(Combo::of_flutter_id("8589935147").is_none());
    }

    #[test]
    fn a_changed_key_leaves_the_action_that_had_it() {
        let saved = with_keys("", "lightsOff", vec![Combo::plain("t")], false);
        assert_eq!(saved, r#"{"lightsOff":["116"]}"#);
        let keys = keys_of(&read_saved(&saved), false);
        let of = |action: &str| {
            keys.iter()
                .find(|(a, _)| *a == action)
                .map(|(_, k)| k.iter().map(Combo::keystroke).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        assert_eq!(of("lightsOff"), vec!["t"]);
        assert!(of("theater").is_empty());
        // A page action keeps a key a player action took.
        let saved = with_keys("", "fullscreen", vec![Combo::plain("home")], false);
        let keys = Shortcuts::keys(saved.clone());
        assert!(keys_of_action(&keys, "start").is_empty());
        assert_eq!(keys_of_action(&keys, "top"), vec!["home"]);
        // Back to the defaults, nothing is saved.
        let back = Shortcuts::reset(saved, "fullscreen".into());
        let back = Shortcuts::reset(back, "start".into());
        assert_eq!(back, "{}");
    }

    #[test]
    fn digits_and_unknown_keys_are_never_given() {
        let saved = Shortcuts::set(
            String::new(),
            "mute".into(),
            vec!["5".into(), "hyper+k".into(), "ctrl+5".into()],
        );
        assert_eq!(
            keys_of_action(&Shortcuts::keys(saved), "mute"),
            vec!["ctrl+5"]
        );
        assert_eq!(
            Shortcuts::set(String::new(), "nothing".into(), vec!["m".into()]),
            ""
        );
    }

    #[test]
    fn presses_name_their_keys() {
        let pressed = |key: &str, code: &str, shift: bool| {
            Shortcuts::pressed(key.into(), code.into(), false, false, shift, false)
        };
        assert_eq!(pressed("<", "Comma", true), "shift+,");
        assert_eq!(pressed("ArrowLeft", "ArrowLeft", false), "left");
        assert_eq!(pressed("ф", "KeyA", false), "a");
        assert_eq!(pressed("k", "", false), "k");
        assert_eq!(pressed("Shift", "ShiftLeft", true), "");
        assert_eq!(pressed("3", "Digit3", false), "");
        assert_eq!(pressed("F5", "F5", false), "f5");
    }
}
