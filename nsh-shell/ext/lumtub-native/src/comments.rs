//! The comments under a video, as the website loads them (and as
//! lib/youtube_comments.dart asks for them, signed out): the comment
//! section's token, the page of its header with the sort orders' tokens,
//! then pages of comments, read by the core (`lumtub_extractor::comments::page`).

use std::sync::Mutex;

use lumtub_extractor::{comment_action, comments, posts};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::emoji_pictures::ChatPart;
use crate::search;

/// The most comments one page keeps (YouTube sends about 20).
const MAX_COMMENTS: usize = 100;
/// The longest comment kept, in characters; YouTube's own limit is 10 000.
const MAX_TEXT: usize = 10_000;
/// The longest name, date or count kept, in characters.
const MAX_SHORT: usize = 300;
/// The most custom emoji one comment keeps.
const MAX_EMOJIS: usize = 100;
/// The longest continuation token taken from the page.
pub(crate) const MAX_TOKEN: usize = 4096;

/// The like and dislike buttons of a comment or a post, as its page brings
/// them signed in: `like`, `dislike` or empty, and the action each sends.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CommentRating {
    pub state: String,
    pub like: Option<String>,
    pub unlike: Option<String>,
    pub dislike: Option<String>,
    pub undislike: Option<String>,
}

impl From<comments::Rating> for CommentRating {
    fn from(r: comments::Rating) -> Self {
        Self {
            state: r.state,
            like: token(r.like),
            unlike: token(r.unlike),
            dislike: token(r.dislike),
            undislike: token(r.undislike),
        }
    }
}

/// The last comment read with its buttons, by id: the ones of a comment that
/// came without are made from them (lib/app/comments_loader.dart).
static TEMPLATE: Mutex<Option<(String, comments::Rating)>> = Mutex::new(None);

/// Keeps a template from [list] in [template] and gives every comment that
/// came without buttons the ones made from it.
fn fill(list: &mut [comments::Comment], template: &mut Option<(String, comments::Rating)>) {
    if let Some(c) = list.iter().find(|c| c.rating.is_some()) {
        *template = c.rating.clone().map(|r| (c.id.clone(), r));
    }
    let Some((from, rating)) = template else {
        return;
    };
    for c in list.iter_mut().filter(|c| c.rating.is_none()) {
        let made =
            |action: &Option<String>| comment_action::action_for(action.as_deref()?, from, &c.id);
        let like = made(&rating.like);
        if like.is_some() {
            c.rating = Some(comments::Rating {
                state: String::new(),
                like,
                unlike: made(&rating.unlike),
                dislike: made(&rating.dislike),
                undislike: made(&rating.undislike),
            });
        }
    }
}

/// A comment or a post after one of its buttons was pressed.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RatedComment {
    pub likes: String,
    pub rating: CommentRating,
    /// What `Account.rateComment` sends.
    pub action: String,
}

/// A comment as the list shows it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CommentRow {
    pub id: String,
    pub author: String,
    pub text: String,
    /// The emoji in [text] drawn as pictures, each a name and its address.
    pub emojis: Vec<ChatPart>,
    /// The author's picture; empty when the answer has none.
    pub avatar: String,
    /// The author's channel, which the picture and name open; empty when
    /// the answer does not say.
    pub channel_id: String,
    /// When it was written, as YouTube wrote it ("3 days ago").
    pub published: String,
    /// Likes in short ("1.2K"); empty for none.
    pub likes: String,
    pub replies: f64,
    /// The token for its replies; none without replies.
    pub replies_token: Option<String>,
    pub pinned: bool,
    /// Hearted by the video's creator.
    pub hearted: bool,
    /// The creator's picture on the heart; empty when the answer has none.
    pub heart_avatar: String,
    /// YouTube's own "liked by" words; empty when unsaid.
    pub heart_tooltip: String,
    /// Written by the video's creator.
    pub by_uploader: bool,
    /// What the cookie sign-in replies with; none signed out.
    pub reply_params: Option<String>,
    /// Its like and dislike buttons; none signed out.
    pub rating: Option<CommentRating>,
}

/// One page of comments.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct CommentPage {
    pub comments: Vec<CommentRow>,
    /// The token for the next page; none on the last.
    pub continuation: Option<String>,
    /// How many comments the video has, as YouTube wrote it; empty when
    /// unsaid.
    pub count: String,
    /// What the cookie sign-in writes a comment with; none signed out.
    pub create_params: Option<String>,
}

/// [data] in standard base64 with padding.
fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let bytes = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(bytes[0]) << 16) | (u32::from(bytes[1]) << 8) | u32::from(bytes[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= chunk.len() {
                char::from(ALPHABET[(n >> shift & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// The token of video [id]'s comment section, built as yt-dlp's
/// `_generate_comment_continuation` does (`videoSectionToken` in
/// lib/youtube_comments.dart). [id] was checked to be a video id.
pub(crate) fn section_token(id: &str) -> String {
    let text =
        format!("\x12\r\x12\x0b{id}\x18\x062'\"\x11\"\x0b{id}0\x00x\x020\x00B\x10comments-section");
    base64(text.as_bytes())
}

/// Whether [id] has the shape of a community post's id
/// (lib/link_video.dart `_postId`), so it can go into an address unchanged.
pub(crate) fn is_post_id(id: &str) -> bool {
    id.len() >= 12
        && id.len() <= 64
        && id.starts_with("Ug")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The `/next` request for the page after [token], in the interface
/// language [hl].
pub(crate) fn request(token: &str, hl: &str) -> Value {
    let hl = crate::web_session::youtube_hl(hl);
    // The counts in the answer are written in this language.
    lumtub_extractor::counts::set_language(&hl);
    json!({
        "context": {"client": {
            "clientName": "WEB",
            "clientVersion": search::CLIENT_VERSION,
            "hl": hl,
        }},
        "continuation": token,
    })
}

fn cut(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

fn token(token: Option<String>) -> Option<String> {
    token.filter(|t| !t.is_empty() && t.len() <= MAX_TOKEN)
}

/// A picture's address, empty unless it is a secure one of a sane length.
fn picture(address: Option<String>) -> String {
    address
        .filter(|a| a.starts_with("https://") && a.len() <= MAX_TOKEN)
        .unwrap_or_default()
}

/// The rows in a read page.
fn rows(mut page: comments::Page) -> CommentPage {
    // Signed out, no button could be pressed.
    if crate::web_session::status().signed_in {
        let mut template = TEMPLATE.lock().expect("lock poisoned by a panic");
        fill(&mut page.comments, &mut template);
    }
    let comments = page
        .comments
        .into_iter()
        .filter(|c| crate::filters::keep_commenter(&c.author, c.channel_id.as_deref()))
        .take(MAX_COMMENTS)
        .map(|c| CommentRow {
            id: cut(&c.id, MAX_SHORT),
            author: cut(&c.author, MAX_SHORT),
            text: cut(&c.text, MAX_TEXT),
            emojis: c
                .emojis
                .into_iter()
                .take(MAX_EMOJIS)
                .map(|(name, url)| ChatPart {
                    text: cut(&name, MAX_SHORT),
                    picture: picture(Some(url)),
                })
                .filter(|e| !e.picture.is_empty())
                .collect(),
            avatar: picture(c.avatar),
            channel_id: cut(&c.channel_id.unwrap_or_default(), MAX_SHORT),
            heart_avatar: picture(c.heart_avatar),
            heart_tooltip: cut(&c.heart_tooltip.unwrap_or_default(), MAX_SHORT),
            published: cut(&c.published, MAX_SHORT),
            likes: cut(&c.likes, MAX_SHORT),
            replies: c.reply_count.max(0) as f64,
            replies_token: token(c.replies_token),
            pinned: c.pinned,
            hearted: c.hearted,
            by_uploader: c.by_uploader,
            reply_params: token(c.reply_params),
            rating: c.rating.map(CommentRating::from),
        })
        .collect();
    CommentPage {
        comments,
        continuation: token(page.continuation),
        count: cut(&page.count, MAX_SHORT),
        create_params: token(page.create_params),
    }
}

/// The section's header page [header] read: its sort order's token
/// (newest first when [newest], else top comments), its count and the
/// comment box's `createParams`.
pub(crate) fn sorted(header: &Value, newest: bool) -> (Option<String>, String, Option<String>) {
    let page = comments::page(header);
    let pick = if newest {
        page.newest_token.or(page.top_token)
    } else {
        page.top_token
    };
    (
        token(pick),
        cut(&page.count, MAX_SHORT),
        token(page.create_params),
    )
}

/// [page] with the comment box [create] of the header, when the page has none.
pub(crate) fn with_box(mut page: CommentPage, create: Option<String>) -> CommentPage {
    page.create_params = page.create_params.or(create);
    page
}

/// The comments in YouTube's answer [answer]; [count] stands in for a page
/// that does not say its own.
pub(crate) fn read(answer: &Value, count: &str) -> CommentPage {
    let mut page = rows(comments::page(answer));
    if page.count.is_empty() {
        page.count = count.to_owned();
    }
    page
}

/// A choice of a post's poll; [select] and [deselect] are the actions that
/// vote for it and take the vote back.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PollChoice {
    pub text: String,
    pub selected: bool,
    /// Its share of the votes, 0 to 1, once the user voted.
    pub ratio: Option<f64>,
    /// The share as YouTube writes it; empty when unsaid.
    pub percent: String,
    pub select: Option<String>,
    pub deselect: Option<String>,
}

impl From<posts::PollChoice> for PollChoice {
    fn from(c: posts::PollChoice) -> Self {
        Self {
            text: cut(&c.text, MAX_SHORT),
            selected: c.selected,
            ratio: c.ratio.map(|r| r.clamp(0.0, 1.0)),
            percent: cut(&c.percent, MAX_SHORT),
            select: token(c.select),
            deselect: token(c.deselect),
        }
    }
}

/// A poll after a vote.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct VotedPoll {
    pub choices: Vec<PollChoice>,
    /// What `Account.rateComment` sends.
    pub action: String,
}

/// The `params` of a post's own page in its HTML (`FEpost_detail`), which
/// the cookie sign-in loads with the comment box.
fn detail_params(html: &str) -> Option<&str> {
    let rest = html
        .split_once(r#""browseId":"FEpost_detail","params":""#)?
        .1;
    let params = rest.split_once('"')?.0;
    (!params.is_empty() && params.len() <= MAX_TOKEN).then_some(params)
}

/// The first page of post [id]'s comments as the website loads it signed
/// in; none when that gives nothing.
async fn signed_post(id: &str, newest: bool, language: &str) -> Option<CommentPage> {
    let mut ask = lumtub_net::http::client()
        .get(format!("https://www.youtube.com/post/{id}?hl=en"))
        .timeout(crate::youtube::ANSWER_LIMIT);
    for (key, value) in crate::youtube::web_headers() {
        ask = ask.header(key, value);
    }
    let response = ask.send().await.ok()?;
    if response.status().as_u16() != 200 {
        return None;
    }
    let html = lumtub_net::http::read_capped(response).await?;
    let html = String::from_utf8_lossy(&html);
    let browse = async |body: Value| {
        let answer = crate::web_session::post("browse", body, language, false)
            .await
            .ok()?;
        (answer.status == 200).then(|| answer.json())
    };
    let mut body = request("", language);
    let map = body.as_object_mut()?;
    map.remove("continuation");
    map.insert("browseId".into(), "FEpost_detail".into());
    map.insert("params".into(), detail_params(&html)?.into());
    let header = browse(body).await?;
    let (token, count, create) = sorted(&header, newest);
    let Some(token) = token else {
        let page = read(&header, &count);
        return (!page.comments.is_empty()).then_some(page);
    };
    let page = browse(request(&token, language)).await?;
    Some(with_box(read(&page, &count), create))
}

/// The like and dislike buttons under comments and posts
/// (lib/ui/rating_buttons.dart), the votes in a post's poll, and a post's
/// comments as the cookie sign-in reads them.
#[module]
pub struct CommentRatings;

#[module]
impl CommentRatings {
    /// The first page of comments under post [id] with the cookie sign-in,
    /// which brings the comment box; else as `YouTube.postComments`.
    pub async fn post_page(
        id: String,
        newest: bool,
        language: String,
    ) -> Result<CommentPage, String> {
        if is_post_id(&id) && crate::web_session::status().signed_in {
            let (post, tag) = (id.clone(), crate::youtube::short_tag(language.clone()));
            let signed =
                crate::youtube::on_core(async move { Ok(signed_post(&post, newest, &tag).await) })
                    .await?;
            if let Some(page) = signed {
                return Ok(page);
            }
        }
        crate::youtube::YouTube::post_comments(id, newest, language).await
    }

    /// A comment with the buttons [rating] and [likes] likes after [want]
    /// (`like` or `dislike`) is pressed; none without that button.
    pub fn press(rating: CommentRating, likes: String, want: String) -> Option<RatedComment> {
        let rating = comments::Rating {
            state: rating.state,
            like: rating.like,
            unlike: rating.unlike,
            dislike: rating.dislike,
            undislike: rating.undislike,
        };
        let (action, rating, likes) = rating.pressed(&want, &likes)?;
        Some(RatedComment {
            likes,
            rating: rating.into(),
            action,
        })
    }

    /// The poll [choices] after a vote for the one at [index], which takes
    /// the vote back when it is there already; none when it cannot be.
    pub fn vote(mut choices: Vec<PollChoice>, index: f64) -> Option<VotedPoll> {
        let picked = choices.get(index as usize)?;
        let on = !picked.selected;
        let action = if on { &picked.select } else { &picked.deselect }.clone()?;
        for (at, choice) in choices.iter_mut().enumerate() {
            choice.selected = on && at == index as usize;
        }
        Some(VotedPoll { choices, action })
    }
}

/// Searching the comments read so far (lib/ui/comments_view.dart
/// `commentMatches`).
#[module]
pub struct CommentSearch;

#[module]
impl CommentSearch {
    /// The places of the `comments` whose text or author's name holds every
    /// word of `query`, without regard to case; all of them when it has no
    /// word.
    pub fn find(comments: Vec<CommentRow>, query: String) -> Vec<f64> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        comments
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                let text = format!("{}\n{}", c.text, c.author).to_lowercase();
                words.iter().all(|word| text.contains(word.as_str()))
            })
            .map(|(at, _)| at as f64)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn the_section_token_is_the_websites() {
        assert_eq!(
            section_token("dQw4w9WgXcQ"),
            "Eg0SC2RRdzR3OVdnWGNRGAYyJyIRIgtkUXc0dzlXZ1hjUTAAeAIwAEIQY29tbWVudHMtc2VjdGlvbg=="
        );
    }

    #[test]
    fn an_empty_answer_has_no_comments() {
        let page = read(&json!({}), "12");
        assert!(page.comments.is_empty());
        assert_eq!(page.continuation, None);
        assert_eq!(page.count, "12");
        assert_eq!(sorted(&json!({}), true), (None, String::new(), None));
    }

    #[test]
    fn only_a_secure_picture_is_kept() {
        let secure = "https://example.com/a.jpg";
        assert_eq!(picture(Some(secure.into())), secure);
        assert_eq!(picture(Some("http://example.com/a.jpg".into())), "");
        assert_eq!(picture(None), "");
    }

    #[test]
    fn a_long_token_is_dropped() {
        assert_eq!(token(Some("x".repeat(MAX_TOKEN + 1))), None);
        assert_eq!(token(Some(String::new())), None);
        assert_eq!(token(Some("abc".into())).as_deref(), Some("abc"));
    }

    fn comment(text: &str, author: &str) -> CommentRow {
        CommentRow {
            id: String::new(),
            author: author.into(),
            text: text.into(),
            emojis: Vec::new(),
            avatar: String::new(),
            published: String::new(),
            likes: String::new(),
            replies: 0.0,
            replies_token: None,
            pinned: false,
            hearted: false,
            channel_id: String::new(),
            heart_avatar: String::new(),
            heart_tooltip: String::new(),
            by_uploader: false,
            reply_params: None,
            rating: None,
        }
    }

    #[test]
    fn a_vote_moves_and_is_taken_back() {
        let choice = |n: usize, selected: bool| PollChoice {
            text: format!("{n}"),
            selected,
            ratio: None,
            percent: String::new(),
            select: Some(format!("S{n}")),
            deselect: (n == 0).then(|| "D0".to_owned()),
        };
        let on =
            |poll: &VotedPoll| -> Vec<bool> { poll.choices.iter().map(|c| c.selected).collect() };
        let poll = CommentRatings::vote(vec![choice(0, false), choice(1, true)], 0.0).unwrap();
        assert_eq!((poll.action.as_str(), on(&poll)), ("S0", vec![true, false]));
        let poll = CommentRatings::vote(poll.choices, 0.0).unwrap();
        assert_eq!(
            (poll.action.as_str(), on(&poll)),
            ("D0", vec![false, false])
        );
        assert_eq!(CommentRatings::vote(vec![choice(1, true)], 0.0), None);
        assert_eq!(CommentRatings::vote(vec![choice(1, true)], 4.0), None);
    }

    #[test]
    fn a_search_needs_every_word_in_the_text_or_the_author() {
        let list = vec![
            comment("Great Video", "@Anna"),
            comment("so great", "@bob"),
            comment("nothing", "@GREAT_fan"),
        ];
        let find = |q: &str| CommentSearch::find(list.clone(), q.into());
        assert_eq!(find("GREAT"), [0.0, 1.0, 2.0]);
        assert_eq!(find("great anna"), [0.0]);
        assert_eq!(find("  video\t great "), [0.0]);
        assert_eq!(find("bob anna"), Vec::<f64>::new());
        assert_eq!(find("   "), [0.0, 1.0, 2.0]);
    }

    #[test]
    fn a_comment_without_buttons_gets_them_from_another() {
        // One field holding the comment's id.
        let action = "CgdVZ3hBQUFB";
        let bare = |id: &str, rating| comments::Comment {
            id: id.into(),
            author: String::new(),
            text: String::new(),
            avatar: None,
            channel_id: None,
            published: String::new(),
            likes: String::new(),
            reply_count: 0,
            replies_token: None,
            pinned: false,
            hearted: false,
            heart_avatar: None,
            heart_tooltip: None,
            by_uploader: false,
            emojis: Default::default(),
            rating,
            detail_token: None,
            reply_params: None,
        };
        let first = comments::Rating {
            state: "like".into(),
            like: Some(action.into()),
            unlike: None,
            dislike: None,
            undislike: None,
        };
        let mut template = None;
        let mut list = [bare("UgxAAAA", Some(first)), bare("UgyBBBB", None)];
        fill(&mut list, &mut template);
        let made = list[1].rating.clone().unwrap();
        assert_eq!(made.state, "");
        assert_eq!(made.like.as_deref(), Some("CgdVZ3lCQkJC"));
    }

    #[test]
    fn a_post_page_names_its_detail_params() {
        let html = r#"x{"browseId":"FEpost_detail","params":"abc%3D"}y"#;
        assert_eq!(detail_params(html), Some("abc%3D"));
        assert_eq!(detail_params("none"), None);
    }

    #[test]
    fn the_creators_heart_and_the_channel_reach_the_row() {
        let page = rows(comments::Page {
            comments: vec![comments::Comment {
                id: "c1".into(),
                author: "@viewer".into(),
                text: "Nice".into(),
                avatar: None,
                channel_id: Some("UCviewer".into()),
                published: String::new(),
                likes: String::new(),
                reply_count: 0,
                replies_token: None,
                pinned: false,
                hearted: true,
                heart_avatar: Some("https://yt3.ggpht.com/creator".into()),
                heart_tooltip: Some("Hearted".into()),
                by_uploader: false,
                emojis: Default::default(),
                rating: None,
                detail_token: None,
                reply_params: None,
            }],
            ..Default::default()
        });
        let row = &page.comments[0];
        assert!(row.hearted && !row.by_uploader);
        assert_eq!(row.channel_id, "UCviewer");
        assert_eq!(row.heart_avatar, "https://yt3.ggpht.com/creator");
        assert_eq!(row.heart_tooltip, "Hearted");
    }
}
