//! Friendly texts for failures (lib/friendly_error.dart,
//! lib/playback_failure.dart): the core says what went wrong
//! (`lumtub_extractor::failure`), and this picks the sentence a person can act on,
//! in the form `trMessage` reads (the English text, its values after U+001F).

use lumtub_extractor::failure::{self, DownloadError, ErrorKind, ErrorTypes, FailureKind};
use nsh_core::prelude::*;

use crate::youtube::message;

/// The longest failure detail shown, in characters.
const LONGEST_DETAIL: usize = 300;

/// What the Flutter app kept as the error of a download it knew no reason
/// for.
const NO_REASON: &str = "The download failed; see the logs for details";

/// A playback failure as the watch page shows it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PlaybackFailure {
    /// The cause and what to do about it, a message; empty when the core
    /// gave no cause.
    pub reason: String,
    /// The servers that also failed, a message; empty for none.
    pub also: String,
    /// The line of the player's or yt-dlp's text that names the cause.
    pub detail: String,
    /// Whether opening the video again, or resolving it another way, can
    /// help.
    pub retryable: bool,
}

/// The sentence for a request error [text]; [text] itself when it is not a
/// kind this knows.
pub(crate) fn request(text: &str) -> String {
    let (kind, status) = failure::error_kind(text, &ErrorTypes::default());
    let status = status.unwrap_or(403).to_string();
    match kind {
        ErrorKind::Timeout => message("The network timed out; check the network or proxy", &[]),
        ErrorKind::RateLimited => message(
            "Too many requests; YouTube is limiting access for now, try again later",
            &[],
        ),
        ErrorKind::NotPinned => message(
            "A YouTube or Google server answered with a certificate not issued by Google; the connection may be intercepted. If your network inspects HTTPS on purpose, set Certificate authorities to System",
            &[],
        ),
        ErrorKind::RestrictedCa => message(
            "This site's certificate comes from a certificate authority you restricted (Restricted CA trust)",
            &[],
        ),
        ErrorKind::NotLogged => message(
            "This site's certificate is not publicly logged (Certificate Transparency); it may be forged. If your network inspects HTTPS on purpose, set Certificate authorities to System",
            &[],
        ),
        ErrorKind::DistrustedCa => message(
            "This site's certificate comes from a certificate authority Lumtub has stopped trusting",
            &[],
        ),
        ErrorKind::Tls => message(
            "The secure connection failed; the proxy or a certificate may be the cause",
            &[],
        ),
        ErrorKind::Unreachable => message("Can't reach YouTube; check the network or proxy", &[]),
        ErrorKind::GithubLimited => message(
            "GitHub is limiting update checks from this network for now (HTTP {0}); try again later or use another proxy",
            &[&status],
        ),
        ErrorKind::Forbidden => message(
            "YouTube refused the request (403); try again later or use another proxy",
            &[],
        ),
        ErrorKind::Other => text.to_owned(),
    }
}

/// The number in "(os error 28)", the way Rust prints an operating system's
/// error.
fn os_code(text: &str) -> Option<u32> {
    let rest = text.split("os error ").nth(1)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The sentence for a file or folder failure [text] (a Rust `io::Error`), as
/// a sentence about the disk; other errors go through [request]
/// (`friendlyFileError`).
pub(crate) fn file(text: &str) -> String {
    let lower = text.to_lowercase();
    let code = os_code(&lower);
    // Error numbers mean different things on Windows and elsewhere.
    let (full, denied, missing): (&[u32], &[u32], &[u32]) = if cfg!(windows) {
        (&[39, 112], &[5], &[2, 3])
    } else {
        (&[28], &[1, 13, 30], &[2])
    };
    let in_list = |list: &[u32]| code.is_some_and(|c| list.contains(&c));
    let said =
        if lower.contains("no space left") || lower.contains("not enough space") || in_list(full) {
            "The disk is full; free some space and try again"
        } else if lower.contains("permission denied")
            || lower.contains("access is denied")
            || lower.contains("operation not permitted")
            || lower.contains("read-only")
            || in_list(denied)
        {
            "No permission to use that folder; choose another one"
        } else if lower.contains("no such file")
            || lower.contains("cannot find the")
            || in_list(missing)
        {
            "The file or folder wasn't found"
        } else if code.is_some() {
            "Couldn't use the file or folder; check that it is available and try again"
        } else {
            return request(text);
        };
    message(said, &[])
}

/// The sentence for a failure [text] of a file fetched from a server that is
/// not YouTube's; what the server itself answered stays as it is.
pub(crate) fn fetched(text: &str) -> String {
    match failure::error_kind(text, &ErrorTypes::default()).0 {
        ErrorKind::Unreachable => message("Couldn't connect. Check your network or proxy.", &[]),
        ErrorKind::RateLimited | ErrorKind::Forbidden => text.to_owned(),
        _ => file(text),
    }
}

/// The sentence for a download that failed with yt-dlp's output [text].
pub(crate) fn download(text: &str) -> String {
    let said = match failure::download_error(text) {
        DownloadError::DiskFull => "The disk is full; free some space and try again",
        DownloadError::Denied => "No permission to use that folder; choose another one",
        DownloadError::AgeRestricted => "This video is age-restricted and cannot be downloaded",
        DownloadError::BotCheck => {
            "YouTube wants to confirm you're not a bot; sign in or try another network"
        }
        DownloadError::Private => "This video is private",
        DownloadError::MembersOnly => "This video is for channel members only",
        DownloadError::NoFfmpeg => "ffmpeg is needed for this download but was not found",
        DownloadError::NoFormat => "The chosen format isn't available for this video; pick another",
        DownloadError::Region => "This video isn't available in your region",
        DownloadError::Unavailable => "This video isn't available",
        DownloadError::RateLimited => {
            "Too many requests; YouTube is limiting access for now, try again later"
        }
        DownloadError::Forbidden => {
            "YouTube refused the request (403); try again later or use another proxy"
        }
        DownloadError::Unreachable => "Can't reach YouTube; check the network or proxy",
        // A file's error, or one of the app's own sentences, says more than
        // the general one.
        DownloadError::Other if text.contains("(os error ") => return file(text),
        DownloadError::Other
            if !text.is_empty() && !text.starts_with("ERROR:") && text != NO_REASON =>
        {
            return text.to_owned();
        }
        // Shown after "Download failed:", so it does not say that again.
        DownloadError::Other => "see the logs for details",
    };
    message(said, &[])
}

/// The reason for [kind], a message, with the servers [tried] after a 429
/// and the codecs the rules [disabled].
fn reason(
    kind: FailureKind,
    detail: &str,
    signed_in: bool,
    post_quantum: bool,
    tried: &[String],
    disabled: &str,
) -> String {
    let servers = tried.join(", ");
    // Required post-quantum encryption is what keeps a connection from
    // being made or a stream from being read (`underRequiredQuantum`).
    if post_quantum
        && matches!(
            kind,
            FailureKind::Network | FailureKind::Forbidden | FailureKind::Unknown
        )
    {
        return message(
            "Post-quantum encryption is set to Require, and YouTube's video servers don't offer it yet, so Lumtub refused to connect. Set Settings › Network › Post-quantum encryption to Prefer to play videos",
            &[],
        );
    }
    match kind {
        FailureKind::MembersOnly if signed_in => message(
            "This video is for the channel's members only, and the account signed in under Browser sign-in isn't a member",
            &[],
        ),
        FailureKind::MembersOnly => message(
            "This video is for the channel's members only. If you're a member, sign in under Settings › YouTube account › Browser sign-in to play it",
            &[],
        ),
        FailureKind::Unavailable => message(
            "This video can't be watched (private, deleted, or region or age restricted)",
            &[],
        ),
        FailureKind::Upcoming => message(
            "This stream hasn't started yet. It will play as soon as it begins",
            &[],
        ),
        FailureKind::RateLimited if tried.is_empty() => message(
            "YouTube is rate-limiting requests (429). Preloading is paused for 10 minutes. Try playing again in a few minutes, or switch proxy nodes.",
            &[],
        ),
        FailureKind::RateLimited => message(
            "YouTube is temporarily rate-limiting requests (429), and {0} also failed. Preloading is paused for 10 minutes. Try again in a few minutes or switch proxy node.",
            &[&servers],
        ),
        FailureKind::BotCheck => message(
            "YouTube requires a \"not a robot\" check, meaning the current IP is flagged. Try another proxy node, or choose Piped or Invidious in Settings › Playback › Playback source",
            &[],
        ),
        FailureKind::Challenge => message(
            "Couldn't solve YouTube's JavaScript challenge, usually because yt-dlp is outdated. Checking for component updates now; restart Lumtub after updating.",
            &[],
        ),
        FailureKind::Forbidden => message(
            "YouTube rejected the video URL (403). Re-parsing still failed. Try another proxy node, or choose Piped or Invidious in Settings › Playback › Playback source",
            &[],
        ),
        FailureKind::NoFormat if disabled.is_empty() => message("No playable video stream.", &[]),
        FailureKind::NoFormat => message(
            "No playable video stream matches the format rules (disabled: {0}). You can change this under Settings → Video settings.",
            &[disabled],
        ),
        FailureKind::Network => message("Couldn't connect. Check your network or proxy.", &[]),
        FailureKind::Unknown if failure::is_bare_open_failure(detail) => message(
            "The player couldn't open the video stream, and gave no reason. Settings › Network › Network check shows which part is blocked.",
            &[],
        ),
        FailureKind::Unknown => String::new(),
    }
}

/// What the player's and yt-dlp's [messages] say about why a video did not
/// play.
pub(crate) fn playback_failure(
    messages: &[String],
    signed_in: bool,
    post_quantum: bool,
    tried: &[String],
    disabled: &str,
) -> PlaybackFailure {
    let found = failure::classify(messages);
    let shown: String = found.detail.chars().take(LONGEST_DETAIL).collect();
    let long = found.detail.chars().count() > LONGEST_DETAIL;
    let kind = found.kind;
    let also =
        if tried.is_empty() || matches!(kind, FailureKind::RateLimited | FailureKind::Upcoming) {
            String::new()
        } else {
            message(" (also tried {0})", &[&tried.join(", ")])
        };
    PlaybackFailure {
        reason: reason(
            kind,
            &found.detail,
            signed_in,
            post_quantum,
            tried,
            disabled,
        ),
        also,
        detail: if kind == FailureKind::Upcoming {
            String::new()
        } else if long {
            format!("{shown}…")
        } else {
            shown
        },
        retryable: matches!(
            kind,
            FailureKind::Network | FailureKind::Forbidden | FailureKind::Unknown
        ),
    }
}

/// Friendly texts for failures, for the pages.
#[module]
pub struct Failures;

#[module]
impl Failures {
    /// The sentence for a request error, as a message; the text itself when
    /// it says nothing this knows.
    pub fn request(text: String) -> String {
        request(&text)
    }

    /// The sentence for a file or folder that could not be used, as a
    /// message.
    pub fn file(text: String) -> String {
        file(&text)
    }

    /// The sentence for a failed download, as a message.
    pub fn download(text: String) -> String {
        download(&text)
    }

    /// Why a video did not play, from the messages of the player and of
    /// yt-dlp; [tried] are the servers that also failed, [disabled] the
    /// codecs the rules turned off.
    pub fn playback(
        messages: Vec<String>,
        signed_in: bool,
        post_quantum: bool,
        tried: Vec<String>,
        disabled: String,
    ) -> PlaybackFailure {
        let tried = if tried.is_empty() {
            crate::youtube::servers_tried()
        } else {
            tried
        };
        let disabled = if disabled.is_empty() {
            crate::formats::disabled_names()
        } else {
            disabled
        };
        playback_failure(&messages, signed_in, post_quantum, &tried, &disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_has_its_sentence() {
        assert!(request("connection timed out").starts_with("The network timed out"));
        assert_eq!(request("something odd"), "something odd");
    }

    #[test]
    fn a_file_from_another_server_does_not_blame_youtube() {
        let lost = "error sending request for url (https://github.com/x/SHA256SUMS)";
        assert_eq!(
            fetched(lost),
            "Couldn't connect. Check your network or proxy."
        );
        assert_eq!(fetched("HTTP 403"), "HTTP 403");
        assert!(fetched("No space left on device (os error 28)").starts_with("The disk is full"));
    }

    #[test]
    fn a_file_error_is_a_sentence_about_the_disk() {
        let full = file("No space left on device (os error 28)");
        assert!(full.starts_with("The disk is full") || cfg!(windows));
        assert!(file("Permission denied (os error 13)").starts_with("No permission"));
        assert!(file("No such file or directory (os error 2)").contains("wasn't found"));
        assert!(file("Broken pipe (os error 32)").starts_with("Couldn't use the file"));
        assert_eq!(file("something odd"), "something odd");
    }

    #[test]
    fn a_failed_download_is_explained() {
        assert_eq!(
            download("No downloadable formats found"),
            "No downloadable formats found"
        );
        assert!(download("ERROR: No space left on device").starts_with("The disk is full"));
        for unknown in ["", "ERROR: odd", NO_REASON] {
            assert_eq!(download(unknown), "see the logs for details");
        }
    }

    #[test]
    fn members_only_asks_for_a_sign_in() {
        let found = playback_failure(
            &["This video is available to this channel's members only".to_owned()],
            false,
            false,
            &[],
            "",
        );
        assert!(found.reason.contains("sign in under Settings"));
        assert!(!found.retryable);
    }
}
