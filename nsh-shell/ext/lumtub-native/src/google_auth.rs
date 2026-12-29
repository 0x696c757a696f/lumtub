//! Google sign-in for a desktop app (lib/google_auth.dart), in the system's
//! browser (`oauth`), for reading the YouTube account and changing it.

use std::time::Duration;

use lumtub_net::http;
use lumtub_net::oauth::{self, Client, Failure, SignIn, Tokens};
use serde_json::Value;

use crate::youtube::message;

/// Reading the account, and the changes the user makes from Lumtub: likes,
/// comments, playlists and subscriptions.
pub(crate) const SCOPE: &str = "https://www.googleapis.com/auth/youtube.force-ssl";
const FULL_SCOPE: &str = "https://www.googleapis.com/auth/youtube";

const REVOKE_ENDPOINT: &str = "https://oauth2.googleapis.com/revoke";

/// Whether a grant of [scope] allows changing the account.
pub(crate) fn can_write(scope: Option<&str>) -> bool {
    scope.is_some_and(|s| s.split(' ').any(|part| part == SCOPE || part == FULL_SCOPE))
}

/// The app's own client, set at build time with `LUMTUB_GOOGLE_CLIENT_ID`
/// and `LUMTUB_GOOGLE_CLIENT_SECRET`; none when the build has none.
pub(crate) fn built_in() -> Option<Client> {
    valid(
        option_env!("LUMTUB_GOOGLE_CLIENT_ID").unwrap_or_default(),
        option_env!("LUMTUB_GOOGLE_CLIENT_SECRET").unwrap_or_default(),
    )
}

/// The client [id] with [secret], when the id is Google's.
pub(crate) fn valid(id: &str, secret: &str) -> Option<Client> {
    let id = id.trim();
    id.ends_with(".apps.googleusercontent.com").then(|| Client {
        id: id.to_owned(),
        secret: secret.trim().to_owned(),
    })
}

/// The client of `google-client.json` (`{"id", "secret"}`), when it is valid.
pub(crate) fn from_json(raw: &Value) -> Option<Client> {
    let text = |key: &str| raw.get(key).and_then(Value::as_str).unwrap_or_default();
    valid(text("id"), text("secret"))
}

/// A sign-in that returns to this device; none when nothing can listen.
pub(crate) fn listen() -> Option<SignIn> {
    SignIn::listen(0, |port| format!("http://127.0.0.1:{port}"))
}

/// The page Google's sign-in starts at.
pub(crate) fn page(sign_in: &SignIn, client: &Client) -> String {
    let more = [
        ("scope", SCOPE),
        // A refresh token, so the user signs in once rather than hourly.
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    sign_in.page(oauth::GOOGLE_PAGE, client, &more)
}

/// What [failure] means to the user.
pub(crate) fn explain(failure: &Failure) -> String {
    match failure {
        Failure::Canceled => message("Sign-in canceled", &[]),
        Failure::TimedOut => message("Sign-in timed out. Please try again", &[]),
        Failure::Refused(code) if code == "access_denied" => message("Authorization revoked", &[]),
        Failure::Refused(code) => message("Google refused the sign-in: {0}", &[code]),
        Failure::Rejected(code) => message("Google sign-in failed ({0})", &[code]),
        Failure::Unreachable => message("Couldn't connect. Check your network or proxy.", &[]),
        Failure::Malformed => message("Google returned a malformed token", &[]),
    }
}

/// New tokens for [refresh_token], which stays the refresh token.
pub(crate) async fn refresh(client: &Client, refresh_token: &str) -> Result<Tokens, Failure> {
    oauth::refresh(oauth::GOOGLE_TOKENS, client, refresh_token).await
}

/// Asks Google to invalidate [token]; failures are ignored because the
/// local copy is deleted either way.
pub(crate) async fn revoke(token: &str) {
    let sent = http::client()
        .post(REVOKE_ENDPOINT)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(oauth::form(&[("token", token)]))
        .timeout(Duration::from_secs(10))
        .send()
        .await;
    if sent.is_err() {
        crate::app_warn!("Could not revoke the sign-in token");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_asks_offline_for_the_account() {
        let client = valid("1.apps.googleusercontent.com", "s").unwrap();
        let page = page(&listen().unwrap(), &client);
        assert!(page.starts_with("https://accounts.google.com/"));
        for part in ["youtube.force-ssl", "access_type=offline", "prompt=consent"] {
            assert!(page.contains(part), "{part}");
        }
    }

    #[test]
    fn writing_needs_the_force_ssl_or_the_full_scope() {
        assert!(can_write(Some(&format!("openid {SCOPE}"))));
        assert!(can_write(Some(FULL_SCOPE)));
        assert!(!can_write(Some(
            "https://www.googleapis.com/auth/youtube.readonly"
        )));
        assert!(!can_write(None));
    }

    #[test]
    fn only_a_client_ending_in_the_google_domain_is_valid() {
        let json = serde_json::json!({"id": " 1.apps.googleusercontent.com ", "secret": " s "});
        assert_eq!(from_json(&json), valid("1.apps.googleusercontent.com", "s"));
        assert!(from_json(&json).is_some());
        assert_eq!(
            from_json(&serde_json::json!({"id": "x", "secret": "s"})),
            None
        );
    }
}
