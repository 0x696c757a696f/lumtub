//! The desktop's media controls on Linux (MPRIS on the session bus): the
//! media keys, GNOME's and KDE's media panels show the video and control
//! the player, as the Flutter app's runner does (linux/runner). Play,
//! pause, stop and seeks act on libmpv straight away; next, previous and
//! raise go to the page (`button` event).

use std::sync::{Arc, Mutex};

use nsh_platform_linux::gtk4::gio::prelude::ApplicationExt;
use nsh_platform_linux::gtk4::gio::{self, BusNameOwnerFlags, BusType, DBusConnection};
use nsh_platform_linux::gtk4::glib::prelude::*;
use nsh_platform_linux::gtk4::glib::{Variant, VariantDict, variant::ObjectPath};

use serde_json::json;

use crate::mpv::Mpv;
use crate::player::{Controls, Emit, Shown};

const PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT: &str = "org.mpris.MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const MICROS: f64 = 1_000_000.0;

const INTROSPECTION: &str = r#"<node>
  <interface name="org.mpris.MediaPlayer2">
    <method name="Raise"/>
    <method name="Quit"/>
    <property name="CanQuit" type="b" access="read"/>
    <property name="CanRaise" type="b" access="read"/>
    <property name="HasTrackList" type="b" access="read"/>
    <property name="Identity" type="s" access="read"/>
    <property name="DesktopEntry" type="s" access="read"/>
    <property name="SupportedUriSchemes" type="as" access="read"/>
    <property name="SupportedMimeTypes" type="as" access="read"/>
  </interface>
  <interface name="org.mpris.MediaPlayer2.Player">
    <method name="Next"/>
    <method name="Previous"/>
    <method name="Pause"/>
    <method name="PlayPause"/>
    <method name="Stop"/>
    <method name="Play"/>
    <method name="Seek"><arg direction="in" name="Offset" type="x"/></method>
    <method name="SetPosition"><arg direction="in" name="TrackId" type="o"/><arg direction="in" name="Position" type="x"/></method>
    <method name="OpenUri"><arg direction="in" name="Uri" type="s"/></method>
    <signal name="Seeked"><arg name="Position" type="x"/></signal>
    <property name="PlaybackStatus" type="s" access="read"/>
    <property name="Rate" type="d" access="read"/>
    <property name="Metadata" type="a{sv}" access="read"/>
    <property name="Volume" type="d" access="read"/>
    <property name="Position" type="x" access="read"/>
    <property name="MinimumRate" type="d" access="read"/>
    <property name="MaximumRate" type="d" access="read"/>
    <property name="CanGoNext" type="b" access="read"/>
    <property name="CanGoPrevious" type="b" access="read"/>
    <property name="CanPlay" type="b" access="read"/>
    <property name="CanPause" type="b" access="read"/>
    <property name="CanSeek" type="b" access="read"/>
    <property name="CanControl" type="b" access="read"/>
  </interface>
</node>"#;

/// What the controls show, read by the bus's property calls.
#[derive(Default)]
struct Data {
    bus: Option<DBusConnection>,
    registrations: Vec<gio::RegistrationId>,
    shown: Shown,
    /// The file of [shown]'s thumbnail, once fetched.
    art: Option<String>,
    /// MPRIS' `PlaybackStatus`: Playing, Paused or Stopped.
    status: &'static str,
    position: f64,
    duration: f64,
    /// The speed chosen; 0 until the video plays.
    rate: f64,
    /// Counts the videos shown, for the track id.
    track: u64,
}

impl Data {
    fn track_id(&self) -> String {
        format!("/io/github/lumtub/track/{}", self.track)
    }

    fn metadata(&self) -> Variant {
        let dict = VariantDict::new(None);
        if self.track > 0 {
            if let Ok(path) = ObjectPath::try_from(self.track_id()) {
                dict.insert_value("mpris:trackid", &path.to_variant());
            }
            dict.insert_value("xesam:title", &self.shown.title.to_variant());
            dict.insert_value(
                "xesam:artist",
                &vec![self.shown.channel.clone()].to_variant(),
            );
            if let Some(art) = &self.art {
                dict.insert_value("mpris:artUrl", &art.to_variant());
            }
            if self.duration > 0.0 {
                dict.insert_value(
                    "mpris:length",
                    &((self.duration * MICROS) as i64).to_variant(),
                );
            }
        }
        dict.end()
    }

    fn player_property(&self, name: &str) -> Option<Variant> {
        let active = self.status != "Stopped";
        Some(match name {
            "PlaybackStatus" => self.status.to_variant(),
            "Rate" | "MinimumRate" | "MaximumRate" if self.rate > 0.0 => self.rate.to_variant(),
            "Rate" | "Volume" | "MinimumRate" | "MaximumRate" => 1.0f64.to_variant(),
            "Metadata" => self.metadata(),
            "Position" => ((self.position * MICROS) as i64).to_variant(),
            "CanGoNext" => self.shown.next.to_variant(),
            "CanGoPrevious" => self.shown.previous.to_variant(),
            "CanPlay" | "CanPause" | "CanSeek" => active.to_variant(),
            "CanControl" => true.to_variant(),
            _ => return None,
        })
    }

    /// Tells the bus that the player's properties [names] changed.
    fn changed(&self, names: &[&str]) {
        let Some(bus) = &self.bus else { return };
        let dict = VariantDict::new(None);
        for name in names {
            if let Some(value) = self.player_property(name) {
                dict.insert_value(name, &value);
            }
        }
        let body = Variant::tuple_from_iter([
            PLAYER.to_variant(),
            dict.end(),
            Vec::<String>::new().to_variant(),
        ]);
        if let Err(err) = bus.emit_signal(
            None,
            PATH,
            "org.freedesktop.DBus.Properties",
            "PropertiesChanged",
            Some(&body),
        ) {
            crate::app_debug!("media controls: {err}");
        }
    }
}

/// A step between two positions too large for playback: a seek.
fn jumped(from: f64, to: f64) -> bool {
    (to - from).abs() > 3.0
}

/// The name of the desktop file: the app's id, or the one Flatpak runs it
/// under (a formal release takes the old app's).
fn desktop_entry(flatpak: Option<String>) -> String {
    flatpak
        .or_else(|| {
            gio::Application::default()
                .and_then(|app| app.application_id())
                .map(Into::into)
        })
        .unwrap_or_else(|| "io.github.lumtub.nsh".to_owned())
}

fn root_property(name: &str) -> Option<Variant> {
    Some(match name {
        "CanRaise" | "CanQuit" => true.to_variant(),
        "HasTrackList" => false.to_variant(),
        "Identity" => "Lumtub".to_variant(),
        "DesktopEntry" => desktop_entry(std::env::var("FLATPAK_ID").ok()).to_variant(),
        "SupportedUriSchemes" | "SupportedMimeTypes" => Vec::<String>::new().to_variant(),
        _ => return None,
    })
}

/// The desktop's media controls for one player.
pub(crate) struct MediaControls {
    data: Arc<Mutex<Data>>,
    owner: Mutex<Option<gio::OwnerId>>,
}

impl MediaControls {
    /// Asks for a bus name of this process's own, as the specification
    /// asks of a second player; the controls appear once the bus has it.
    /// Run on the UI thread, whose main loop serves the bus's calls.
    pub(crate) fn new(mpv: Arc<Mpv>, emit: Emit) -> MediaControls {
        let data = Arc::new(Mutex::new(Data {
            status: "Stopped",
            ..Data::default()
        }));
        let name = format!(
            "org.mpris.MediaPlayer2.lumtub.instance{}",
            std::process::id()
        );
        let on_bus = {
            let data = Arc::clone(&data);
            move |bus: DBusConnection, _: &str| register(&bus, &data, &mpv, &emit)
        };
        let owner = gio::bus_own_name(
            BusType::Session,
            &name,
            BusNameOwnerFlags::NONE,
            on_bus,
            |_, _| {},
            |_, name| crate::app_debug!("media controls: no bus name {name}"),
        );
        MediaControls {
            data,
            owner: Mutex::new(Some(owner)),
        }
    }
}

/// Puts the two MPRIS interfaces on [bus].
fn register(bus: &DBusConnection, data: &Arc<Mutex<Data>>, mpv: &Arc<Mpv>, emit: &Emit) {
    let node = match gio::DBusNodeInfo::for_xml(INTROSPECTION) {
        Ok(node) => node,
        Err(err) => {
            crate::app_warn!("media controls: {err}");
            return;
        }
    };
    let mut ids = Vec::new();
    if let Some(root) = node.lookup_interface(ROOT) {
        let emit = Arc::clone(emit);
        let registered = bus
            .register_object(PATH, &root)
            .method_call(move |_, _, _, _, method, _, invocation| {
                match method {
                    "Raise" => emit("button", json!({"button": "raise"})),
                    "Quit" => emit("button", json!({"button": "quit"})),
                    _ => {}
                }
                invocation.return_value(None);
            })
            .property(|_, _, _, _, name| root_property(name).unwrap_or_else(|| false.to_variant()))
            .build();
        ids.extend(
            registered
                .inspect_err(|e| crate::app_warn!("media controls: {e}"))
                .ok(),
        );
    }
    if let Some(player) = node.lookup_interface(PLAYER) {
        let (calls, reads) = (Arc::clone(data), Arc::clone(data));
        let (mpv, emit) = (Arc::clone(mpv), Arc::clone(emit));
        let registered = bus
            .register_object(PATH, &player)
            .method_call(move |_, _, _, _, method, parameters, invocation| {
                match method {
                    "Next" => emit("button", json!({"button": "next"})),
                    "Previous" => emit("button", json!({"button": "previous"})),
                    _ => call(&mpv, &emit, &calls, method, &parameters),
                }
                invocation.return_value(None);
            })
            .property(move |_, _, _, _, name| {
                let data = reads.lock().expect("lock poisoned by a panic");
                data.player_property(name)
                    .unwrap_or_else(|| false.to_variant())
            })
            .build();
        ids.extend(
            registered
                .inspect_err(|e| crate::app_warn!("media controls: {e}"))
                .ok(),
        );
    }
    let mut data = data.lock().expect("lock poisoned by a panic");
    data.bus = Some(bus.clone());
    data.registrations = ids;
    data.changed(&["PlaybackStatus", "Metadata"]);
}

/// Runs the player method [method] with [parameters] on libmpv.
fn call(mpv: &Mpv, emit: &Emit, data: &Mutex<Data>, method: &str, parameters: &Variant) {
    let seek = |to: f64| {
        let duration = data.lock().expect("lock poisoned by a panic").duration;
        let to = if duration > 0.0 { to.min(duration) } else { to };
        crate::reconnect::seek(mpv, &**emit, to.max(0.0));
    };
    match method {
        "Play" => {
            mpv.set_property("pause", "no");
        }
        "Pause" => {
            mpv.set_property("pause", "yes");
        }
        "PlayPause" => {
            mpv.command(&["cycle", "pause"]);
        }
        "Stop" => {
            mpv.set_property("pause", "yes");
        }
        "Seek" => {
            if let Some((offset,)) = parameters.get::<(i64,)>() {
                let at = data.lock().expect("lock poisoned by a panic").position;
                seek(at + offset as f64 / MICROS);
            }
        }
        "SetPosition" => {
            if let Some((track, position)) = parameters.get::<(ObjectPath, i64)>() {
                let current = data.lock().expect("lock poisoned by a panic").track_id();
                if track.as_str() == current {
                    seek(position as f64 / MICROS);
                }
            }
        }
        _ => {}
    }
}

impl Controls for MediaControls {
    fn show(&self, shown: &Shown) {
        let mut data = self.data.lock().expect("lock poisoned by a panic");
        if data.shown == *shown {
            return;
        }
        let same = data.shown.same_video(shown);
        data.shown = shown.clone();
        data.changed(&["CanGoNext", "CanGoPrevious"]);
        if same {
            return;
        }
        data.track += 1;
        data.duration = 0.0;
        data.position = 0.0;
        data.art = None;
        data.changed(&["Metadata"]);
        let (held, track) = (Arc::clone(&self.data), data.track);
        crate::media_art::fetch(&shown.thumbnail, move |path| {
            let mut data = held.lock().expect("lock poisoned by a panic");
            if data.track == track {
                data.art = gio::glib::filename_to_uri(path, None)
                    .ok()
                    .map(|uri| uri.to_string());
                data.changed(&["Metadata"]);
            }
        });
    }

    /// The player's state (REQUIREMENTS.md section 2) as MPRIS' status.
    fn state(&self, state: &str) {
        let status = match state {
            "playing" | "buffering" | "seeking" | "loading" => "Playing",
            "paused" => "Paused",
            _ => "Stopped",
        };
        let mut data = self.data.lock().expect("lock poisoned by a panic");
        if data.status != status {
            data.status = status;
            data.changed(&["PlaybackStatus", "CanPlay", "CanPause", "CanSeek"]);
        }
    }

    /// Where the video is; the length is sent when it becomes known or
    /// changes, the position only when asked, as MPRIS has it.
    fn timeline(&self, position: f64, duration: f64, rate: f64) {
        let mut data = self.data.lock().expect("lock poisoned by a panic");
        let jumped = jumped(data.position, position.max(0.0));
        data.position = position.max(0.0);
        if jumped && let Some(bus) = &data.bus {
            let at = ((data.position * MICROS) as i64,).to_variant();
            if let Err(err) = bus.emit_signal(None, PATH, PLAYER, "Seeked", Some(&at)) {
                crate::app_debug!("media controls: {err}");
            }
        }
        if data.rate != rate {
            data.rate = rate;
            data.changed(&["Rate", "MinimumRate", "MaximumRate"]);
        }
        if (data.duration - duration).abs() >= 0.5 {
            data.duration = duration.max(0.0);
            data.changed(&["Metadata"]);
        }
    }
}

impl Drop for MediaControls {
    fn drop(&mut self) {
        let mut data = self.data.lock().expect("lock poisoned by a panic");
        if let Some(bus) = data.bus.take() {
            for id in data.registrations.drain(..) {
                let _ = bus.unregister_object(id);
            }
        }
        if let Some(owner) = self.owner.lock().expect("lock poisoned by a panic").take() {
            gio::bus_unown_name(owner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_metadata_names_the_video() {
        let mut data = Data {
            status: "Playing",
            ..Data::default()
        };
        assert_eq!(data.metadata().n_children(), 0);
        data.track = 2;
        data.duration = 61.5;
        data.shown = Shown {
            title: "A video".into(),
            channel: "A channel".into(),
            thumbnail: "https://i.ytimg.com/vi/x/hq.jpg".into(),
            next: true,
            previous: false,
        };
        let can = |name: &str| data.player_property(name).and_then(|v| v.get::<bool>());
        assert_eq!(can("CanGoNext"), Some(true));
        assert_eq!(can("CanGoPrevious"), Some(false));
        let metadata = VariantDict::new(Some(&data.metadata()));
        assert_eq!(
            metadata
                .lookup::<String>("xesam:title")
                .ok()
                .flatten()
                .as_deref(),
            Some("A video")
        );
        assert_eq!(
            metadata.lookup::<i64>("mpris:length").ok().flatten(),
            Some(61_500_000)
        );
        assert_eq!(
            metadata
                .lookup::<ObjectPath>("mpris:trackid")
                .ok()
                .flatten()
                .map(|p| p.as_str().to_owned())
                .as_deref(),
            Some("/io/github/lumtub/track/2")
        );
    }

    #[test]
    fn controls_follow_the_state() {
        let data = Data {
            status: "Stopped",
            ..Data::default()
        };
        assert_eq!(
            data.player_property("CanPlay")
                .and_then(|v| v.get::<bool>()),
            Some(false)
        );
        assert_eq!(
            data.player_property("PlaybackStatus")
                .and_then(|v| v.get::<String>())
                .as_deref(),
            Some("Stopped")
        );
        assert!(data.player_property("Nope").is_none());
        assert!(root_property("Identity").is_some());
    }

    #[test]
    fn a_seek_is_told_and_the_desktop_file_is_named() {
        assert!(jumped(10.0, 60.0));
        assert!(jumped(60.0, 10.0));
        assert!(!jumped(10.0, 11.0));
        assert_eq!(desktop_entry(Some("a.b".into())), "a.b");
    }
}
