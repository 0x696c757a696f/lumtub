//! Hides what must not reach the log file: OAuth values, passwords,
//! authorization headers, cookies and signed stream addresses.

use std::net::IpAddr;
use std::os::raw::c_char;

use lumtub_ffi::{give, text};

/// Names whose values are secret, in queries, forms and JSON. A name that
/// starts with another comes before it.
const SECRETS: [&str; 8] = [
    "access_token",
    "refresh_token",
    "id_token",
    "client_secret",
    "code_verifier",
    "code",
    "token",
    "password",
];

/// Authorization schemes whose credentials follow after a space.
const SCHEMES: [&str; 3] = ["bearer", "basic", "sapisidhash"];

/// Headers whose whole value, to the end of the line, is secret.
const COOKIE_HEADERS: [&str; 2] = ["set-cookie:", "cookie:"];

fn is_host(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')
}

/// Whether `s` starts with `name`, ignoring ASCII case.
fn starts_with_ignore_case(s: &str, name: &str) -> bool {
    s.len() >= name.len() && s.as_bytes()[..name.len()].eq_ignore_ascii_case(name.as_bytes())
}

/// The length of the text that shows `s` is a secret's name and separator,
/// such as `refresh_token=` or `"access_token": "`.
fn secret_prefix(s: &str) -> Option<usize> {
    let name = SECRETS
        .iter()
        .find(|name| starts_with_ignore_case(s, name))?;
    let mut at = name.len();
    let rest = |at: usize| s[at..].chars().next();
    if matches!(rest(at), Some('"' | '\'')) {
        at += 1;
    }
    while let Some(c) = rest(at).filter(|c| c.is_whitespace()) {
        at += c.len_utf8();
    }
    if !matches!(rest(at), Some(':' | '=')) {
        return None;
    }
    at += 1;
    while let Some(c) = rest(at).filter(|c| c.is_whitespace()) {
        at += c.len_utf8();
    }
    if matches!(rest(at), Some('"' | '\'')) {
        at += 1;
    }
    Some(at)
}

fn is_secret_value(c: char) -> bool {
    !c.is_whitespace() && !matches!(c, '&' | '"' | '\'' | ',' | '}')
}

/// The length of the run at the start of `s` whose characters pass `keep`.
fn run(s: &str, keep: impl Fn(char) -> bool) -> usize {
    s.find(|c: char| !keep(c)).unwrap_or(s.len())
}

/// Replaces every match that `find` reports at a position of `message`: it
/// returns the length of the part to keep and of the whole match.
fn replace(message: &str, find: impl Fn(&str) -> Option<(usize, usize, &'static str)>) -> String {
    let mut out = String::with_capacity(message.len());
    let mut at = 0;
    while at < message.len() {
        let rest = &message[at..];
        if let Some((keep, whole, with)) = find(rest) {
            out.push_str(&rest[..keep]);
            out.push_str(with);
            at += whole;
        } else {
            let c = rest
                .chars()
                .next()
                .expect("at is below the length, so rest is not empty");
            out.push(c);
            at += c.len_utf8();
        }
    }
    out
}

/// [message] without OAuth values, bearer tokens or the path and query of
/// googlevideo.com addresses, which are signed for one viewer; the host is
/// kept to tell what failed.
pub fn redact(message: &str) -> String {
    let text = replace(message, |s| {
        let scheme = if s.starts_with("https://") {
            8
        } else if s.starts_with("http://") {
            7
        } else {
            return None;
        };
        let host = run(&s[scheme..], is_host);
        let end = scheme + host;
        if !s[scheme..end]
            .to_ascii_lowercase()
            .ends_with("googlevideo.com")
            || !s[end..].starts_with('/')
        {
            return None;
        }
        Some((
            end + 1,
            end + 1 + run(&s[end + 1..], |c| !c.is_whitespace()),
            "…",
        ))
    });
    let text = replace(&text, |s| {
        let keep = secret_prefix(s)?;
        let value = run(&s[keep..], is_secret_value);
        (value > 0).then_some((keep, keep + value, "***"))
    });
    let text = replace(&text, |s| {
        let header = COOKIE_HEADERS
            .iter()
            .find(|name| starts_with_ignore_case(s, name))?;
        let keep = header.len();
        let value = run(&s[keep..], |c| c != '\n' && c != '\r');
        (!s[keep..keep + value].trim().is_empty()).then_some((keep, keep + value, " ***"))
    });
    replace(&text, |s| {
        let scheme = SCHEMES
            .iter()
            .find(|name| starts_with_ignore_case(s, name))?
            .len();
        let space = run(&s[scheme..], char::is_whitespace);
        let value = run(&s[scheme + space..], |c| !c.is_whitespace());
        (space > 0 && value > 0).then_some((scheme + space, scheme + space + value, "***"))
    })
}

/// [message] made fit to copy and send to someone else: what [redact]
/// hides, the last part of every IP address (lib/app/diagnostics.dart
/// `maskedAddress`) and paths on this device. Linear in the text.
pub fn redact_for_sharing(message: &str) -> String {
    mask_paths(&mask_addresses(&redact(message)))
}

fn masked_address(word: &str) -> Option<String> {
    match word.parse().ok()? {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            Some(format!("{a}.{b}.{c}.x"))
        }
        IpAddr::V6(ip) => {
            let [a, b, c, d, ..] = ip.segments();
            Some(format!("{a:x}:{b:x}:{c:x}:{d:x}:…"))
        }
    }
}

fn is_address(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | ':')
}

fn mask_addresses(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let other = run(rest, |c| !is_address(c));
        out.push_str(&rest[..other]);
        rest = &rest[other..];
        let (word, after) = rest.split_at(run(rest, is_address));
        rest = after;
        let trimmed = word.trim_end_matches(['.', ':']);
        if let Some(masked) = masked_address(word) {
            out.push_str(&masked);
        } else if let Some(masked) = masked_address(trimmed) {
            out.push_str(&masked);
            out.push_str(&word[trimmed.len()..]);
        } else {
            // An IPv4 address with a port or a label before it.
            for (i, part) in word.split(':').enumerate() {
                if i > 0 {
                    out.push(':');
                }
                let bare = part.trim_end_matches('.');
                match masked_address(bare) {
                    Some(masked) => {
                        out.push_str(&masked);
                        out.push_str(&part[bare.len()..]);
                    }
                    None => out.push_str(part),
                }
            }
        }
    }
    out
}

/// Whether [s] begins a path on this device: `file://`, `/a/…`, `~/`,
/// `C:\` or a network share.
fn starts_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    if starts_with_ignore_case(s, "file://") || s.starts_with("~/") || s.starts_with("\\\\") {
        return true;
    }
    if bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        return true;
    }
    s.strip_prefix('/').is_some_and(|after| {
        let first = run(after, |c| c != '/' && !c.is_whitespace());
        first > 0 && after[first..].starts_with('/')
    })
}

/// Replaces each path with `…`. A folder name may hold spaces, so a path
/// runs to a quote, the end of the line or the next `: ` or ` · `.
fn mask_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut before = ' ';
    while at < text.len() {
        let rest = &text[at..];
        let boundary = before.is_whitespace() || matches!(before, '"' | '\'' | '(' | '=' | '[');
        if boundary && starts_path(rest) {
            let line = &rest[..run(rest, |c| !matches!(c, '\n' | '\r' | '"' | '\''))];
            let end = [": ", " · "]
                .iter()
                .filter_map(|end| line.find(end))
                .min()
                .unwrap_or(line.len());
            out.push('…');
            at += end;
            before = '…';
            continue;
        }
        let c = rest
            .chars()
            .next()
            .expect("at is below the length, so rest is not empty");
        out.push(c);
        before = c;
        at += c.len_utf8();
    }
    out
}

/// [redact] for Dart. Free the text with `lumtub_string_free`.
///
/// # Safety
/// [message] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_redact(message: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `message` points to `length` readable bytes, per this function's `# Safety`.
    give(redact(unsafe { text(message, length) }).replace('\0', ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_tokens_and_signed_stream_addresses() {
        let line = "POST code=4/0Ab-secret&code_verifier=x refresh_token=1//abc \
            {\"access_token\": \"ya29.zzz\"} Authorization: Bearer ya29.qqq \
            Failed to open https://rr3---sn-abc.googlevideo.com/videoplayback?expire=1&sig=ABC";
        let redacted = redact(line);
        for secret in [
            "4/0Ab-secret",
            "1//abc",
            "ya29.zzz",
            "ya29.qqq",
            "sig=ABC",
            "expire=1",
        ] {
            assert!(!redacted.contains(secret), "{secret} in {redacted}");
        }
        assert_eq!(
            redacted,
            "POST code=***&code_verifier=*** refresh_token=*** {\"access_token\": \"***\"} Authorization: Bearer *** \
             Failed to open https://rr3---sn-abc.googlevideo.com/…"
        );
    }

    #[test]
    fn hides_cookies_passwords_and_other_schemes() {
        assert_eq!(
            redact("Cookie: SID=abc; HSID=def\nnext"),
            "Cookie: ***\nnext"
        );
        assert_eq!(
            redact("authorization: SAPISIDHASH 1_ab"),
            "authorization: SAPISIDHASH ***"
        );
        assert_eq!(
            redact("Authorization: Basic dXNlcjpwYXNz"),
            "Authorization: Basic ***"
        );
        assert_eq!(redact("password=hunter2&x=1"), "password=***&x=1");
        assert_eq!(
            redact("https://RR1---SN-X.GOOGLEVIDEO.COM/videoplayback?sig=1"),
            "https://RR1---SN-X.GOOGLEVIDEO.COM/…"
        );
    }

    #[test]
    fn leaves_other_text_alone() {
        for line in [
            "播放失败 dQw4w9WgXcQ",
            "token",
            "code: ",
            "https://www.youtube.com/watch?v=x",
            "Bearer",
            "http://googlevideo.com",
        ] {
            assert_eq!(redact(line), line);
        }
    }

    #[test]
    fn ignores_case_of_names() {
        assert_eq!(redact("Client_Secret = 'abc'"), "Client_Secret = '***'");
        assert_eq!(
            redact("authorization: bearer\tXYZ"),
            "authorization: bearer\t***"
        );
    }

    #[test]
    fn shared_text_hides_ipv4_and_ipv6_addresses() {
        assert_eq!(
            redact_for_sharing("203.0.113.7 · DE, proxy 10.0.0.2:8080."),
            "203.0.113.x · DE, proxy 10.0.0.x:8080."
        );
        assert_eq!(
            redact_for_sharing("2001:db8:85a3:8d3:1319:8a2e:370:7348 · [2001:db8::1]:443"),
            "2001:db8:85a3:8d3:… · [2001:db8:0:0:…]:443"
        );
        let kept = "Lumtub 0.2.22 · 1920×1080 · 12:30 · lumtub_net::http";
        assert_eq!(redact_for_sharing(kept), kept);
    }

    #[test]
    fn shared_text_hides_stream_addresses_and_local_paths() {
        assert_eq!(
            redact_for_sharing("https://rr1.googlevideo.com/videoplayback?sig=abc&ip=1.2.3.4"),
            "https://rr1.googlevideo.com/…"
        );
        assert_eq!(
            redact_for_sharing("cannot write /home/ann lee/c: denied\nat C:\\Users\\ann\\x"),
            "cannot write …: denied\nat …"
        );
        assert_eq!(
            redact_for_sharing("(file:///home/me/a) 'https://i.ytimg.com/vi/x' and/or"),
            "(…'https://i.ytimg.com/vi/x' and/or"
        );
    }
}
