//! The person's notes on a moment of a video (lib/local_db.dart `putNote`,
//! `notes`, `forgetNote`), kept in lumtub.db beside the summaries.

use lumtub_database::store::StoreError;
use lumtub_database::store_texts;
use nsh_core::prelude::*;

use crate::youtube::message;

/// A note on a moment of a video.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct VideoNote {
    pub id: f64,
    pub video: String,
    /// The video's title when the note was kept.
    pub title: String,
    /// The moment, in milliseconds.
    pub at: f64,
    /// The subtitle words the note is about.
    pub quote: String,
    pub body: String,
}

fn failed(error: StoreError) -> String {
    let (StoreError::Broken(text) | StoreError::Other(text)) = error;
    message(&text, &[])
}

fn path() -> Result<String, String> {
    crate::summary::database().ok_or_else(|| message("There is no data folder.", &[]))
}

/// Notes on videos.
#[module]
pub struct Notes;

#[module]
impl Notes {
    /// Video [video]'s notes, in the order of the video.
    pub fn of(video: String) -> Result<Vec<VideoNote>, String> {
        if video.is_empty() {
            return Ok(Vec::new());
        }
        let found = store_texts::notes(&path()?, &video).map_err(failed)?;
        Ok(found
            .into_iter()
            .map(|n| VideoNote {
                id: n.id as f64,
                video: n.video,
                title: n.title,
                at: n.at as f64,
                quote: n.quote,
                body: n.body,
            })
            .collect())
    }

    /// Keeps a note on [video] (titled [title]) at [at] milliseconds, or,
    /// with a note's [id] (not 0), changes the words of that note.
    pub fn keep(
        id: f64,
        video: String,
        title: String,
        at: f64,
        quote: String,
        body: String,
    ) -> Result<(), String> {
        store_texts::put_note(
            &path()?,
            id as i64,
            &video,
            &title,
            at as i64,
            quote.trim(),
            body.trim(),
        )
        .map(drop)
        .map_err(failed)
    }

    /// Deletes note [id].
    pub fn forget(id: f64) -> Result<(), String> {
        store_texts::forget_note(&path()?, id as i64)
            .map(drop)
            .map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_its_text() {
        assert_eq!(
            failed(StoreError::Other("The note is empty".into())),
            message("The note is empty", &[])
        );
    }
}
