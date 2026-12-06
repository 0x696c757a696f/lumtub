//! Writes the stream settings file for the streams workflow
//! (.github/workflows/streams.yml); see stream_config.rs.
//!
//! `lumtub-streams make SOURCE TABLE OUT` writes `streams.json` to OUT.
//! SOURCE is streams/source.json (`quickClient`, `ytDlpClients`); TABLE is
//! yt-dlp's `INNERTUBE_CLIENTS` as JSON, from which the quick start's
//! client is copied. The version is the time now.
//!
//! `lumtub-streams built-in OUT` writes the values built into the library.
//!
//! `lumtub-streams same A B` exits with 0 when the two files ask the same
//! (their versions aside), 1 when they differ or one does not read.
//! `lumtub-streams same-clients A B` is the same with the phone yt-dlp
//! aside too.
//!
//! `lumtub-streams phone FILE TAG` sets the newest yt-dlp phones may use
//! in FILE; an empty TAG leaves it unset.
//!
//! `lumtub-streams phone-of FILE` prints the phone yt-dlp FILE sets, or
//! nothing.

use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use lumtub_core::stream_config::{self, Config};
use serde_json::{Map, Value};

fn read(path: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}

fn make(source: &str, table: &str, out: &str) -> Result<(), String> {
    let source = read(source)?;
    let table = read(table)?;
    let name = source["quickClient"]
        .as_str()
        .ok_or("source.json lacks quickClient")?;
    let clients = source["ytDlpClients"]
        .as_str()
        .ok_or("source.json lacks ytDlpClients")?;
    let entry = table
        .get(name)
        .ok_or_else(|| format!("yt-dlp no longer has the client {name}"))?;
    // The quick start reads plain addresses only; a client whose addresses
    // need YouTube's JavaScript would give it nothing.
    if entry["REQUIRE_JS_PLAYER"].as_bool() != Some(false) {
        return Err(format!(
            "yt-dlp's {name} client now needs YouTube's JavaScript"
        ));
    }
    let id = entry["INNERTUBE_CONTEXT_CLIENT_NAME"]
        .as_u64()
        .and_then(|id| u32::try_from(id).ok())
        .ok_or_else(|| format!("yt-dlp's {name} client has no number"))?;
    let Some(Value::Object(context)) = entry["INNERTUBE_CONTEXT"].get("client") else {
        return Err(format!("yt-dlp's {name} client has no context"));
    };
    // Only what describes the client; the language and time zone are the
    // quick start's own.
    let context: Map<String, Value> = context
        .iter()
        .filter(|(key, _)| !matches!(key.as_str(), "hl" | "gl" | "timeZone" | "utcOffsetMinutes"))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let version = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let config = stream_config::make(context, id, clients, version)?;
    let json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    std::fs::write(out, json).map_err(|e| format!("{out}: {e}"))
}

fn same(a: &str, b: &str) -> Result<bool, String> {
    let (mut a, b) = (read_config(a)?, read_config(b)?);
    a.version = b.version;
    Ok(a == b)
}

fn read_config(path: &str) -> Result<Config, String> {
    serde_json::from_value(read(path)?).map_err(|e| format!("{path}: {e}"))
}

fn same_clients(a: &str, b: &str) -> Result<bool, String> {
    let (mut a, b) = (read_config(a)?, read_config(b)?);
    a.version = b.version;
    a.yt_dlp_phone.clone_from(&b.yt_dlp_phone);
    Ok(a == b)
}

fn phone(file: &str, tag: &str) -> Result<(), String> {
    let mut config = read_config(file)?;
    config.yt_dlp_phone = (!tag.is_empty()).then(|| tag.to_owned());
    let json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    stream_config::parse(json.as_bytes())?;
    std::fs::write(file, json).map_err(|e| format!("{file}: {e}"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["make", source, table, out] => make(source, table, out).map(|()| true),
        ["built-in", out] => serde_json::to_string_pretty(&stream_config::built_in())
            .map_err(|e| e.to_string())
            .and_then(|json| std::fs::write(out, json).map_err(|e| format!("{out}: {e}")))
            .map(|()| true),
        ["same", a, b] => same(a, b),
        ["same-clients", a, b] => same_clients(a, b),
        ["phone", file, tag] => phone(file, tag).map(|()| true),
        ["phone-of", file] => read_config(file).map(|config| {
            println!("{}", config.yt_dlp_phone.unwrap_or_default());
            true
        }),
        _ => Err(
            "usage: lumtub-streams make SOURCE TABLE OUT | built-in OUT | same A B | \
                  same-clients A B | phone FILE TAG | phone-of FILE"
                .into(),
        ),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
