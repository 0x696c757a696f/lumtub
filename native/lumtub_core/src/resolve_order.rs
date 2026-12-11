//! The order in which a video is asked of yt-dlp again after YouTube refused
//! it: the account, other clients, a PO token, the other address family.
//!
//! Dart runs each way and reports how it went; this module decides what
//! comes next. After the first request fails, up to two lanes run at the
//! same time, so the account (when the user allowed it) does not wait for
//! the other ways, each of which takes seconds: the first lane to get the
//! video through wins and the other is stopped. That keeps at most two
//! yt-dlp processes per video, and every lane ends after a fixed number of
//! ways, so the retries are bounded.

use std::os::raw::c_char;

use serde::{Deserialize, Serialize};

use crate::taste::{give_json, text};

/// One way of asking yt-dlp for a video.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    /// As usual, without the account.
    Plain,
    /// With the browser sign-in's cookies.
    Signed,
    /// The same way once more, after a network error.
    Again,
    /// With yt-dlp's default clients, not visionOS alone.
    Clients,
    /// With a PO token.
    Token,
    /// Without the PO token that used to come first, which no longer helps.
    WithoutToken,
    /// Over the other address family (IPv4 or IPv6).
    Family,
    /// Signed in, because the video is for the channel's members.
    Members,
}

/// The lanes a refused video is asked in.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Lane {
    /// The first request, with its own retry.
    #[default]
    First,
    /// The account, after a bot check.
    Account,
    /// Every way without the account.
    Others,
}

/// What Dart knows when it asks for the next way of a lane.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Situation {
    pub lane: Lane,
    /// The ways this lane ran, oldest first.
    pub tried: Vec<Way>,
    /// What the last way of this lane wrote to stderr; for [Lane::Account]
    /// and [Lane::Others], that of the first lane before they started.
    pub error: String,
    /// Whether the first lane ended signed in.
    pub signed: bool,
    /// A prefetch in the background: never signed in, no PO token.
    pub background: bool,
    pub live: bool,
    /// A list marked the video members-only.
    pub members_only: bool,
    /// Someone is signed in with the browser.
    pub signed_in: bool,
    /// The user allows the account after a bot check (设置 › 网络) and this
    /// hour's limit is not used up.
    pub account_allowed: bool,
    /// This network was taken for a bot a moment ago.
    pub recently_blocked: bool,
    /// yt-dlp asks visionOS alone at the moment.
    pub avoiding_tv: bool,
    /// PO tokens can be made here.
    pub tokens: bool,
    /// A PO token goes with every request for a while.
    pub token_first: bool,
    /// Both IPv4 and IPv6 reach YouTube without a proxy.
    pub both_families: bool,
    /// The address family is switched already.
    pub family_switched: bool,
}

/// The longest stderr looked at: yt-dlp's last lines say why it failed.
const MAX_ERROR: usize = 64 << 10;

/// What a failed run's stderr says, lower-cased once.
struct Failure(String);

impl Failure {
    fn new(error: &str) -> Self {
        let start = error.len().saturating_sub(MAX_ERROR);
        let start = (start..=error.len())
            .find(|&i| error.is_char_boundary(i))
            .unwrap_or(0);
        Self(error[start..].to_lowercase())
    }

    fn has(&self, words: &[&str]) -> bool {
        words.iter().any(|w| self.0.contains(w))
    }

    /// YouTube took the address for a bot.
    fn bot_check(&self) -> bool {
        self.has(&[
            "not a bot",
            "confirm you're not",
            "confirm youre not",
            "sign in to confirm",
        ])
    }

    /// Another client or a token may get it through.
    fn other_client_may_help(&self) -> bool {
        self.bot_check()
            || self.has(&[
                "requested format is not available",
                "no video formats found",
                "only images are available",
                "po token",
            ])
    }

    /// A network error worth one more try.
    fn transient(&self) -> bool {
        self.has(&[
            "timed out",
            "connection reset",
            "connection aborted",
            "connection refused",
            "remote end closed",
            "getaddrinfo",
            "incompleteread",
        ]) || self.server_error()
    }

    fn server_error(&self) -> bool {
        let mut rest = self.0.as_str();
        while let Some(at) = rest.find("http error 5") {
            rest = &rest[at + "http error 5".len()..];
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 2 {
                return true;
            }
        }
        false
    }

    fn members_only(&self) -> bool {
        self.has(&[
            "members-only",
            "members only",
            "join this channel",
            "channel's members",
        ])
    }
}

/// The next way of the lane, or `None` when the lane is done.
///
/// O(length of the error + ways tried); a lane has at most four ways.
pub fn next(s: &Situation) -> Option<Way> {
    match s.lane {
        Lane::First => next_first(s),
        Lane::Account => next_account(s),
        Lane::Others => next_others(s),
    }
}

fn next_first(s: &Situation) -> Option<Way> {
    let Some(&last) = s.tried.last() else {
        if s.members_only && s.signed_in {
            return Some(Way::Signed);
        }
        // Refused a moment ago: without the account it would only be refused
        // again, after seconds.
        if !s.background && s.recently_blocked && s.account_allowed {
            return Some(Way::Signed);
        }
        return Some(Way::Plain);
    };
    if s.error.is_empty() {
        return None;
    }
    let failure = Failure::new(&s.error);
    if last == Way::Signed
        && !s.members_only
        && !failure.bot_check()
        && !s.tried.contains(&Way::Plain)
    {
        // The account did not help (its cookies expired, say): asked as usual.
        return Some(Way::Plain);
    }
    if failure.transient() && !s.tried.contains(&Way::Again) {
        return Some(Way::Again);
    }
    None
}

fn next_account(s: &Situation) -> Option<Way> {
    let first_used_it = s.signed || s.tried.contains(&Way::Signed);
    if first_used_it || !s.tried.is_empty() {
        return None;
    }
    let failure = Failure::new(&s.error);
    (!s.background && s.signed_in && s.account_allowed && failure.bot_check())
        .then_some(Way::Signed)
}

/// The ways without the account, in the order they are tried.
const OTHERS: [Way; 5] = [
    Way::Clients,
    Way::Token,
    Way::WithoutToken,
    Way::Family,
    Way::Members,
];

fn next_others(s: &Situation) -> Option<Way> {
    if s.signed {
        return None;
    }
    let failure = Failure::new(&s.error);
    // Each way is tried once, in order, and never one before the last tried.
    let after = s
        .tried
        .iter()
        .filter_map(|w| OTHERS.iter().position(|o| o == w))
        .max()
        .map_or(0, |i| i + 1);
    for &way in &OTHERS[after.min(OTHERS.len())..] {
        let fits = match way {
            Way::Clients => !s.live && s.avoiding_tv && failure.other_client_may_help(),
            Way::Token => {
                s.tokens
                    && !s.token_first
                    && !s.live
                    && !s.background
                    && failure.other_client_may_help()
            }
            Way::WithoutToken => s.token_first,
            Way::Family => failure.bot_check() && !s.family_switched && s.both_families,
            Way::Members => s.signed_in && !s.background && failure.members_only(),
            _ => false,
        };
        if fits {
            return Some(way);
        }
    }
    None
}

/// [next] for the JSON [Situation] [json]: `{"way": …}`, or `{}` when the
/// lane is done or the JSON does not parse.
///
/// # Safety
/// [json] must point to [len] readable bytes (UTF-8). Free the answer with
/// `lumtub_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_resolve_next(json: *const u8, len: usize) -> *mut c_char {
    // SAFETY: The caller passes `json` pointing at `len` readable bytes, per this function's
    // `# Safety`.
    let json = unsafe { text(json, len) };
    let way = serde_json::from_str::<Situation>(json)
        .ok()
        .as_ref()
        .and_then(next);
    give_json(&serde_json::json!({ "way": way }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOT: &str = "ERROR: [youtube] x: Sign in to confirm you're not a bot";

    fn situation(lane: Lane, tried: &[Way], error: &str) -> Situation {
        Situation {
            lane,
            tried: tried.to_vec(),
            error: error.to_owned(),
            signed_in: true,
            account_allowed: true,
            avoiding_tv: true,
            tokens: true,
            both_families: true,
            ..Situation::default()
        }
    }

    #[test]
    fn first_request_is_plain_unless_refused_a_moment_ago_or_for_members() {
        let mut s = situation(Lane::First, &[], "");
        assert_eq!(next(&s), Some(Way::Plain));
        s.recently_blocked = true;
        assert_eq!(next(&s), Some(Way::Signed));
        s.background = true;
        assert_eq!(
            next(&s),
            Some(Way::Plain),
            "prefetches never use the account"
        );
        s.members_only = true;
        assert_eq!(next(&s), Some(Way::Signed));
    }

    #[test]
    fn first_lane_retries_a_network_error_once_and_drops_a_useless_account() {
        let s = situation(
            Lane::First,
            &[Way::Plain],
            "ERROR: HTTP Error 503: Service Unavailable",
        );
        assert_eq!(next(&s), Some(Way::Again));
        let s = situation(Lane::First, &[Way::Plain, Way::Again], "HTTP Error 503");
        assert_eq!(next(&s), None);
        let s = situation(Lane::First, &[Way::Plain], "HTTP Error 50x and 5000");
        assert_eq!(next(&s), None, "only a three-digit 5xx status");
        let s = situation(
            Lane::First,
            &[Way::Signed],
            "ERROR: cookies are no longer valid",
        );
        assert_eq!(next(&s), Some(Way::Plain));
        let s = situation(Lane::First, &[Way::Signed], BOT);
        assert_eq!(
            next(&s),
            None,
            "refused signed in: the other lanes take over"
        );
        let s = situation(Lane::First, &[Way::Plain], BOT);
        assert_eq!(next(&s), None);
    }

    #[test]
    fn the_account_goes_at_once_after_a_bot_check_only_when_allowed() {
        let mut s = situation(Lane::Account, &[], BOT);
        assert_eq!(next(&s), Some(Way::Signed));
        s.tried = vec![Way::Signed];
        assert_eq!(next(&s), None, "once");
        s.tried.clear();
        s.account_allowed = false;
        assert_eq!(next(&s), None);
        s.account_allowed = true;
        s.background = true;
        assert_eq!(next(&s), None);
        s.background = false;
        s.signed = true;
        assert_eq!(next(&s), None, "the first lane was signed in already");
        let s = situation(Lane::Account, &[], "ERROR: Video unavailable");
        assert_eq!(next(&s), None, "only a bot check");
    }

    #[test]
    fn other_ways_go_in_order_each_once() {
        let mut s = situation(Lane::Others, &[], BOT);
        assert_eq!(next(&s), Some(Way::Clients));
        s.tried.push(Way::Clients);
        assert_eq!(next(&s), Some(Way::Token));
        s.tried.push(Way::Token);
        assert_eq!(next(&s), Some(Way::Family));
        s.tried.push(Way::Family);
        assert_eq!(next(&s), None);
        s.tried = vec![Way::Token];
        s.error = "ERROR: Requested format is not available".to_owned();
        assert_eq!(
            next(&s),
            None,
            "no going back, and the family needs a bot check"
        );
    }

    #[test]
    fn a_token_that_came_first_is_dropped_and_nothing_is_asked_signed_in_twice() {
        let mut s = situation(Lane::Others, &[], BOT);
        s.token_first = true;
        s.avoiding_tv = false;
        assert_eq!(next(&s), Some(Way::WithoutToken));
        s.signed = true;
        assert_eq!(next(&s), None);
    }

    #[test]
    fn members_only_asks_signed_in_last() {
        let mut s = situation(Lane::Others, &[], "ERROR: Join this channel to get access");
        assert_eq!(next(&s), Some(Way::Members));
        s.signed_in = false;
        assert_eq!(next(&s), None);
    }

    #[test]
    fn live_and_background_skip_what_they_cannot_use() {
        let mut s = situation(Lane::Others, &[], BOT);
        s.live = true;
        assert_eq!(next(&s), Some(Way::Family));
        s.live = false;
        s.background = true;
        s.avoiding_tv = false;
        assert_eq!(next(&s), Some(Way::Family));
    }

    #[test]
    fn long_and_odd_errors_are_cut_safely() {
        let error = format!("{}{}", "é".repeat(MAX_ERROR), BOT);
        assert!(Failure::new(&error).bot_check());
        assert!(!Failure::new("").transient());
    }

    #[test]
    fn answers_json() {
        let json = r#"{"lane":"others","tried":["clients"],"error":"not a bot","tokens":true}"#;
        // SAFETY: `json` is a live string of that length.
        let answer = unsafe { lumtub_resolve_next(json.as_ptr(), json.len()) };
        // SAFETY: `answer` came from give_json and is freed once, here.
        let text = unsafe { std::ffi::CString::from_raw(answer) };
        assert_eq!(text.to_str().unwrap(), r#"{"way":"token"}"#);
    }
}
