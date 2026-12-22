//! The storage a sync folder lives on, chosen by the learner: a WebDAV
//! server (坚果云, Nextcloud, a NAS), OneDrive's app folder, Dropbox's, or
//! Google Drive's hidden app data folder.
//! Lumtub runs no server of its own; every file here is already sealed
//! (see [crate::sync_crypto]).
//!
//! The folder holds `key.json`, `state.bin` and `blobs/<name>`. Writing
//! `state.bin` is conditional on the version read (ETag or Dropbox rev),
//! so two devices writing at once see a conflict and merge again; where a
//! server ignores the condition nothing is lost either, because every
//! device keeps its own data and merges it back in on its next sync.
//! Google Drive has no conditional write: its file's version is checked
//! just before the write instead, which narrows the window to a moment
//! and leaves the rest to that same merging back.

use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::{Method, RequestBuilder, Response, StatusCode, Url};
use serde_json::{Value, json};
use std::net::IpAddr;
use std::time::Duration;

/// The most one file read from the storage may be.
pub const MAX_FILE: usize = 96 << 20;

/// How long one request may take, a large blob on a slow line included.
const TIMEOUT: Duration = Duration::from_secs(120);

/// Why the storage did not do what was asked.
#[derive(Debug, PartialEq)]
pub enum RemoteError {
    /// The sign-in or password was refused: sign in again.
    Auth,
    /// Too many requests or the service is busy: try later.
    Busy,
    /// The storage is full.
    Full,
    Other(String),
}

impl RemoteError {
    pub fn code(&self) -> &'static str {
        match self {
            RemoteError::Auth => "auth",
            RemoteError::Busy => "busy",
            RemoteError::Full => "full",
            RemoteError::Other(_) => "network",
        }
    }

    pub fn message(&self) -> String {
        match self {
            RemoteError::Other(message) => message.clone(),
            other => other.code().to_string(),
        }
    }
}

impl From<reqwest::Error> for RemoteError {
    fn from(e: reqwest::Error) -> Self {
        // Without the address, which may carry a user name.
        RemoteError::Other(e.without_url().to_string())
    }
}

/// When a write may happen.
#[derive(Clone, Copy)]
pub enum Condition<'a> {
    Always,
    /// Only if the file is not there yet.
    Absent,
    /// Only if the file is still the version read (its ETag or rev).
    Unchanged(&'a str),
}

/// A file read, and the version it was.
pub struct Got {
    pub body: Vec<u8>,
    pub version: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Put {
    Done,
    /// The file changed or appeared since it was read.
    Conflict,
}

#[derive(Clone)]
pub enum Remote {
    WebDav {
        /// The folder, ending in `/`.
        base: Url,
        user: String,
        password: String,
    },
    Dropbox {
        token: String,
    },
    OneDrive {
        token: String,
    },
    GoogleDrive {
        token: String,
    },
}

/// A file in Google Drive's app data folder.
struct DriveFile {
    id: String,
    version: Option<String>,
}

const DRIVE: &str = "https://www.googleapis.com/drive/v3/files";
const DRIVE_UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";

/// Larger uploads to Drive go in a resumable session; smaller ones in one
/// request.
const DRIVE_SIMPLE: usize = 5 << 20;

const GRAPH: &str = "https://graph.microsoft.com/v1.0/me/drive/special/approot";

/// Whether [host] is this computer or the home network, where a WebDAV
/// server may answer without TLS.
fn local_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00,
        Err(_) => host == "localhost" || host.ends_with(".local"),
    }
}

impl Remote {
    /// The storage a request names: `{kind: "webdav", url, user,
    /// password}`, or `{kind, token}` for `dropbox`, `onedrive` and
    /// `googledrive`.
    pub fn from_json(value: &Value) -> Result<Remote, String> {
        let text = |name| {
            value
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        match value.get("kind").and_then(Value::as_str) {
            Some("webdav") => {
                let mut url = Url::parse(text("url").trim()).map_err(|_| "bad-url".to_string())?;
                let secure =
                    url.scheme() == "https" || (url.scheme() == "http" && local_host(&url));
                if !secure || url.cannot_be_a_base() || !url.username().is_empty() {
                    return Err("bad-url".into());
                }
                url.set_query(None);
                url.set_fragment(None);
                if !url.path().ends_with('/') {
                    let path = format!("{}/", url.path());
                    url.set_path(&path);
                }
                let base = url.join("Lumtub/").map_err(|_| "bad-url".to_string())?;
                Ok(Remote::WebDav {
                    base,
                    user: text("user"),
                    password: text("password"),
                })
            }
            Some("dropbox") => Ok(Remote::Dropbox {
                token: text("token"),
            }),
            Some("onedrive") => Ok(Remote::OneDrive {
                token: text("token"),
            }),
            Some("googledrive") => Ok(Remote::GoogleDrive {
                token: text("token"),
            }),
            _ => Err("no such storage".into()),
        }
    }

    fn request(&self, method: Method, url: Url) -> RequestBuilder {
        let builder = lumtub_net::http::client()
            .request(method, url)
            .timeout(TIMEOUT);
        match self {
            Remote::WebDav { user, password, .. } => builder.basic_auth(user, Some(password)),
            Remote::Dropbox { token }
            | Remote::OneDrive { token }
            | Remote::GoogleDrive { token } => builder.bearer_auth(token),
        }
    }

    fn graph(name: &str, tail: &str) -> Result<Url, RemoteError> {
        Url::parse(&format!("{GRAPH}:/{name}:{tail}"))
            .map_err(|e| RemoteError::Other(e.to_string()))
    }

    fn dav(base: &Url, name: &str) -> Result<Url, RemoteError> {
        base.join(name)
            .map_err(|e| RemoteError::Other(e.to_string()))
    }

    /// Makes the folders a WebDAV server needs; the others make them on
    /// the first write.
    pub async fn prepare(&self) -> Result<(), RemoteError> {
        let Remote::WebDav { base, .. } = self else {
            return Ok(());
        };
        for url in [base.clone(), Remote::dav(base, "blobs/")?] {
            let mkcol = Method::from_bytes(b"MKCOL").expect("MKCOL is a valid method");
            let status = self.request(mkcol, url).send().await?.status();
            // 405: already there; some servers answer 301 or 409 for that.
            if !(status.is_success() || matches!(status.as_u16(), 405 | 301 | 409)) {
                return Err(failure(status, ""));
            }
        }
        Ok(())
    }

    pub async fn get(&self, name: &str) -> Result<Option<Got>, RemoteError> {
        match self {
            Remote::WebDav { base, .. } => {
                let response = self
                    .request(Method::GET, Remote::dav(base, name)?)
                    .send()
                    .await?;
                if response.status() == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                let version = header(response.headers(), "etag");
                let body = body(ok(response).await?).await?;
                Ok(Some(Got { body, version }))
            }
            Remote::Dropbox { .. } => {
                let arg = json!({ "path": format!("/{name}") }).to_string();
                let response = self
                    .request(
                        Method::POST,
                        Url::parse("https://content.dropboxapi.com/2/files/download")
                            .expect("a fixed address parses"),
                    )
                    .header("Dropbox-API-Arg", arg)
                    .send()
                    .await?;
                if response.status() == StatusCode::CONFLICT {
                    let text = String::from_utf8_lossy(&body(response).await?).into_owned();
                    return if text.contains("not_found") {
                        Ok(None)
                    } else {
                        Err(RemoteError::Other(dropbox_error(&text)))
                    };
                }
                let version = header(response.headers(), "dropbox-api-result")
                    .and_then(|r| serde_json::from_str::<Value>(&r).ok())
                    .and_then(|r| r.get("rev")?.as_str().map(str::to_string));
                let body = body(ok(response).await?).await?;
                Ok(Some(Got { body, version }))
            }
            Remote::OneDrive { .. } => {
                let response = self
                    .request(Method::GET, Remote::graph(name, "")?)
                    .send()
                    .await?;
                if response.status() == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                let item = body(ok(response).await?).await?;
                let item = serde_json::from_slice::<Value>(&item)
                    .map_err(|e| RemoteError::Other(e.to_string()))?;
                let version = item.get("eTag").and_then(Value::as_str).map(str::to_string);
                let link = item
                    .get("@microsoft.graph.downloadUrl")
                    .and_then(Value::as_str)
                    .and_then(|u| Url::parse(u).ok())
                    .filter(|u| u.scheme() == "https")
                    .ok_or_else(|| RemoteError::Other("OneDrive gave no download link".into()))?;
                // The link carries its own short-lived grant; the token
                // stays with Microsoft Graph.
                let response = lumtub_net::http::client()
                    .get(link)
                    .timeout(TIMEOUT)
                    .send()
                    .await?;
                let body = body(ok(response).await?).await?;
                Ok(Some(Got { body, version }))
            }
            Remote::GoogleDrive { .. } => {
                let Some(file) = self.drive_find(name).await?.into_iter().next() else {
                    return Ok(None);
                };
                let response = self
                    .request(Method::GET, Remote::drive_url(&file.id, "alt=media")?)
                    .send()
                    .await?;
                if response.status() == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                let body = body(ok(response).await?).await?;
                Ok(Some(Got {
                    body,
                    version: file.version,
                }))
            }
        }
    }

    pub async fn put(
        &self,
        name: &str,
        data: Vec<u8>,
        condition: Condition<'_>,
    ) -> Result<Put, RemoteError> {
        if let Remote::GoogleDrive { .. } = self {
            return self.drive_put(name, data, condition).await;
        }
        let response = match self {
            Remote::WebDav { base, .. } => {
                let mut request = self.request(Method::PUT, Remote::dav(base, name)?);
                request = match condition {
                    Condition::Always => request,
                    Condition::Absent => request.header("If-None-Match", "*"),
                    Condition::Unchanged(tag) => request.header("If-Match", tag),
                };
                request
                    .header("Content-Type", "application/octet-stream")
                    .body(data)
                    .send()
                    .await?
            }
            Remote::Dropbox { .. } => {
                let mode = match condition {
                    Condition::Always => json!("overwrite"),
                    Condition::Absent => json!("add"),
                    Condition::Unchanged(rev) => json!({ ".tag": "update", "update": rev }),
                };
                let arg = json!({
                    "path": format!("/{name}"),
                    "mode": mode,
                    "autorename": false,
                    "mute": true,
                    "strict_conflict": true,
                });
                let response = self
                    .request(
                        Method::POST,
                        Url::parse("https://content.dropboxapi.com/2/files/upload")
                            .expect("a fixed address parses"),
                    )
                    .header("Dropbox-API-Arg", arg.to_string())
                    .header("Content-Type", "application/octet-stream")
                    .body(data)
                    .send()
                    .await?;
                if response.status() == StatusCode::CONFLICT {
                    let text = String::from_utf8_lossy(&body(response).await?).into_owned();
                    return if text.contains("conflict") {
                        Ok(Put::Conflict)
                    } else if text.contains("insufficient_space") {
                        Err(RemoteError::Full)
                    } else {
                        Err(RemoteError::Other(dropbox_error(&text)))
                    };
                }
                response
            }
            Remote::OneDrive { .. } => {
                let tail = match condition {
                    Condition::Absent => "/content?@microsoft.graph.conflictBehavior=fail",
                    _ => "/content",
                };
                let mut request = self.request(Method::PUT, Remote::graph(name, tail)?);
                if let Condition::Unchanged(tag) = condition {
                    request = request.header("If-Match", tag);
                }
                request
                    .header("Content-Type", "application/octet-stream")
                    .body(data)
                    .send()
                    .await?
            }
            Remote::GoogleDrive { .. } => unreachable!("Drive writes go through drive_put"),
        };
        match response.status().as_u16() {
            412 => Ok(Put::Conflict),
            409 if matches!(self, Remote::OneDrive { .. }) => Ok(Put::Conflict),
            _ => ok(response).await.map(|_| Put::Done),
        }
    }

    pub async fn delete(&self, name: &str) -> Result<(), RemoteError> {
        let response = match self {
            Remote::WebDav { base, .. } => {
                self.request(Method::DELETE, Remote::dav(base, name)?)
                    .send()
                    .await?
            }
            Remote::Dropbox { .. } => {
                self.request(
                    Method::POST,
                    Url::parse("https://api.dropboxapi.com/2/files/delete_v2")
                        .expect("a fixed address parses"),
                )
                .header("Content-Type", "application/json")
                .body(json!({ "path": format!("/{name}") }).to_string())
                .send()
                .await?
            }
            Remote::OneDrive { .. } => {
                self.request(Method::DELETE, Remote::graph(name, "")?)
                    .send()
                    .await?
            }
            Remote::GoogleDrive { .. } => {
                for file in self.drive_find(name).await? {
                    let response = self
                        .request(Method::DELETE, Remote::drive_url(&file.id, "")?)
                        .send()
                        .await?;
                    if response.status() != StatusCode::NOT_FOUND {
                        ok(response).await?;
                    }
                }
                return Ok(());
            }
        };
        if matches!(response.status().as_u16(), 404 | 409) {
            return Ok(());
        }
        ok(response).await.map(|_| ())
    }

    /// The names in `blobs/`.
    pub async fn blobs(&self) -> Result<Vec<String>, RemoteError> {
        let mut names = Vec::new();
        match self {
            Remote::WebDav { base, .. } => {
                let propfind = Method::from_bytes(b"PROPFIND").expect("PROPFIND is a valid method");
                let response = self
                    .request(propfind, Remote::dav(base, "blobs/")?)
                    .header("Depth", "1")
                    .header("Content-Type", "application/xml")
                    .body(r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/></d:prop></d:propfind>"#)
                    .send()
                    .await?;
                if response.status() == StatusCode::NOT_FOUND {
                    return Ok(names);
                }
                let text = String::from_utf8_lossy(&body(ok(response).await?).await?).into_owned();
                names.extend(dav_names(&text));
            }
            Remote::Dropbox { .. } => {
                let mut url = "https://api.dropboxapi.com/2/files/list_folder";
                let mut arg = json!({ "path": "/blobs", "limit": 2000 });
                loop {
                    let response = self
                        .request(
                            Method::POST,
                            Url::parse(url).expect("a fixed address parses"),
                        )
                        .header("Content-Type", "application/json")
                        .body(arg.to_string())
                        .send()
                        .await?;
                    if response.status() == StatusCode::CONFLICT {
                        return Ok(names);
                    }
                    let page = body(ok(response).await?).await?;
                    let page = serde_json::from_slice::<Value>(&page)
                        .map_err(|e| RemoteError::Other(e.to_string()))?;
                    for entry in page
                        .get("entries")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        if let Some(name) = entry.get("name").and_then(Value::as_str) {
                            names.push(name.to_string());
                        }
                    }
                    match page.get("cursor").and_then(Value::as_str) {
                        Some(cursor) if page.get("has_more") == Some(&Value::Bool(true)) => {
                            url = "https://api.dropboxapi.com/2/files/list_folder/continue";
                            arg = json!({ "cursor": cursor });
                        }
                        _ => break,
                    }
                }
            }
            Remote::OneDrive { .. } => {
                let mut next = Some(Remote::graph("blobs", "/children?$select=name&$top=999")?);
                while let Some(url) = next.take() {
                    let response = self.request(Method::GET, url).send().await?;
                    if response.status() == StatusCode::NOT_FOUND {
                        return Ok(names);
                    }
                    let page = body(ok(response).await?).await?;
                    let page = serde_json::from_slice::<Value>(&page)
                        .map_err(|e| RemoteError::Other(e.to_string()))?;
                    for entry in page
                        .get("value")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        if let Some(name) = entry.get("name").and_then(Value::as_str) {
                            names.push(name.to_string());
                        }
                    }
                    next = page
                        .get("@odata.nextLink")
                        .and_then(Value::as_str)
                        .and_then(|u| Url::parse(u).ok())
                        .filter(|u| {
                            u.scheme() == "https" && u.host_str() == Some("graph.microsoft.com")
                        });
                }
            }
            Remote::GoogleDrive { .. } => {
                for (name, _) in self.drive_list("trashed = false").await? {
                    if let Some(blob) = name.strip_prefix("blobs/") {
                        names.push(blob.to_string());
                    }
                }
            }
        }
        Ok(names)
    }

    fn drive_url(id: &str, query: &str) -> Result<Url, RemoteError> {
        let mut url = Url::parse(DRIVE).expect("a fixed address parses");
        url.path_segments_mut()
            .map_err(|()| RemoteError::Other("bad Drive address".into()))?
            .push(id);
        url.set_query((!query.is_empty()).then_some(query));
        Ok(url)
    }

    /// The files of the app data folder matching [query] (Drive's search
    /// syntax), oldest first: name and file.
    async fn drive_list(&self, query: &str) -> Result<Vec<(String, DriveFile)>, RemoteError> {
        let mut out = Vec::new();
        let mut page_token: Option<String> = None;
        loop {
            let mut url = Url::parse(DRIVE).expect("a fixed address parses");
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("spaces", "appDataFolder")
                    .append_pair("q", query)
                    .append_pair("orderBy", "createdTime")
                    .append_pair("pageSize", "1000")
                    .append_pair("fields", "nextPageToken,files(id,name,version)");
                if let Some(token) = &page_token {
                    q.append_pair("pageToken", token);
                }
            }
            let response = self.request(Method::GET, url).send().await?;
            let page = body(ok(response).await?).await?;
            let page = serde_json::from_slice::<Value>(&page)
                .map_err(|e| RemoteError::Other(e.to_string()))?;
            for file in page
                .get("files")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let (Some(id), Some(name)) = (
                    file.get("id").and_then(Value::as_str),
                    file.get("name").and_then(Value::as_str),
                ) else {
                    continue;
                };
                let version = file.get("version").and_then(|v| match v {
                    Value::String(s) => Some(s.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                });
                out.push((
                    name.to_string(),
                    DriveFile {
                        id: id.to_string(),
                        version,
                    },
                ));
            }
            match page.get("nextPageToken").and_then(Value::as_str) {
                Some(token) if !token.is_empty() => page_token = Some(token.to_string()),
                _ => break,
            }
        }
        Ok(out)
    }

    /// The files called [name], oldest first; the oldest is the one read,
    /// so every device picks the same when two were made at once.
    async fn drive_find(&self, name: &str) -> Result<Vec<DriveFile>, RemoteError> {
        let quoted = name.replace('\\', "\\\\").replace('\'', "\\'");
        let query = format!("name = '{quoted}' and trashed = false");
        Ok(self
            .drive_list(&query)
            .await?
            .into_iter()
            .filter(|(n, _)| n == name)
            .map(|(_, f)| f)
            .collect())
    }

    async fn drive_put(
        &self,
        name: &str,
        data: Vec<u8>,
        condition: Condition<'_>,
    ) -> Result<Put, RemoteError> {
        let found = self.drive_find(name).await?;
        let existing = found.first();
        match (condition, existing) {
            (Condition::Absent, Some(_)) => return Ok(Put::Conflict),
            (Condition::Unchanged(_), None) => return Ok(Put::Conflict),
            (Condition::Unchanged(version), Some(file))
                if file.version.as_deref() != Some(version) =>
            {
                return Ok(Put::Conflict);
            }
            _ => {}
        }
        let (method, base, metadata) = match existing {
            Some(file) => {
                let mut url = Url::parse(DRIVE_UPLOAD).expect("a fixed address parses");
                url.path_segments_mut()
                    .map_err(|()| RemoteError::Other("bad Drive address".into()))?
                    .push(&file.id);
                (Method::PATCH, url, json!({}))
            }
            None => (
                Method::POST,
                Url::parse(DRIVE_UPLOAD).expect("a fixed address parses"),
                json!({ "name": name, "parents": ["appDataFolder"] }),
            ),
        };
        let response = if data.len() > DRIVE_SIMPLE {
            let mut url = base;
            url.set_query(Some("uploadType=resumable"));
            let start = self
                .request(method, url)
                .header("Content-Type", "application/json; charset=UTF-8")
                .header("X-Upload-Content-Type", "application/octet-stream")
                .body(metadata.to_string())
                .send()
                .await?;
            let start = ok(start).await?;
            let session = header(start.headers(), "location")
                .and_then(|l| Url::parse(&l).ok())
                .filter(|u| u.scheme() == "https" && u.host_str() == Some("www.googleapis.com"))
                .ok_or_else(|| RemoteError::Other("Drive gave no upload address".into()))?;
            self.request(Method::PUT, session)
                .header("Content-Type", "application/octet-stream")
                .body(data)
                .send()
                .await?
        } else if existing.is_some() {
            let mut url = base;
            url.set_query(Some("uploadType=media"));
            self.request(method, url)
                .header("Content-Type", "application/octet-stream")
                .body(data)
                .send()
                .await?
        } else {
            let mut url = base;
            url.set_query(Some("uploadType=multipart"));
            let mut seed = [0u8; 12];
            getrandom::fill(&mut seed).map_err(|e| RemoteError::Other(e.to_string()))?;
            let boundary = format!("lumtub{}", crate::sync_crypto::hex(&seed));
            let mut payload = format!(
                "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .into_bytes();
            payload.extend_from_slice(&data);
            payload.extend_from_slice(format!("\r\n--{boundary}--").as_bytes());
            self.request(method, url)
                .header(
                    "Content-Type",
                    format!("multipart/related; boundary={boundary}"),
                )
                .body(payload)
                .send()
                .await?
        };
        ok(response).await.map(|_| Put::Done)
    }
}

/// The last path segments a PROPFIND answer lists, the folder itself left
/// out: every `<…:href>` whose text ends in a plain name.
pub fn dav_names(xml: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find("href>") {
        rest = &rest[open + 5..];
        let Some(close) = rest.find('<') else { break };
        let href = rest[..close].trim();
        rest = &rest[close..];
        let Some(name) = href.trim_end_matches('/').rsplit('/').next() else {
            continue;
        };
        if href.ends_with('/') || !crate::learning_backup::plain_name(name) {
            continue;
        }
        names.push(name.to_string());
    }
    names
}

fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v: &HeaderValue| v.to_str().ok())
        .map(str::to_string)
}

fn dropbox_error(text: &str) -> String {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.get("error_summary")?.as_str().map(str::to_string))
        .unwrap_or_else(|| "Dropbox refused".into())
}

fn failure(status: StatusCode, _body: &str) -> RemoteError {
    match status.as_u16() {
        401 => RemoteError::Auth,
        429 | 503 => RemoteError::Busy,
        507 => RemoteError::Full,
        code => RemoteError::Other(format!("HTTP {code}")),
    }
}

/// [response] when it succeeded; otherwise why not.
async fn ok(response: Response) -> Result<Response, RemoteError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    if status == StatusCode::FORBIDDEN {
        let text = String::from_utf8_lossy(&body(response).await.unwrap_or_default()).into_owned();
        // Google Drive answers too many requests with 403 rateLimitExceeded
        // and a full drive with storageQuotaExceeded; Graph a full drive
        // with quotaLimitReached.
        return Err(if text.contains("ateLimitExceeded") {
            RemoteError::Busy
        } else if text.contains("quota") || text.contains("Quota") {
            RemoteError::Full
        } else {
            RemoteError::Auth
        });
    }
    Err(failure(status, ""))
}

/// The body of [response], refused past [MAX_FILE].
async fn body(mut response: Response) -> Result<Vec<u8>, RemoteError> {
    if response
        .content_length()
        .is_some_and(|n| n > MAX_FILE as u64)
    {
        return Err(RemoteError::Other("file too big".into()));
    }
    let mut out = Vec::new();
    while let Some(piece) = response.chunk().await? {
        if out.len() + piece.len() > MAX_FILE {
            return Err(RemoteError::Other("file too big".into()));
        }
        out.extend_from_slice(&piece);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webdav_needs_tls_off_the_home_network() {
        let dav = |url: &str| Remote::from_json(&json!({"kind": "webdav", "url": url}));
        assert!(dav("https://dav.jianguoyun.com/dav/").is_ok());
        assert!(dav("http://192.168.1.5:8080/remote.php/dav/files/me").is_ok());
        assert!(dav("http://localhost:8080/").is_ok());
        assert!(dav("http://example.com/dav/").is_err());
        assert!(dav("https://me:pw@example.com/dav/").is_err());
        assert!(dav("ftp://example.com/").is_err());
        let Ok(Remote::WebDav { base, .. }) =
            dav("https://cloud.example.com/remote.php/dav/files/me")
        else {
            panic!("parses")
        };
        assert_eq!(
            base.as_str(),
            "https://cloud.example.com/remote.php/dav/files/me/Lumtub/"
        );
    }

    #[test]
    fn reads_propfind_answers() {
        let xml = r#"<d:multistatus xmlns:d="DAV:">
            <d:response><d:href>/dav/Lumtub/blobs/</d:href></d:response>
            <d:response><d:href>/dav/Lumtub/blobs/0123abcd</d:href></d:response>
            <D:response><D:href>https://x/dav/Lumtub/blobs/ffee</D:href></D:response>
            <d:response><d:href>/dav/Lumtub/blobs/..%2f</d:href></d:response>
        </d:multistatus>"#;
        assert_eq!(dav_names(xml), ["0123abcd", "ffee"]);
    }
}
