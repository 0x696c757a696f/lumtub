//! The subtitle list beside the player (lib/ui/subtitle_list_panel.dart,
//! lib/app/subtitle_actions.dart `listedSubtitleCues`): every line of the
//! subtitle shown with the second subtitle's words beside it, read by the
//! core (`lumtub_subtitle::subtitles::cues`, `subtitle_rows::pair`). A track
//! Lumtub translates is read from the file the player shows; the others are
//! fetched as the player's are, once, and kept while among the last few
//! read.

use std::sync::{Arc, Mutex};

use lumtub_net::http;
use lumtub_subtitle::subtitle_rows::{self, Cue, Row};
use nsh_core::prelude::*;

use crate::youtube::message;
use crate::{stream, subtitle_files};

/// The subtitle files kept read.
const KEPT: usize = 4;

/// The files read last, newest last: address and lines.
static READ: Mutex<Vec<(String, Arc<Vec<Cue>>)>> = Mutex::new(Vec::new());

/// One row of the list.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SubtitleLine {
    /// Seconds from the start.
    pub start: f64,
    pub end: f64,
    pub text: String,
    /// The second subtitle's words spoken with it; none without one.
    pub second: Option<String>,
}

/// The lines of the subtitles shown, for the list beside the player.
#[module]
pub struct SubtitleList;

#[module]
impl SubtitleList {
    /// The rows of video `source`'s subtitle `first` with subtitle `second`
    /// (places in `Playable.subtitles`; -1 for none), as `mode` lists them
    /// (`SubtitleListMode`: `firstOver`, `secondOver`, `first`, `second`),
    /// joined into whole sentences when `sentences`. Rejects with a
    /// sentence to show when a file cannot be read.
    pub async fn lines(
        source: f64,
        first: f64,
        second: f64,
        mode: String,
        sentences: bool,
    ) -> Result<Vec<SubtitleLine>, String> {
        let rows = rows(source, first, second, &mode, sentences).await?;
        Ok(rows
            .into_iter()
            .map(|Row(start, end, text, second)| SubtitleLine {
                start: start as f64 / 1000.0,
                end: end as f64 / 1000.0,
                text,
                second,
            })
            .collect())
    }

    /// Saves the rows [lines] gives as `lumtub-subtitles-{id}.csv` in the
    /// download folder; the file's path.
    pub async fn export(
        source: f64,
        first: f64,
        second: f64,
        mode: String,
        sentences: bool,
        id: String,
    ) -> Result<String, String> {
        let rows = rows(source, first, second, &mode, sentences).await?;
        let name: String = id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .take(64)
            .collect();
        let work = move || -> Result<String, String> {
            let folder = std::path::PathBuf::from(crate::downloads::directory());
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let name = if name.is_empty() {
                "video".to_owned()
            } else {
                name
            };
            let path = folder.join(format!("lumtub-subtitles-{name}.csv"));
            std::fs::write(&path, subtitle_rows::csv(&rows)).map_err(|e| e.to_string())?;
            Ok(path.to_string_lossy().into_owned())
        };
        http::runtime()
            .spawn_blocking(work)
            .await
            .map_err(|_| "The export was stopped.".to_owned())?
    }
}

/// The rows [SubtitleList::lines] lists.
async fn rows(
    source: f64,
    first: f64,
    second: f64,
    mode: &str,
    sentences: bool,
) -> Result<Vec<Row>, String> {
    let read = |index: f64| async move {
        if index >= 0.0 {
            cues(source, index).await.map(Some)
        } else {
            Ok(None)
        }
    };
    // One that cannot be read leaves the other listed.
    let (main, other) = either(read(first).await, read(second).await)?;
    let rows = listed(
        main.as_deref().map(Vec::as_slice),
        other.as_deref().map(Vec::as_slice),
        mode,
    );
    Ok(if sentences {
        subtitle_rows::sentences(&rows)
    } else {
        rows
    })
}

/// The two subtitles read: the one that could be when the other could not,
/// else why not.
fn either<T>(
    main: Result<Option<T>, String>,
    second: Result<Option<T>, String>,
) -> Result<(Option<T>, Option<T>), String> {
    match (main, second) {
        (Ok(main), Ok(second)) => Ok((main, second)),
        (Ok(Some(main)), Err(_)) => Ok((Some(main), None)),
        (Err(_), Ok(Some(second))) => Ok((None, Some(second))),
        (Err(e), _) | (_, Err(e)) => Err(e),
    }
}

/// What the list shows of the [main] and [second] subtitles' lines (none
/// when off), as `listedSubtitleCues` picks by [mode].
fn listed(main: Option<&[Cue]>, second: Option<&[Cue]>, mode: &str) -> Vec<Row> {
    match (main, second) {
        (None, None) => Vec::new(),
        (None, Some(second)) => subtitle_rows::pair(second, &[]),
        (Some(main), None) => subtitle_rows::pair(main, &[]),
        (Some(main), Some(second)) => match mode {
            "first" => subtitle_rows::pair(main, &[]),
            "second" => subtitle_rows::pair(second, &[]),
            "secondOver" => subtitle_rows::pair(second, main),
            _ => subtitle_rows::pair(main, second),
        },
    }
}

/// The lines of subtitle [index] of video [source].
pub(crate) async fn cues(source: f64, index: f64) -> Result<Arc<Vec<Cue>>, String> {
    let unreadable = || message("This subtitle can't be listed", &[]);
    let url = stream::addresses(source as u64)
        .and_then(|a| a.subtitle(index as usize))
        .ok_or_else(unreadable)?;
    // The player's own translation grows as playback goes on, so it is read
    // each time.
    if let Some(path) = subtitle_files::made(&url) {
        let file = http::runtime()
            .spawn_blocking(move || std::fs::read(path).ok())
            .await
            .ok()
            .flatten()
            .ok_or_else(unreadable)?;
        return Ok(Arc::new(parsed(&file)));
    }
    if let Some((_, kept)) = READ
        .lock()
        .expect("lock poisoned by a panic")
        .iter()
        .find(|(u, _)| *u == url)
    {
        return Ok(Arc::clone(kept));
    }
    let body = match crate::speech::read(&url).or_else(|| crate::local_video::subtitle(&url)) {
        Some(local) => local,
        None => {
            let asked = url.clone();
            http::runtime()
                .spawn(async move { subtitle_files::download(&asked).await.ok() })
                .await
                .ok()
                .flatten()
                .ok_or_else(|| message("Couldn't connect. Check your network or proxy.", &[]))?
                .into_bytes()
        }
    };
    let lines = Arc::new(parsed(&body));
    let mut read = READ.lock().expect("lock poisoned by a panic");
    read.retain(|(u, _)| *u != url);
    if read.len() >= KEPT {
        read.remove(0);
    }
    read.push((url, Arc::clone(&lines)));
    Ok(lines)
}

/// The lines of the subtitle file [body].
fn parsed(body: &[u8]) -> Vec<Cue> {
    lumtub_subtitle::subtitles::cues(&String::from_utf8_lossy(body))
        .into_iter()
        .map(|c| Cue(c.start as i64, c.end as i64, c.text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: i64, text: &str) -> Cue {
        Cue(start, start + 900, text.to_owned())
    }

    #[test]
    fn one_subtitle_that_cannot_be_read_leaves_the_other() {
        let bad = || Err::<Option<u8>, _>("no".to_owned());
        assert_eq!(either(Ok(Some(1)), bad()), Ok((Some(1), None)));
        assert_eq!(either(bad(), Ok(Some(2))), Ok((None, Some(2))));
        assert_eq!(either(bad(), Ok(None)), Err("no".to_owned()));
        assert_eq!(either::<u8>(bad(), bad()), Err("no".to_owned()));
    }

    #[test]
    fn the_mode_picks_what_is_listed_and_on_top() {
        let main = [line(0, "Hello"), line(1000, "World")];
        let second = [line(0, "你好"), line(1000, "世界")];
        let first_over = listed(Some(&main), Some(&second), "firstOver");
        assert_eq!(first_over[0].2, "Hello");
        assert_eq!(first_over[0].3.as_deref(), Some("你好"));
        let second_over = listed(Some(&main), Some(&second), "secondOver");
        assert_eq!(second_over[1].2, "世界");
        assert_eq!(second_over[1].3.as_deref(), Some("World"));
        assert!(
            listed(Some(&main), Some(&second), "first")
                .iter()
                .all(|r| r.3.is_none())
        );
        assert_eq!(listed(Some(&main), Some(&second), "second")[0].2, "你好");
        assert_eq!(listed(None, Some(&second), "firstOver")[0].2, "你好");
        assert!(listed(None, None, "firstOver").is_empty());
    }
}
