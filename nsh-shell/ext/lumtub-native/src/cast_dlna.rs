//! DLNA / UPnP AV casting (lib/cast/dlna.dart): an SSDP search for media
//! renderers, then SOAP calls to their AVTransport service. What devices
//! send is read by `lumtub_cast::cast_lan`; a device is asked only at the
//! address its answer came from, never at a host it names.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumtub_cast::cast_lan;
use reqwest::Url;
use serde_json::Value;

use crate::cast::{Device, Emit, Found, Media, Protocol, State, Status};
use crate::cast_net;
use crate::translate_lang::is_local_host;

const MEDIA_RENDERER: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
const AV_TRANSPORT: &str = "urn:schemas-upnp-org:service:AVTransport:";
const CONNECTION_MANAGER: &str = "urn:schemas-upnp-org:service:ConnectionManager:";
/// How long a renderer may take to describe itself.
const DESCRIBE: Duration = Duration::from_secs(4);
/// How long it may take to answer a call.
const CALL: Duration = Duration::from_secs(8);
/// How long it may take to tell what it plays.
const PROTOCOLS: Duration = Duration::from_secs(3);

/// The SSDP search for UPnP media renderers.
fn search_request() -> String {
    format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {MEDIA_RENDERER}\r\nUSER-AGENT: Lumtub UPnP/1.1\r\n\r\n"
    )
}

/// The http location of an SSDP search reply (or NOTIFY); none when it
/// names none.
fn parse_ssdp(text: &str) -> Option<Url> {
    let headers = cast_lan::ssdp(text)?;
    let location = Url::parse(headers.get("location")?).ok()?;
    (location.scheme().starts_with("http") && location.host_str().is_some_and(|h| !h.is_empty()))
        .then_some(location)
}

/// Whether [host] (from an address) is [address].
fn same_address(host: &str, address: IpAddr) -> bool {
    host.trim_matches(['[', ']'])
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip == address)
}

/// A UPnP device description, as far as casting needs it.
#[derive(Debug, PartialEq)]
struct Description {
    name: String,
    udn: String,
    /// The AVTransport service's type and control address.
    transport: Option<(String, Url)>,
    /// The ConnectionManager service's type and control address, which
    /// lists what the renderer plays.
    connection: Option<(String, Url)>,
    /// The renderer runs on an iPhone, iPad or Mac, where players take a
    /// transport stream only as HLS.
    apple: bool,
}

/// Whether [a] and [b] name the same host and port.
fn same_host(a: &Url, b: &Url) -> bool {
    a.host_str().map(str::to_lowercase) == b.host_str().map(str::to_lowercase)
        && a.port_or_known_default() == b.port_or_known_default()
}

/// Where a service's [control] path points from [base]. Lebo (乐播)
/// receivers write a bare `_urn:…` path, which reads as a bad scheme; it is
/// a path next to the description.
fn control_address(base: &Url, control: &str) -> Option<Url> {
    base.join(control)
        .or_else(|_| base.join(&format!("./{control}")))
        .ok()
}

/// Reads the description at [location]; control addresses are made
/// absolute against `URLBase` or [location]. A `URLBase` or control
/// address on another host than [location] is ignored, so a device cannot
/// point Lumtub at some other machine.
fn parse_description(xml: &str, location: &Url) -> Description {
    let read = cast_lan::description(xml);
    let text = |name: &str| read.get(name).and_then(Value::as_str);
    let base = text("URLBase")
        .and_then(|b| Url::parse(b).ok())
        .filter(|b| b.scheme().starts_with("http") && same_host(b, location))
        .unwrap_or_else(|| location.clone());
    let service_of = |prefix: &str| {
        read.get("services")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|service| {
                let kind = service.get("type")?.as_str()?;
                let address = control_address(&base, service.get("control")?.as_str()?)?;
                (kind.starts_with(prefix)
                    && address.scheme().starts_with("http")
                    && same_host(&address, location))
                .then(|| (kind.to_owned(), address))
            })
            .next()
    };
    let transport = service_of(AV_TRANSPORT);
    let connection = service_of(CONNECTION_MANAGER);
    let name = text("friendlyName").filter(|n| !n.is_empty());
    let about = [
        "friendlyName",
        "manufacturer",
        "modelName",
        "modelDescription",
    ]
    .iter()
    .filter_map(|tag| text(tag))
    .collect::<Vec<_>>()
    .join(" ");
    Description {
        name: name.or(location.host_str()).unwrap_or_default().to_owned(),
        udn: text("UDN").map_or_else(|| location.to_string(), str::to_owned),
        transport,
        connection,
        apple: looks_apple(&about),
    }
}

/// Whether a renderer described as [about] runs on Apple's systems.
fn looks_apple(about: &str) -> bool {
    const WORDS: [&str; 11] = [
        "iphone", "ipad", "ipod", "ios", "ipados", "tvos", "apple tv", "macos", "mac", "macbook",
        "imac",
    ];
    let about = about.to_lowercase();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    WORDS.iter().chain(&["apple"]).any(|needle| {
        about.match_indices(needle).any(|(at, _)| {
            !word(about[..at].chars().next_back())
                && !word(about[at + needle.len()..].chars().next())
        })
    })
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// The SOAP request body for [action] of [service].
fn soap_envelope(service: &str, action: &str, arguments: &[(&str, &str)]) -> String {
    let arguments: String = arguments
        .iter()
        .map(|(name, value)| format!("<{name}>{}</{name}>", xml_escape(value)))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{service}\">{arguments}</u:{action}></s:Body></s:Envelope>"
    )
}

/// The output arguments of a SOAP response, or the UPnP error when the
/// body is a fault.
fn parse_soap(xml: &str) -> Result<HashMap<String, String>, String> {
    let read = cast_lan::soap(xml);
    if let Some(fault) = read.get("fault") {
        let code = fault.get("code").and_then(Value::as_str);
        let description = fault
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default();
        return Err(format!(
            "UPnP {}{}",
            code.unwrap_or("error"),
            if description.is_empty() {
                String::new()
            } else {
                format!(": {description}")
            }
        ));
    }
    Ok(read
        .get("args")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, value)| (name.clone(), value.as_str().unwrap_or_default().to_owned()))
        .collect())
}

/// Whether a renderer's `Sink` of GetProtocolInfo (comma-separated
/// `http-get:*:audio/mpeg:*` entries) lists sound and no picture. An empty
/// or unreadable list says nothing, so the renderer is taken to show video.
fn sink_is_audio_only(sink: Option<&str>) -> bool {
    let mut audio = false;
    for entry in sink.unwrap_or_default().split(',') {
        let mut parts = entry.trim().split(':');
        let Some(mime) = parts.nth(2) else {
            continue;
        };
        let mime = mime.to_lowercase();
        if mime.starts_with("video/") {
            return false;
        }
        audio |= mime.starts_with("audio/");
    }
    audio
}

/// What the renderer says it plays, from its ConnectionManager; none when
/// it has none or does not answer.
fn sink(service: &str, control: &Url) -> Option<String> {
    let body = soap_envelope(service, "GetProtocolInfo", &[]);
    let action = format!("{service}#GetProtocolInfo");
    let reply = cast_net::http("POST", control, Some((&action, &body)), PROTOCOLS)
        .inspect_err(|e| crate::app_warn!("Could not read what {control} plays: {e}"))
        .ok()?;
    if reply.status >= 400 {
        return None;
    }
    parse_soap(&reply.body).ok()?.remove("Sink")
}

/// DIDL-Lite metadata naming what [media] is, which many renderers want:
/// the video, or for sound alone a music track with its artist and cover
/// picture. A stream that is not seekable (the app starts it again from a
/// position) tells the renderer not to ask for byte ranges. The subtitles
/// are an SRT address, named the ways renderers look for one: a second
/// `res`, Samsung's `sec:CaptionInfoEx` and `sec:CaptionInfo`, and the
/// `upnp:subtitle` some players read. A renderer that knows none of them
/// ignores them.
fn didl_lite(media: &Media, seekable: bool) -> String {
    let subtitles = media.subtitles.as_ref().map(|s| s.srt.as_str());
    let sec = if subtitles.is_some() {
        " xmlns:sec=\"http://www.sec.co.kr/\""
    } else {
        ""
    };
    let captions = subtitles.map_or_else(String::new, |srt| {
        let srt = xml_escape(srt);
        format!(
            "<res protocolInfo=\"http-get:*:text/srt:*\">{srt}</res><sec:CaptionInfoEx sec:type=\"srt\">{srt}</sec:CaptionInfoEx><sec:CaptionInfo sec:type=\"srt\">{srt}</sec:CaptionInfo><upnp:subtitle>{srt}</upnp:subtitle>"
        )
    });
    let class = if media.audio_only {
        "object.item.audioItem.musicTrack"
    } else {
        "object.item.videoItem"
    };
    let artist = media
        .artist
        .as_deref()
        .filter(|a| !a.is_empty())
        .map_or_else(String::new, |artist| {
            let artist = xml_escape(artist);
            format!("<upnp:artist>{artist}</upnp:artist><dc:creator>{artist}</dc:creator>")
        });
    let cover = media.image.as_deref().map_or_else(String::new, |image| {
        format!("<upnp:albumArtURI>{}</upnp:albumArtURI>", xml_escape(image))
    });
    format!(
        "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\" xmlns:dlna=\"urn:schemas-dlna-org:metadata-1-0/\"{sec}><item id=\"0\" parentID=\"-1\" restricted=\"1\"><dc:title>{}</dc:title><upnp:class>{class}</upnp:class>{artist}{cover}<res protocolInfo=\"http-get:*:{}:DLNA.ORG_OP={};DLNA.ORG_FLAGS=01700000000000000000000000000000\">{}</res>{captions}</item></DIDL-Lite>",
        xml_escape(&media.title),
        media.mime,
        if seekable { "01" } else { "00" },
        xml_escape(&media.url),
    )
}

/// `H:MM:SS` as UPnP writes positions.
fn format_time(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// A UPnP time such as `0:01:23` or `00:01:23.500`, in seconds; none for
/// `NOT_IMPLEMENTED` and the like.
fn parse_time(text: &str) -> Option<f64> {
    fn digits(text: &str, most: usize) -> Option<(u64, &str)> {
        let length = text
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count()
            .min(most);
        Some((text.get(..length)?.parse().ok()?, &text[length..]))
    }
    let text = text.trim();
    let (hours, rest) = digits(text.strip_prefix('+').unwrap_or(text), 12)?;
    let (minutes, rest) = digits(rest.strip_prefix(':')?, 2)?;
    let (seconds, rest) = digits(rest.strip_prefix(':')?, 2)?;
    let fraction = rest
        .strip_prefix('.')
        .and_then(|f| digits(f, 9).map(|(_, rest)| &f[..f.len() - rest.len()]))
        .filter(|f| !f.is_empty())
        .and_then(|f| format!("0.{f}").parse::<f64>().ok())
        .unwrap_or(0.0);
    let whole = (hours * 3600 + minutes * 60 + seconds) as f64;
    Some(whole + (fraction * 1000.0).round() / 1000.0)
}

fn state_of(transport: &str) -> State {
    match transport {
        "PLAYING" => State::Playing,
        "PAUSED_PLAYBACK" | "PAUSED_RECORDING" => State::Paused,
        "TRANSITIONING" => State::Loading,
        _ => State::Stopped,
    }
}

/// A UPnP media renderer, driven through its AVTransport service.
pub(crate) struct Dlna(Arc<Renderer>);

struct Renderer {
    service: String,
    control: Url,
}

impl Dlna {
    fn new(service: String, control: Url) -> Dlna {
        Dlna(Arc::new(Renderer { service, control }))
    }
}

impl Renderer {
    fn soap(
        &self,
        action: &str,
        arguments: &[(&str, &str)],
    ) -> Result<HashMap<String, String>, String> {
        let mut all = vec![("InstanceID", "0")];
        all.extend_from_slice(arguments);
        let body = soap_envelope(&self.service, action, &all);
        let soap = (format!("{}#{action}", self.service), body);
        let reply = cast_net::http("POST", &self.control, Some((&soap.0, &soap.1)), CALL)?;
        if reply.status >= 400 && !reply.body.contains("Fault>") {
            return Err(format!("HTTP {}", reply.status));
        }
        parse_soap(&reply.body)
    }

    fn play(&self) -> Result<(), String> {
        self.soap("Play", &[("Speed", "1")]).map(drop)
    }

    fn seek(&self, position: f64) -> Result<(), String> {
        self.soap(
            "Seek",
            &[("Unit", "REL_TIME"), ("Target", &format_time(position))],
        )
        .map(drop)
    }

    fn status(&self) -> Option<Status> {
        let transport = self.soap("GetTransportInfo", &[]).ok()?;
        let position = self.soap("GetPositionInfo", &[]).ok()?;
        let time = |name: &str| position.get(name).and_then(|t| parse_time(t));
        Some(Status {
            state: state_of(
                transport
                    .get("CurrentTransportState")
                    .map_or("", String::as_str),
            ),
            position: time("RelTime").unwrap_or(0.0),
            duration: time("TrackDuration").unwrap_or(0.0),
        })
    }

    /// Renderers refuse to seek before they play; tries until they do.
    fn seek_when_ready(&self, position: f64) {
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(700));
            if let Some(State::Playing | State::Paused) = self.status().map(|s| s.state) {
                if let Err(e) = self.seek(position) {
                    crate::app_warn!("DLNA seek failed: {e}");
                }
                return;
            }
        }
    }
}

impl Device for Dlna {
    fn load(&self, media: &Media) -> Result<(), String> {
        let renderer = &self.0;
        renderer.soap(
            "SetAVTransportURI",
            &[
                ("CurrentURI", &media.url),
                (
                    "CurrentURIMetaData",
                    &didl_lite(media, media.restart.is_none()),
                ),
            ],
        )?;
        renderer.play()?;
        if media.start > 1.0 {
            let (renderer, start) = (renderer.clone(), media.start);
            std::thread::spawn(move || renderer.seek_when_ready(start));
        }
        Ok(())
    }

    fn play(&self) -> Result<(), String> {
        self.0.play()
    }

    fn pause(&self) -> Result<(), String> {
        self.0.soap("Pause", &[]).map(drop)
    }

    fn seek(&self, position: f64) -> Result<(), String> {
        self.0.seek(position)
    }

    fn stop(&self) {
        if let Err(e) = self.0.soap("Stop", &[]) {
            crate::app_warn!("DLNA stop failed: {e}");
        }
    }

    fn status(&self) -> Option<Status> {
        self.0.status()
    }

    fn close(&self) {}
}

/// Searches the LAN for media renderers until [closed] is set, handing
/// each to [emit] once.
pub(crate) fn discover(timeout: Duration, closed: &Arc<AtomicBool>, emit: &Emit) {
    let mut locations = HashSet::new();
    let seen = Arc::new(Mutex::new(HashSet::new()));
    let target = SocketAddr::from((Ipv4Addr::new(239, 255, 255, 250), 1900));
    cast_net::search(
        search_request().as_bytes(),
        target,
        timeout,
        closed,
        |packet, from| {
            let Some(location) = parse_ssdp(&String::from_utf8_lossy(packet)) else {
                return;
            };
            // Only a device on this network is asked for its description, and
            // only at its own address: a reply naming another host (this
            // computer, the router) would have Lumtub fetch that for it.
            let host = location.host_str().unwrap_or_default();
            if is_local_host(host)
                && same_address(host, from.ip())
                && locations.insert(location.to_string())
            {
                let (closed, emit, seen) = (closed.clone(), emit.clone(), seen.clone());
                std::thread::spawn(move || describe(&location, &closed, &emit, &seen));
            }
        },
    );
}

fn describe(location: &Url, closed: &AtomicBool, emit: &Emit, seen: &Mutex<HashSet<String>>) {
    let reply = match cast_net::http("GET", location, None, DESCRIBE) {
        Ok(reply) if reply.status == 200 => reply,
        Ok(_) => return,
        Err(e) => {
            crate::app_warn!("Could not read the DLNA device description: {e}");
            return;
        }
    };
    let description = parse_description(&reply.body, location);
    let Some((service, control)) = description.transport else {
        return;
    };
    let audio_only = description
        .connection
        .is_some_and(|(kind, address)| sink_is_audio_only(sink(&kind, &address).as_deref()));
    let first = seen
        .lock()
        .expect("lock poisoned by a panic")
        .insert(description.udn.clone());
    if first && !closed.load(Ordering::Relaxed) {
        emit(Found {
            id: description.udn,
            name: description.name,
            protocol: Protocol::Dlna,
            apple: description.apple,
            audio_only,
            host: control.host_str().unwrap_or_default().to_owned(),
            port: control.port_or_known_default().unwrap_or(80),
            device: Arc::new(Dlna::new(service, control)),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast_subtitles::Subtitles;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn a_search_reply_gives_its_http_location() {
        let reply = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLOCATION: http://192.168.1.5:49152/desc.xml\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n";
        assert_eq!(
            parse_ssdp(reply),
            Some(url("http://192.168.1.5:49152/desc.xml"))
        );
        assert_eq!(
            parse_ssdp("HTTP/1.1 200 OK\r\nLocation: ftp://x/y\r\n\r\n"),
            None
        );
        assert_eq!(parse_ssdp("HTTP/1.1 200 OK\r\nServer: x\r\n\r\n"), None);
        assert_eq!(
            parse_ssdp("M-SEARCH * HTTP/1.1\r\nLocation: http://x/\r\n\r\n"),
            None
        );
        assert!(search_request().contains("ST: urn:schemas-upnp-org:device:MediaRenderer:1"));
    }

    #[test]
    fn a_description_gives_its_name_and_transport_service() {
        let xml = "<root><URLBase>http://10.0.0.7:8000/</URLBase><device><friendlyName>Living Room</friendlyName><UDN>uuid:abc</UDN><manufacturer>Samsung</manufacturer>\
            <serviceList>\
            <service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><controlURL>/rc</controlURL></service>\
            <service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><controlURL>/avt/control</controlURL></service>\
            </serviceList></device></root>";
        let described = parse_description(xml, &url("http://10.0.0.7:8000/desc.xml"));
        assert_eq!(described.name, "Living Room");
        assert_eq!(described.udn, "uuid:abc");
        assert!(!described.apple);
        assert_eq!(
            described.transport,
            Some((
                "urn:schemas-upnp-org:service:AVTransport:1".to_owned(),
                url("http://10.0.0.7:8000/avt/control")
            ))
        );
    }

    #[test]
    fn a_device_cannot_point_casting_at_another_host() {
        let xml = "<root><URLBase>http://203.0.113.9/</URLBase><device><serviceList>\
            <service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><controlURL>http://203.0.113.9/c</controlURL></service>\
            </serviceList></device></root>";
        let described = parse_description(xml, &url("http://10.0.0.7:8000/desc.xml"));
        assert_eq!(described.transport, None);
        assert_eq!(described.name, "10.0.0.7");
        assert_eq!(described.udn, "http://10.0.0.7:8000/desc.xml");
    }

    #[test]
    fn a_bare_urn_control_path_is_next_to_the_description() {
        let base = url("http://10.0.0.7:8000/dev/desc.xml");
        assert_eq!(
            control_address(&base, "_urn:schemas-upnp-org:service:AVTransport_control"),
            Some(url(
                "http://10.0.0.7:8000/dev/_urn:schemas-upnp-org:service:AVTransport_control"
            ))
        );
        assert_eq!(
            control_address(&base, "/c"),
            Some(url("http://10.0.0.7:8000/c"))
        );
    }

    #[test]
    fn apple_renderers_are_known_by_whole_words() {
        assert!(looks_apple("Living Room Apple TV"));
        assert!(looks_apple("Anna's iPhone"));
        assert!(looks_apple("MacBook Pro"));
        assert!(!looks_apple("Samsung Smart Pineapple"));
        assert!(!looks_apple("Mackerel Player"));
    }

    #[test]
    fn a_soap_request_names_its_action_and_escapes_arguments() {
        let body = soap_envelope(
            "urn:schemas-upnp-org:service:AVTransport:1",
            "SetAVTransportURI",
            &[("InstanceID", "0"), ("CurrentURI", "http://h/a?b=1&c=2")],
        );
        assert!(body.contains(
            "<u:SetAVTransportURI xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\">"
        ));
        assert!(
            body.contains(
                "<InstanceID>0</InstanceID><CurrentURI>http://h/a?b=1&amp;c=2</CurrentURI>"
            )
        );
        assert!(body.ends_with("</u:SetAVTransportURI></s:Body></s:Envelope>"));
    }

    #[test]
    fn a_soap_answer_gives_arguments_or_the_fault() {
        let ok = "<s:Envelope><s:Body><u:GetTransportInfoResponse><CurrentTransportState>PLAYING</CurrentTransportState><CurrentSpeed>1</CurrentSpeed></u:GetTransportInfoResponse></s:Body></s:Envelope>";
        let args = parse_soap(ok).unwrap();
        assert_eq!(args["CurrentTransportState"], "PLAYING");
        let fault = "<s:Envelope><s:Body><s:Fault><detail><UPnPError><errorCode>701</errorCode><errorDescription>Transition not available</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>";
        assert_eq!(
            parse_soap(fault).unwrap_err(),
            "UPnP 701: Transition not available"
        );
        let bare = "<s:Fault><faultstring>oops</faultstring></s:Fault>";
        assert_eq!(parse_soap(bare).unwrap_err(), "UPnP error: oops");
    }

    fn media(title: &str, url: &str, mime: &str, srt: Option<&str>) -> Media {
        Media {
            url: url.into(),
            title: title.into(),
            mime: mime.into(),
            start: 0.0,
            offset: 0.0,
            duration: None,
            restart: None,
            subtitles: srt.map(|srt| Subtitles {
                vtt: String::new(),
                srt: srt.into(),
                language: None,
            }),
            audio_only: false,
            artist: None,
            image: None,
        }
    }

    #[test]
    fn didl_names_the_video_and_whether_it_can_be_ranged() {
        let seekable = didl_lite(
            &media("A & B", "http://h/v.mp4?x=1&y=2", "video/mp4", None),
            true,
        );
        assert!(seekable.contains("<dc:title>A &amp; B</dc:title>"));
        assert!(seekable.contains("http-get:*:video/mp4:DLNA.ORG_OP=01;DLNA.ORG_FLAGS=01700000000000000000000000000000\">http://h/v.mp4?x=1&amp;y=2</res>"));
        assert!(didl_lite(&media("t", "u", "video/mpeg", None), false).contains("DLNA.ORG_OP=00;"));
        assert!(seekable.contains("object.item.videoItem") && !seekable.contains("upnp:artist"));
        assert!(!seekable.contains("sec:"));
        let with = didl_lite(
            &media("t", "u", "video/mp4", Some("http://h/s.srt?a=1&b=2")),
            true,
        );
        assert!(with.contains("xmlns:sec=\"http://www.sec.co.kr/\""));
        assert!(with.contains(
            "<res protocolInfo=\"http-get:*:text/srt:*\">http://h/s.srt?a=1&amp;b=2</res>"
        ));
        assert!(with.contains(
            "<sec:CaptionInfoEx sec:type=\"srt\">http://h/s.srt?a=1&amp;b=2</sec:CaptionInfoEx>"
        ));
        assert!(with.contains("<sec:CaptionInfo sec:type=\"srt\">"));
        assert!(with.contains("<upnp:subtitle>http://h/s.srt?a=1&amp;b=2</upnp:subtitle></item>"));
    }

    #[test]
    fn didl_names_sound_alone_as_a_music_track() {
        let song = Media {
            audio_only: true,
            artist: Some("A & B".into()),
            image: Some("https://i.ytimg.com/vi/x/hq.jpg?a=1&b=2".into()),
            ..media("Song", "http://h/a.m4a", "audio/mp4", None)
        };
        let didl = didl_lite(&song, true);
        assert!(didl.contains("<upnp:class>object.item.audioItem.musicTrack</upnp:class>"));
        assert!(
            didl.contains("<upnp:artist>A &amp; B</upnp:artist><dc:creator>A &amp; B</dc:creator>")
        );
        assert!(didl.contains(
            "<upnp:albumArtURI>https://i.ytimg.com/vi/x/hq.jpg?a=1&amp;b=2</upnp:albumArtURI>"
        ));
        assert!(didl.contains("http-get:*:audio/mp4:DLNA.ORG_OP=01;"));
        let bare = Media {
            artist: Some(String::new()),
            image: None,
            ..song
        };
        let didl = didl_lite(&bare, true);
        assert!(!didl.contains("upnp:artist") && !didl.contains("albumArtURI"));
    }

    #[test]
    fn a_sink_of_sound_and_no_video_is_a_speaker() {
        let speaker = "http-get:*:audio/mpeg:*,http-get:*:audio/x-flac:*, http-get:*:AUDIO/mp4:DLNA.ORG_PN=AAC";
        assert!(sink_is_audio_only(Some(speaker)));
        assert!(!sink_is_audio_only(Some(&format!(
            "{speaker},http-get:*:video/mp4:*"
        ))));
        assert!(!sink_is_audio_only(Some("http-get:*:video/mpeg:*")));
        // Nothing readable says nothing, and a renderer is taken to show video.
        assert!(!sink_is_audio_only(None));
        assert!(!sink_is_audio_only(Some("")));
        assert!(!sink_is_audio_only(Some("http-get,garbage")));
        assert!(!sink_is_audio_only(Some("http-get:*:image/jpeg:*")));
    }

    #[test]
    fn a_description_names_the_connection_manager() {
        let xml = "<root><device><friendlyName>Speaker</friendlyName><UDN>uuid:s</UDN><serviceList>\
            <service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><controlURL>/avt</controlURL></service>\
            <service><serviceType>urn:schemas-upnp-org:service:ConnectionManager:1</serviceType><controlURL>/cm</controlURL></service>\
            </serviceList></device></root>";
        let described = parse_description(xml, &url("http://10.0.0.7:8000/desc.xml"));
        assert_eq!(
            described.connection,
            Some((
                "urn:schemas-upnp-org:service:ConnectionManager:1".to_owned(),
                url("http://10.0.0.7:8000/cm")
            ))
        );
        let body = soap_envelope(
            "urn:schemas-upnp-org:service:ConnectionManager:1",
            "GetProtocolInfo",
            &[],
        );
        assert!(body.contains("<u:GetProtocolInfo xmlns:u=\"urn:schemas-upnp-org:service:ConnectionManager:1\"></u:GetProtocolInfo>"));
        let answer = "<s:Envelope><s:Body><u:GetProtocolInfoResponse><Source></Source><Sink>http-get:*:audio/mpeg:*</Sink></u:GetProtocolInfoResponse></s:Body></s:Envelope>";
        assert_eq!(
            parse_soap(answer).unwrap()["Sink"],
            "http-get:*:audio/mpeg:*"
        );
    }

    #[test]
    fn upnp_times_are_written_and_read() {
        assert_eq!(format_time(83.9), "0:01:23");
        assert_eq!(format_time(3725.0), "1:02:05");
        assert_eq!(parse_time("0:01:23"), Some(83.0));
        assert_eq!(parse_time("00:01:23.500"), Some(83.5));
        assert_eq!(parse_time("+1:00:00"), Some(3600.0));
        assert_eq!(parse_time("NOT_IMPLEMENTED"), None);
        assert_eq!(parse_time(""), None);
    }

    #[test]
    fn transport_states_become_cast_states() {
        assert_eq!(state_of("PLAYING"), State::Playing);
        assert_eq!(state_of("PAUSED_RECORDING"), State::Paused);
        assert_eq!(state_of("TRANSITIONING"), State::Loading);
        assert_eq!(state_of("STOPPED"), State::Stopped);
        assert_eq!(state_of("NO_MEDIA_PRESENT"), State::Stopped);
    }

    #[test]
    fn only_the_sender_s_own_address_is_a_match() {
        let from: IpAddr = "192.168.1.5".parse().unwrap();
        assert!(same_address("192.168.1.5", from));
        assert!(!same_address("192.168.1.6", from));
        assert!(!same_address("tv.local", from));
    }
}
