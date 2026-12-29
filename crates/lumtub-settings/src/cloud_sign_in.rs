//! Signing in to Google Drive, OneDrive or Dropbox for the sync folder
//! (lib/learning/learning_sync.dart `CloudSignIn`), in the system's browser
//! (`oauth`). Only a folder of the app's own is asked for; Google Drive's is
//! its hidden app data folder, which the user's files never see.

use lumtub_net::oauth::{self, Client, Failure, SignIn, Tokens};

/// A service a sync folder can be on once signed in to.
pub struct Cloud {
    /// Its `kind` in `sync_remote`.
    pub kind: &'static str,
    page: &'static str,
    tokens: &'static str,
    /// The address it sends the browser back to, before and after the port,
    /// and the port when only one registered in advance is taken.
    back: (&'static str, &'static str),
    port: u16,
    /// What it is asked for.
    fields: &'static [(&'static str, &'static str)],
}

pub const CLOUDS: [Cloud; 3] = [
    Cloud {
        kind: "googledrive",
        page: oauth::GOOGLE_PAGE,
        tokens: oauth::GOOGLE_TOKENS,
        back: ("http://127.0.0.1:", ""),
        port: 0,
        fields: &[
            ("scope", "https://www.googleapis.com/auth/drive.appdata"),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ],
    },
    Cloud {
        kind: "onedrive",
        page: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
        tokens: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
        back: ("http://localhost:", ""),
        port: 0,
        fields: &[("scope", "Files.ReadWrite.AppFolder offline_access")],
    },
    Cloud {
        kind: "dropbox",
        page: "https://www.dropbox.com/oauth2/authorize",
        tokens: "https://api.dropboxapi.com/oauth2/token",
        back: ("http://127.0.0.1:", "/"),
        port: 47821,
        fields: &[("token_access_type", "offline")],
    },
];

impl Cloud {
    pub fn named(kind: &str) -> Option<&'static Cloud> {
        CLOUDS.iter().find(|cloud| cloud.kind == kind)
    }

    /// Starts a sign-in as [client]: what the browser is to come back to,
    /// and the page it opens.
    pub fn start(&self, client: &Client) -> Option<(SignIn, String)> {
        let (before, after) = self.back;
        let sign_in = SignIn::listen(self.port, |port| format!("{before}{port}{after}"))?;
        let page = sign_in.page(self.page, client, self.fields);
        Some((sign_in, page))
    }

    /// Where the tokens of a sign-in come from ([SignIn::finish]).
    pub fn tokens(&self) -> &'static str {
        self.tokens
    }

    /// New tokens for [refresh_token].
    pub async fn refresh(&self, client: &Client, refresh_token: &str) -> Result<Tokens, Failure> {
        oauth::refresh(self.tokens, client, refresh_token).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_service_is_asked_for_a_folder_of_its_own() {
        let client = Client {
            id: "app".into(),
            secret: "hidden".into(),
        };
        for (kind, host, back, field) in [
            (
                "googledrive",
                "https://accounts.google.com/",
                "http%3A%2F%2F127.0.0.1%3A",
                "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.appdata",
            ),
            (
                "onedrive",
                "https://login.microsoftonline.com/common/",
                "http%3A%2F%2Flocalhost%3A",
                "scope=Files.ReadWrite.AppFolder+offline_access",
            ),
            (
                "dropbox",
                "https://www.dropbox.com/",
                "http%3A%2F%2F127.0.0.1%3A47821%2F",
                "token_access_type=offline",
            ),
        ] {
            let cloud = Cloud::named(kind).unwrap();
            let (_, page) = cloud.start(&client).unwrap();
            assert!(page.starts_with(host), "{page}");
            assert!(page.contains(&format!("redirect_uri={back}")), "{page}");
            assert!(page.contains(field), "{page}");
            assert!(page.contains("client_id=app") && !page.contains("hidden"));
        }
        assert!(Cloud::named("webdav").is_none());
    }
}
