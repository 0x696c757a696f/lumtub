//! What a skin's side gives the interface beside its fills: the pictures
//! under a part, its edges, the logo and the pictures of the player's deck.
//! No files and no state, so the skin designer on the web draws with the
//! same code (`nsh-shell/designer/native`).

use std::borrow::Cow;

use nsh_core::prelude::*;
use serde_json::Value;

use crate::skin_paint;
use crate::skin_theme::Color;
use crate::warm::warm_color;

/// A picture a skin lays under a surface: what `Skins.pictures` answers.
#[derive(Debug, Clone, JsObject)]
pub struct SkinPicture {
    /// The picture as a `data:` URL.
    pub url: String,
    /// "cover", "contain" or "fill".
    pub fit: String,
    pub opacity: f64,
    /// What stays in view when it is cropped, each 0 to 1 from the top left.
    pub focus_x: f64,
    pub focus_y: f64,
}

/// A skin's logo (`logo`): what `Skins.logo` answers.
#[derive(Debug, Clone, JsObject)]
pub struct SkinLogo {
    /// The name as the skin writes it, "" for the app's own.
    pub text: String,
    /// Its family, "" for the headings' one.
    pub font: String,
    pub size: f64,
    /// The name's colour, "" for the page's text.
    pub fill: String,
    /// A gradient name's fill, as CSS for the text's own `backgroundImage`
    /// (clipped to its glyphs); "" for a flat one.
    pub gradient: String,
    /// The colour of the light round the name, "" for none.
    pub glow: String,
    /// The colour of the name's shadow, just under it, "" for none.
    pub shadow: String,
    /// The badge's triangle's colour, "" for the one on the accent.
    pub icon: String,
    /// The colour of the thin outline round the name's letters, "" for none.
    pub stroke: String,
}

/// The edges of a skin's surface: what `Skins.edges` answers.
#[derive(Debug, Clone, JsObject)]
pub struct SurfaceEdges {
    /// CSS `box-shadow`, "" for none.
    pub shadow: String,
    /// The border's colour, when it has one.
    pub border: Option<String>,
    /// The bottom and right border's colour, where it is not `border`'s.
    pub border_end: Option<String>,
    pub border_width: f64,
    /// The sides the border is on; all four when empty.
    pub sides: Vec<String>,
    /// Its own corner radius, over the theme's.
    pub radius: Option<f64>,
}

/// The pictures [side] lays under `part`'s fill (cover, contain or fill;
/// tiled ones are in the fill itself), bottom first. `picture` gives a
/// picture of the skin's folder by its name.
pub(crate) fn pictures(
    side: &Value,
    part: &str,
    picture: &dyn Fn(&str) -> Option<Cow<'static, [u8]>>,
) -> Vec<SkinPicture> {
    let surface = skin_paint::surface(side, part);
    let under = surface
        .as_ref()
        .and_then(skin_paint::under_pictures)
        .map(|drawn| SkinPicture {
            url: skin_paint::data_url(drawn.as_bytes()),
            fit: "fill".to_owned(),
            opacity: 1.0,
            focus_x: 0.5,
            focus_y: 0.5,
        });
    let above = surface
        .map(|s| skin_paint::pictures(&s))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| {
            Some(SkinPicture {
                url: skin_paint::data_url(&picture(&p.name)?),
                fit: p.fit,
                opacity: p.opacity,
                focus_x: p.focus.0,
                focus_y: p.focus.1,
            })
        });
    under.into_iter().chain(above).collect()
}

/// The logo of [side] under the warm light (`SkinWordmark`); none for a
/// skin that keeps the app's.
pub(crate) fn logo(side: &Value, warmth: f64) -> Option<SkinLogo> {
    let logo = side.get("logo").filter(|l| !l.is_null())?;
    let text = |key: &str| {
        logo.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .take(64)
            .collect::<String>()
    };
    let warmed = |c: Color| warm_color(c, warmth).hex();
    let fill = logo.get("fill");
    // The gradient's colours along it, for what lies behind the name.
    let (bands, across) = fill
        .and_then(|f| skin_paint::text_bands(f, 8, warmth))
        .unwrap_or_default();
    let flat = fill.and_then(crate::skin_theme::fill_color).map(warmed);
    // The fill covers the shadows too, and leaves them only their
    // strength (`SkinWordmark`'s mask).
    let behind = |key: &str, band: usize| {
        let own = Color::parse(&text(key))?;
        let Some(over) = bands.get(band).or(flat.as_ref()) else {
            return Some(warmed(own));
        };
        let over = Color::parse(over)?;
        Some(
            Color {
                a: over.a * own.a,
                ..over
            }
            .hex(),
        )
    };
    let glow = behind("glow", bands.len() / 2).unwrap_or_default();
    let shadow = behind("shadow", bands.len().saturating_sub(1)).unwrap_or_default();
    Some(SkinLogo {
        glow,
        // Under a name of many colours across, no one colour fits.
        shadow: if across { String::new() } else { shadow },
        gradient: fill
            .and_then(|f| skin_paint::text_gradient(f, warmth))
            .unwrap_or_default(),
        text: text("text"),
        font: text("font"),
        size: logo
            .get("size")
            .and_then(Value::as_f64)
            .unwrap_or(22.0)
            .clamp(12.0, 40.0),
        fill: flat.unwrap_or_default(),
        icon: Color::parse(&text("badgeIcon"))
            .map(warmed)
            .unwrap_or_default(),
        stroke: Color::parse(&text("stroke"))
            .map(warmed)
            .unwrap_or_default(),
    })
}

/// A picture of the deck or display of [side] (`skin_player`), as an SVG
/// document: `part` is body, screen, groove, fill, knob, meter, column or a
/// button (play, pause, back, forward, each also `:hover` or `:pressed`).
pub(crate) fn player_picture(side: &Value, part: &str, width: f64, warmth: f64) -> Option<String> {
    use crate::skin_player as drawn;
    match part {
        "body" => drawn::deck_body(side, width, warmth),
        "screen" => drawn::deck_screen(side, width, warmth),
        "groove" => drawn::deck_groove(side, width, false, warmth),
        "fill" => drawn::deck_groove(side, width, true, warmth),
        "knob" => drawn::deck_knob(side, warmth),
        "meter" => drawn::meter(side, false, warmth),
        "column" => drawn::meter(side, true, warmth),
        button => {
            let (kind, state) = button.split_once(':').unwrap_or((button, ""));
            drawn::deck_button(side, kind, state, warmth)
        }
    }
}

/// The shadows, border and radius of `part` of [side]; none when the skin
/// has no such surface.
pub(crate) fn edges(side: &Value, part: &str, warmth: f64) -> Option<SurfaceEdges> {
    let e = skin_paint::edges(&skin_paint::surface(side, part)?, warmth);
    Some(SurfaceEdges {
        shadow: e.shadow,
        border: e.border,
        border_end: e.border_end,
        border_width: e.border_width,
        sides: e.sides,
        radius: e.radius,
    })
}
