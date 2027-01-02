//! What a finger does on the video on phones and tablets, as the Flutter
//! app's player controls work it out (lib/ui/player_controls.dart
//! `_onHorizontalUpdate`, `_onVerticalUpdate`, `_onVerticalEnd`,
//! `_finishPinch`, `_holdStart`), and sending the app to the background
//! when Android's back has nothing to go back to (lib/ui/app_shell.dart
//! `moveAppToBack`).

use nsh_core::prelude::*;

/// How much of the video a swipe across the whole picture seeks at most,
/// in seconds.
const SEEK_SPAN: f64 = 180.0;
/// The picture's brightness goes from -50 to 50 (`pictureLimit`); an up
/// or down swipe over the whole height covers it all.
const BRIGHTNESS_LIMIT: f64 = 50.0;
/// The volume an up or down swipe over the whole height covers, in percent.
const VOLUME_RANGE: f64 = 100.0;
/// How far, in points, or how fast, in points per second, an up or down
/// swipe goes to change the screen (`SmallPlayerSwipe.screen`).
const SWIPE_DISTANCE: f64 = 48.0;
const SWIPE_SPEED: f64 = 400.0;
/// How fast, in points per second, an up or down swipe on the mini player
/// opens the watch page or closes the video.
const MINI_SWIPE_SPEED: f64 = 200.0;

/// What another app shared to Lumtub.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct SharedText {
    /// The YouTube video it links to, and where that starts, in seconds.
    pub video: Option<String>,
    pub seconds: f64,
    /// Else the words, to search for.
    pub words: String,
}

/// A finger on the video.
#[module]
pub struct Phone;

#[module]
impl Phone {
    /// The app left the screen or came back: lookups for lists wait while it
    /// is away.
    pub fn app_hidden(on: bool) {
        crate::list_lookups::hidden(on);
    }

    /// Where a sideways swipe of [dx] points over a picture [width] wide
    /// seeks to, from [from] seconds into a video [duration] long: across
    /// the whole picture is the whole video, or 3 minutes of a longer one.
    pub fn seek_to(from: f64, duration: f64, dx: f64, width: f64) -> f64 {
        if !(duration > 0.0 && width > 0.0 && from.is_finite() && dx.is_finite()) {
            return from.max(0.0);
        }
        (from + duration.min(SEEK_SPAN) * dx / width).clamp(0.0, duration)
    }

    /// The whole steps an up or down move of [dy] points (down positive)
    /// over a picture [height] tall makes, with [carry], the part of a
    /// step left from the moves before: of the brightness on the left half
    /// ([brightness]), else of the volume. Returns the steps and the new
    /// carry.
    pub fn swipe_steps(carry: f64, dy: f64, height: f64, brightness: bool) -> Vec<f64> {
        if !(height > 0.0 && dy.is_finite() && carry.is_finite()) {
            return vec![0.0, 0.0];
        }
        let range = if brightness {
            2.0 * BRIGHTNESS_LIMIT
        } else {
            VOLUME_RANGE
        };
        let total = carry - dy * range / height;
        let whole = total.trunc();
        vec![whole, total - whole]
    }

    /// What an up or down swipe that moved [total] points (down positive)
    /// and ended at [velocity] does when it changes the screen:
    /// `"fullscreen"` up, `"leave"` down, `""` too short.
    pub fn swipe_end(total: f64, velocity: f64) -> String {
        if total < -SWIPE_DISTANCE || velocity < -SWIPE_SPEED {
            "fullscreen".into()
        } else if total > SWIPE_DISTANCE || velocity > SWIPE_SPEED {
            "leave".into()
        } else {
            String::new()
        }
    }

    /// What an up or down swipe on a phone's mini player that ended at
    /// [velocity] (down positive) does: `"expand"` up, `"close"` down, `""`
    /// too slow.
    pub fn mini_swipe(velocity: f64) -> String {
        if velocity < -MINI_SWIPE_SPEED {
            "expand".into()
        } else if velocity > MINI_SWIPE_SPEED {
            "close".into()
        } else {
            String::new()
        }
    }

    /// What turning a phone does to the player (`didChangeMetrics`):
    /// `"enter"` full screen when turned [sideways], `"leave"` it when
    /// turned upright after a turn entered it ([by_rotation]), else `""`.
    /// After leaving full screen while sideways, [wait_upright] holds it
    /// off until the phone has been upright.
    pub fn turned(
        sideways: bool,
        full_screen: bool,
        by_rotation: bool,
        wait_upright: bool,
    ) -> String {
        if sideways && !full_screen && !wait_upright {
            "enter".into()
        } else if !sideways && full_screen && by_rotation {
            "leave".into()
        } else {
            String::new()
        }
    }

    /// The fit a pinch that ended at [ratio] of the fingers' first spread
    /// asks for, with [fit] now: `"cover"` spread, `"contain"` pinched,
    /// `""` for no change.
    pub fn pinch_fit(ratio: f64, fit: String) -> String {
        if ratio > 1.2 && fit != "cover" {
            "cover".into()
        } else if ratio < 0.83 && fit != "contain" {
            "contain".into()
        } else {
            String::new()
        }
    }

    /// The speed a held finger plays at: twice [rate], at least 2x.
    pub fn held_rate(rate: f64) -> f64 {
        let rate = if rate.is_finite() { rate } else { 1.0 };
        (rate * 2.0).max(2.0).clamp(0.25, 4.0)
    }

    /// Sends the app to the background as Home does, so a video goes on
    /// playing; false where there is no such thing or it failed.
    pub fn to_background() -> bool {
        background()
    }

    /// Locks the screen to `portrait` or `landscape`, or lets it rotate
    /// with the phone again (any other); whether the phone did it
    /// (`SystemChrome.setPreferredOrientations`).
    pub async fn lock_orientation(mode: String) -> bool {
        orientation(&mode).await
    }

    /// Hides the system's bars while a video fills the screen, a swipe from
    /// the edge showing them for a moment, or shows them again
    /// (`SystemUiMode.immersiveSticky`).
    pub fn hide_bars(hidden: bool, cx: &mut ModuleCx) {
        cx.set_status_bar(StatusBarSetting::default().hidden(hidden).animated(true));
        #[cfg(target_os = "android")]
        drop(cx.run_on_main_thread(move || crate::android_phone::hide_navigation(hidden)));
    }

    /// What another app shared since the last call (Android).
    pub fn take_shared() -> Option<SharedText> {
        #[cfg(target_os = "android")]
        return crate::android_phone::shared_text().and_then(|text| shared(&text));
        #[cfg(not(target_os = "android"))]
        None
    }

    /// Reads the screen's brightness, as a finger comes down on the video:
    /// [Phone::step_brightness] goes on from there.
    pub fn read_brightness(cx: &mut ModuleCx) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        drop(cx.run_on_main_thread(crate::screen_light::look));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let _ = cx;
    }

    /// Asks for the screen [steps] percent brighter while the video is
    /// there (`crate::screen_light`), for [Phone::show_brightness] to set;
    /// the brightness then, in percent, or none where the app cannot set it.
    pub fn step_brightness(steps: f64) -> Option<f64> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        return Some(crate::screen_light::step(steps));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = steps;
            None
        }
    }

    /// Gives the screen the brightness asked for.
    pub fn show_brightness(cx: &mut ModuleCx) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        drop(cx.run_on_main_thread(crate::screen_light::apply));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let _ = cx;
    }

    /// Gives the screen its own brightness back.
    pub fn restore_brightness(cx: &mut ModuleCx) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if crate::screen_light::taken() {
            drop(cx.run_on_main_thread(crate::screen_light::give_back));
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let _ = cx;
    }

    /// Shows the app at the screen's highest refresh rate, or with [on]
    /// false at the system's choice, once the app has its window (Android,
    /// not a TV's: it goes dark as its mode changes).
    pub fn smooth_screen(on: bool, cx: &mut ModuleCx) {
        #[cfg(target_os = "android")]
        if !crate::tv::is_tv() {
            drop(cx.run_on_main_thread(move || crate::android_phone::smooth_screen(on)));
        }
        #[cfg(not(target_os = "android"))]
        let _ = (on, cx);
    }

    /// Shows a sign-in's page [url] over the app until the sign-in ends or
    /// the user closes it, where the browser would stop the app (iOS);
    /// false where the browser is to open it.
    pub async fn sign_in_sheet(url: String) -> bool {
        sign_in_sheet(url).await
    }
}

#[cfg(target_os = "android")]
pub(crate) use crate::android_phone::SignInHold;
#[cfg(target_os = "ios")]
pub(crate) use crate::ios_sign_in_sheet::SignInHold;

/// A sign-in that waits for the browser to come back: until it is dropped,
/// Android keeps the app awake and iOS its page open.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) struct SignInHold;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl SignInHold {
    pub(crate) fn new() -> SignInHold {
        SignInHold
    }
}

#[cfg(target_os = "ios")]
async fn sign_in_sheet(url: String) -> bool {
    crate::ios_sign_in_sheet::open(url).await
}

#[cfg(not(target_os = "ios"))]
async fn sign_in_sheet(_url: String) -> bool {
    false
}

/// Google's sign-in to YouTube in a page of Lumtub's own, where there is
/// one (Android, iOS): the file the youtube.com cookies are in, none when it
/// was closed first.
pub(crate) async fn sign_in_page() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        crate::android_phone::web_sign_in().await
    }
    #[cfg(target_os = "ios")]
    {
        crate::ios_web_sign_in::web_sign_in().await
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        None
    }
}

#[cfg(target_os = "android")]
async fn orientation(mode: &str) -> bool {
    crate::android_phone::lock_orientation(mode).await
}

/// iOS turns the screen as the app's page says (`src/shell/HeldScreen.tsx`).
#[cfg(not(target_os = "android"))]
async fn orientation(_mode: &str) -> bool {
    false
}

#[cfg(not(target_os = "android"))]
fn background() -> bool {
    false
}

/// Starts the home screen over the app (`Intent.ACTION_MAIN`,
/// `CATEGORY_HOME`), which leaves the app's task running behind it.
#[cfg(target_os = "android")]
fn background() -> bool {
    use nsh_android::jni::objects::{JObject, JValue};
    /// `Intent.FLAG_ACTIVITY_NEW_TASK`: started from a non-activity context.
    const NEW_TASK: i32 = 0x1000_0000;
    let context = ndk_context::android_context().context();
    if context.is_null() {
        return false;
    }
    let started = nsh_android::with_env(|env| {
        // SAFETY: the application's Context, a global reference NSH keeps
        // for the life of the process; a `JObject` only borrows it.
        let context = unsafe { JObject::from_raw(context.cast()) };
        let action = env.new_string("android.intent.action.MAIN")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        let home = env.new_string("android.intent.category.HOME")?;
        env.call_method(
            &intent,
            "addCategory",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&home)],
        )?;
        env.call_method(
            &intent,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(NEW_TASK)],
        )?;
        env.call_method(
            &context,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    });
    if let Err(err) = &started {
        crate::app_warn!("the app could not go to the background: {err}");
    }
    started.is_ok()
}

/// The longest words searched for, in characters.
#[cfg(any(target_os = "android", test))]
const WORDS_MAX: usize = 200;

/// What to do with the [text] another app shared; none for an empty one.
#[cfg(any(target_os = "android", test))]
fn shared(text: &str) -> Option<SharedText> {
    if let Some(video) = lumtub_extractor::shared_link::video(text) {
        return Some(SharedText {
            video: Some(video.id),
            seconds: f64::from(video.seconds),
            words: String::new(),
        });
    }
    let words: Vec<_> = text.split_whitespace().collect();
    let words: String = words.join(" ").chars().take(WORDS_MAX).collect();
    (!words.is_empty()).then(|| SharedText {
        words,
        ..SharedText::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_link_opens_and_shared_words_are_searched_for() {
        let link = shared("Title https://youtu.be/abcdefghijk?t=5").unwrap();
        assert_eq!(
            (link.video.as_deref(), link.seconds),
            (Some("abcdefghijk"), 5.0)
        );
        let words = shared(&format!(" two\n words {}", "x".repeat(500))).unwrap();
        assert!(words.video.is_none() && words.words.starts_with("two words x"));
        assert_eq!(words.words.chars().count(), WORDS_MAX);
        assert!(shared(" \n").is_none());
    }

    #[test]
    fn a_swipe_across_seeks_three_minutes_at_most() {
        assert_eq!(Phone::seek_to(100.0, 3600.0, 360.0, 360.0), 280.0);
        assert_eq!(Phone::seek_to(10.0, 60.0, 180.0, 360.0), 40.0);
        assert_eq!(Phone::seek_to(10.0, 60.0, -360.0, 360.0), 0.0);
        assert_eq!(Phone::seek_to(50.0, 60.0, 360.0, 360.0), 60.0);
        assert_eq!(Phone::seek_to(5.0, 0.0, 100.0, 360.0), 5.0);
    }

    #[test]
    fn an_up_swipe_steps_volume_and_keeps_the_rest() {
        // A tenth of the height up is ten percent of the volume.
        assert_eq!(Phone::swipe_steps(0.0, -20.0, 200.0, false), [10.0, 0.0]);
        let [whole, carry] = Phone::swipe_steps(0.0, 1.5, 200.0, false)[..] else {
            panic!("two numbers");
        };
        assert_eq!(whole, 0.0);
        assert!((carry + 0.75).abs() < 1e-9);
        // Brightness covers -50 to 50 over the height.
        assert_eq!(Phone::swipe_steps(0.0, -100.0, 200.0, true), [50.0, 0.0]);
        assert_eq!(Phone::swipe_steps(0.5, 0.0, 0.0, true), [0.0, 0.0]);
    }

    #[test]
    fn a_swipe_changes_the_screen_past_its_distance_or_speed() {
        assert_eq!(Phone::swipe_end(-60.0, 0.0), "fullscreen");
        assert_eq!(Phone::swipe_end(-10.0, -500.0), "fullscreen");
        assert_eq!(Phone::swipe_end(60.0, 0.0), "leave");
        assert_eq!(Phone::swipe_end(10.0, 100.0), "");
    }

    #[test]
    fn a_swipe_on_the_mini_player_opens_or_closes_it() {
        assert_eq!(Phone::mini_swipe(-300.0), "expand");
        assert_eq!(Phone::mini_swipe(300.0), "close");
        assert_eq!(Phone::mini_swipe(100.0), "");
    }

    #[test]
    fn turning_the_phone_enters_and_leaves_full_screen() {
        assert_eq!(Phone::turned(true, false, false, false), "enter");
        assert_eq!(Phone::turned(true, false, false, true), "");
        assert_eq!(Phone::turned(false, true, true, false), "leave");
        // Full screen asked for by hand stays when the phone is upright.
        assert_eq!(Phone::turned(false, true, false, false), "");
    }

    #[test]
    fn a_pinch_fills_or_shows_the_whole_picture() {
        assert_eq!(Phone::pinch_fit(1.3, "contain".into()), "cover");
        assert_eq!(Phone::pinch_fit(1.3, "cover".into()), "");
        assert_eq!(Phone::pinch_fit(0.7, "cover".into()), "contain");
        assert_eq!(Phone::pinch_fit(1.0, "contain".into()), "");
    }

    #[test]
    fn holding_plays_twice_as_fast() {
        assert_eq!(Phone::held_rate(1.0), 2.0);
        assert_eq!(Phone::held_rate(1.5), 3.0);
        assert_eq!(Phone::held_rate(3.0), 4.0);
    }
}
