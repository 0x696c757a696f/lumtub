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
    let read_config = |path: &str| -> Result<Config, String> {
        serde_json::from_value(read(path)?).map_err(|e| format!("{path}: {e}"))
    };
    let (mut a, b) = (read_config(a)?, read_config(b)?);
    a.version = b.version;
    Ok(a == b)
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
        _ => Err("usage: lumtub-streams make SOURCE TABLE OUT | built-in OUT | same A B".into()),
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
