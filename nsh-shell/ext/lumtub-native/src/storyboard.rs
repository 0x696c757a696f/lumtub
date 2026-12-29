//! The seek bar's preview (lib/storyboard.dart): YouTube's storyboards are
//! sprite sheets of small frames. The core picks one from yt-dlp's formats
//! (`lumtub_player::resolved::storyboard`); this finds the frame to show at
//! a time, which TSX cuts out of the sheet.

use lumtub_player::resolved;
use nsh_core::prelude::*;
use serde_json::Value;

use crate::stream;

/// One sprite sheet: its address and how many seconds of video it covers.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Sheet {
    pub url: String,
    pub seconds: f64,
}

/// A storyboard: frames `width` × `height` points, `rows` × `columns` to a
/// sheet, `interval` seconds apart.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Storyboard {
    pub width: f64,
    pub height: f64,
    pub rows: f64,
    pub columns: f64,
    pub interval: f64,
    pub sheets: Vec<Sheet>,
}

/// Where a frame is: the sheet's place in [Storyboard::sheets] and the
/// frame's corner in it, in points.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Tile {
    pub sheet: f64,
    pub x: f64,
    pub y: f64,
}

/// The storyboard of yt-dlp's answer [info], none when it has none.
pub(crate) fn of(info: &Value) -> Option<Storyboard> {
    let board = resolved::storyboard(info)?;
    let seconds = |us: i64| us as f64 / 1e6;
    Some(Storyboard {
        width: board.width as f64,
        height: board.height as f64,
        rows: board.rows as f64,
        columns: board.columns as f64,
        interval: seconds(board.interval),
        sheets: board
            .sheets
            .into_iter()
            .map(|(url, us)| Sheet {
                url,
                seconds: seconds(us),
            })
            .collect(),
    })
}

impl Storyboard {
    /// The frame shown at [time] seconds; the first or last one outside the
    /// video (`StoryboardTile tileAt`).
    fn tile_at(&self, time: f64) -> Option<Tile> {
        if self.sheets.is_empty() || self.interval <= 0.0 || self.columns < 1.0 {
            return None;
        }
        let mut start = 0.0;
        let mut at = self.sheets.len() - 1;
        let mut from = 0.0;
        for (i, sheet) in self.sheets.iter().enumerate() {
            if time < start + sheet.seconds || i == at {
                at = i;
                from = start;
                break;
            }
            start += sheet.seconds;
        }
        let per_sheet = (self.rows * self.columns).max(1.0);
        // The last sheet is shorter than a full one.
        let count = per_sheet
            .min((self.sheets[at].seconds / self.interval).ceil())
            .max(1.0);
        let frame = ((time - from) / self.interval)
            .floor()
            .clamp(0.0, count - 1.0);
        Some(Tile {
            sheet: at as f64,
            x: frame % self.columns * self.width,
            y: (frame / self.columns).floor() * self.height,
        })
    }
}

/// The seek bar's preview frames.
#[module]
pub struct Storyboards;

#[module]
impl Storyboards {
    /// The frame of video [source]'s storyboard (`Playable.storyboard`) at
    /// [seconds]; none when the video has no storyboard.
    pub fn tile(source: f64, seconds: f64) -> Option<Tile> {
        let board = stream::addresses(source as u64)?.storyboard?;
        board.tile_at(if seconds.is_finite() { seconds } else { 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Storyboard {
        let sheet = |seconds| Sheet {
            url: "https://i.ytimg.com/sb.jpg".to_owned(),
            seconds,
        };
        Storyboard {
            width: 160.0,
            height: 90.0,
            rows: 2.0,
            columns: 3.0,
            interval: 10.0,
            sheets: vec![sheet(60.0), sheet(25.0)],
        }
    }

    #[test]
    fn a_time_finds_its_sheet_row_and_column() {
        let board = board();
        let tile = |t| board.tile_at(t).map(|t| (t.sheet, t.x, t.y));
        assert_eq!(tile(0.0), Some((0.0, 0.0, 0.0)));
        assert_eq!(tile(35.0), Some((0.0, 0.0, 90.0)));
        assert_eq!(tile(59.9), Some((0.0, 320.0, 90.0)));
        assert_eq!(tile(60.0), Some((1.0, 0.0, 0.0)));
        // Past the end: the last frame of the shorter last sheet.
        assert_eq!(tile(500.0), Some((1.0, 320.0, 0.0)));
        assert_eq!(tile(-4.0), Some((0.0, 0.0, 0.0)));
    }

    #[test]
    fn a_board_without_sheets_has_no_frame() {
        let mut board = board();
        board.sheets.clear();
        assert!(board.tile_at(1.0).is_none());
    }
}
