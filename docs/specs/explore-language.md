# Explore: language filter

What the Language filter on the Explore page promises, and how it keeps
that promise. Code: `nsh-shell/ext/lumtub-native/src/learning_level_language.rs`,
`explore.rs` and `explore_listening.rs` beside it, `player_for_list` in
`youtube.rs`, `crates/lumtub-discover/src/list_lookups.rs`,
`spoken_language` in `crates/lumtub-extractor/src/innertube.rs`. Tests: the
`#[test]`s in those files.

## Promise

With a language picked, Explore shows only videos **spoken** in that
language, never one in another. Videos confirmed by their audio come
first; videos YouTube makes no automatic captions for (most Chinese
videos, and many in other languages) follow when their own texts, not a
translation of them, are in the language. There is no switch to loosen or
tighten this.

## What decides

From the video's own `/youtubei/v1/player` answer, in this order:

1. **The original audio track.** On a video with audio in several
   languages, the track whose `xtags` say `acont=original` (else whose
   name says "original"). A dub is never taken for the original, even
   when YouTube makes it the default.
2. **The automatic captions** (`captionTracks[].kind == "asr"`). YouTube
   makes them from the audio, so their language is the spoken one;
   translations are not in `captionTracks`. A video with automatic
   captions in two languages (seen with dubbed videos) is not told by
   them. Except where YouTube has no speech recognition for the
   language: it then labels the captions as a neighbour (Urdu, Gujarati
   and Punjabi as Hindi, Tamil, Telugu and Bengali news as English, Lao
   as Thai, Azerbaijani as Turkish, Estonian as Finnish; measured on
   2026-11-20 over 1590 videos in 70 languages). When the texts surely
   read as such a language (`captions_mislabelled`), the texts decide.
3. **Only when neither exists**, the title and description read
   together, and only when the title is not a translation: the title
   listed in the language picked (the search is asked in it) is the same
   as the one `/player` gives asked in English. A title the uploader
   translated differs between the two, and such a video is left out.

Whenever 1 or 2 exists it decides, whatever the texts say: an English
lecture with an Italian title and English captions is left out. A video
YouTube does not answer for is left out, except while Lumtub asks about
none because YouTube refuses (see "Asking YouTube"): the listing then
decides, as the page would stay empty for 10 minutes (0 of 240 and 0 of
197 for English, 2026-12-26). A video passes when its listed title reads
as the language, unless the title is in Latin letters and the channel's
name in another script: YouTube lists Chinese videos with their titles
put into English. This is less sure than an answer, so such videos wait
behind those confirmed.

Videos confirmed by 1 or 2 are shown as they come; videos let in by 3
wait behind them and are shown 12 at a time, when the search or its time
ends, or when none was heard for 2 s.

Text is read by `title_language` in the Rust core: the script, then small
words (`LATIN_WORDS`, which leave out words two languages share, such as
`con`, `una`, `in`), then whatlang trigrams, which overrule small words
only when sure and when the language they name has no fewer small words.
A reading is *sure* (source `text`) for a script one language writes,
letters only one language writes (þ/ð Icelandic, қ/ғ/ҳ Uzbek), two small
words, or whatlang at 0.8 or more over four words or more. Otherwise it is
a *guess* (source `guess`, with `alike`: the languages of its script), and
passes for any of them, still only when the title is not a translation:
short titles such as Norwegian or Icelandic news were read as English or
Portuguese and left out. A guess passes for another language of its script only when the text
has no sign of the language guessed that the other does not share, or
has a sign of the other too. Signs are a letter only that language
writes, one of its small words of three letters or more (`es`, `la`,
`do` are words of many), and for English one of `ENGLISH_HINTS` (`it`,
`worth`, `review`, `unboxing`…) in a text with no letter outside ASCII.
Indian tech videos titled `Smart Watch | Is It Worth.?` and `LED
Projector Unboxing & Review` were shown for German (2026-11-26); a German
`Kochen mit Thomas` is no longer let in for Italian, nor an Arabic title
for Persian or Urdu. A text with no sign of anything (`Dagsrevyen 21`)
stays open to its whole script. In Cyrillic, Bulgarian writes no ы, э or
ё and Macedonian none of й, щ, ъ, ы, э, ю, я, ё. ä, ö and ü are not
German's alone (Turkish, Hungarian, Swedish, Finnish, Estonian,
Icelandic write them): they narrow a guess to those languages, and only
ß reads surely as German (`Haber bülteni` was read surely as German).
A guess is never left to the first app alone: the other apps are
asked whether they tell by captions or audio, as that English video's
first answer came without captions.
Small words are listed for English, Spanish, French, German, Portuguese,
Italian, Romanian, Dutch, Afrikaans, Filipino, Basque, Finnish, Albanian,
Javanese, Sundanese and Swahili; a word of two lists marks neither.
A guess never lets in Afrikaans, Javanese, Sundanese or Malay (nearly all
their words are Dutch's or Indonesian's), nor Ukrainian or Belarusian for
a text read as Russian by default.

A video neither audio nor captions tell, of a channel whose videos were
all heard in the language looked for (at least `channelSure`), is shown.

## Finding candidates

The zone's search words are put into the language picked before
searching (`search_words.rs` in the Rust core, which the app gives the
translations it knows and asks which it lacks), so that the search finds videos in it to begin with:

- words in another script (Chinese, Japanese…) always;
- for a language other than English, English words too
  (`哲学 philosophy lecture` → `filosofia lezione di filosofia`), except
  names and words titles write the same everywhere (`Minecraft`, `Plato`,
  `lofi`, `vlog`, see `KEPT_WORDS`);
- a zone of the person's own too; when its translated search runs out,
  its words as written are searched as well.

An English word a zone gives beside its Chinese keyword
(`基督宗教 Christianity`) is that keyword's English, not a name, and is
translated with it (kept as a name, Italian Christianity searched
"Christianity" and kept 0 of 240, 2026-11-19).

The zones' Chinese keywords are not translated themselves: each has its
English in `crates/lumtub-discover/src/search_pivots.json`, which is translated
instead, a run of English words at a time, and which an English search
takes as it is. Translated one by one from Chinese, keywords lost their
sense (体育 → "educazione fisica", 后端 → "rear end"). `直播` and other
words of `glossary` are searched as `live` everywhere, and so is
an English `live`, kept apart from the words around it (put into other
languages with them it became "living": `art live` in Indonesian was
"the art of living"). Jargon and names titles write in English
(`tutorial`, `startup`, `writeup`, `hololive`…) are kept as they are. A test checks
that every Chinese keyword of every zone, sub-category and filter has its
English. Each word of the result is kept once.

Keywords no pivot covers, such as those of a zone the person added, go
into English first and from there into the language picked, in the same
way. Chinese, Japanese and Korean are put into each other directly. A
search already in the language picked is not translated.

The built-in zones' phrases come translated with the app
(`assets/search_phrases.json`): `.github/search_phrases/phrases.txt` lists
them (a test checks every zone's phrase is there), and the Search phrases
workflow translates the list into every language of the filter and
commits the file. Other translated phrases are kept in `cache/search_phrases.json` (language →
phrase → translation) and never asked again; one page's phrases go in
one request, 30 lines at most. A phrase no translator would take is
searched in English, and the log says how many were left so and why.

The search is asked in the language picked (`hl`, as YouTube spells it:
`fil`, `iw`), which YouTube ranks results by: on 2026-11-19, asked from
the same connection, `cristianismo` brought 1 Spanish video in 18 with
`hl=en` and 16 with `hl=es`; `Christentum` 3 German in 6 with `hl=en`,
14 in 16 with `hl=de`. `gl` changed little. Such a listing writes views
and dates its own way: views are read with any thousands separator, and
"il y a 3 ans" or "3 päivää sitten" as the English would be
(`crates/lumtub-extractor/src/ago.rs`, a table of every language this asks
in, tested against what YouTube writes), so that the page shows its dates
in the interface language. The exact count and publishing date of each
kept video are taken from its `/player` answer where it has them (the
date is kept with heard answers; only the website gives one). If the
website listing fails, yt-dlp searches in English.

It is also asked from the language's home country (`gl`) when no region
is picked.

A whole zone's words put into another language may find few videos or
none (`知识 科普` as `conoscenza Scienza popolare` found none uploaded in
the past month, seen on 2026-11-16). When its search runs out, the zone
goes on with its sub-categories' searches, one after another.

### Sub-categories by interface language

Sub-categories about China itself (China news, HK & Taiwan news, Chinese
pop, Chinese animation, Chinese VTubers) are offered to Chinese
interfaces only (`SubAudience.chinese`). Every other interface gets
Local news in their place (`SubAudience.local`), which searches
"<country> news" for, in this order: the region picked, the home country
of the language picked, the home country of the interface language.
A language spoken in many countries (English, Spanish) has none: the
search is "local news" and YouTube goes by where the reader is. Local
news is searched from that country (`gl`). The list of sub-categories
does not change while Lumtub runs, as the interface language applies
after a restart, so a chosen sub-category keeps its place.

### Which are asked first

Few videos can be asked about before the page's time is up, and even a
search put into a language brings mostly others. So the likely ones are
asked first (`likely_first`, `doubt` in `search_words.rs`): those of
channels heard in the language, then those whose listed title and
channel name both read as it, then the title alone, then titles that do
not tell, then titles in other languages, and last those of channels
heard in others. This only orders them: YouTube lists English videos
with their titles put into the language asked in, and such a video is
still left out by its audio. Where a mode goes by views, the searches'
own order stands within each group; the most watched of all searches are
mostly in other languages. Videos truly in the language among the first
20 and 40 asked, by the titles their uploaders gave (2027-01-02, searches
of six zones at once):

| Language | most watched first | the searches' order | likely first |
| --- | --- | --- | --- |
| French | 1, 5 | 4, 12 | 11, 23 |
| French | 0, 4 | 8, 16 | 13, 22 |
| Italian | 1, 13 | 6, 15 | 12, 25 |
| German | 7, 13 | 5, 11 | 16, 23 |

What is shown stays in the order of the mode.

## Asking YouTube

- Each video is asked once per language check, at most 8 at a time
  (4 on phones), started at least 15 ms apart, with a pause of 6 s after
  each 50 and at most 800 an hour. 16 at once with no pause ran 60–70 a
  second with no refusals on 2026-11-20, and a phone asking 8 at once was
  refused 11 s after the app opened on 2026-12-26. NewPipe asks 3 at once
  and pauses 6 to 12 s after each 50; yt-dlp's wiki puts the limit without
  a sign-in near 1000 page and player requests an hour, of which starts
  keep the rest. The pacing is one for every lookup made for a list
  (`list_lookups.rs` in the Rust core) and never holds a video's start
  back. Languages YouTube has no interface in
  (eo, jv, la, su, ti, tk answer HTTP 400) are asked in a near one
  (`youtubeHl`), and their searches name the language
  (`searchAnchor`, such as "basa Jawa"), since asked in the near one
  YouTube brings only its videos. Persian searches go without a region
  (gl=IR brings nothing).
- The apps are asked in turn until one tells by audio or captions:
  the visionOS app a quick start uses, then the TV app, then the website.
  Whichever told last is asked first from then on. When none tells, the
  answer kept is one with the video's title (its texts are read from it),
  and of those one YouTube would play. Live streams never have automatic
  captions or audio track languages, so they are always read by their
  texts; visionOS gives their title and description, while the TV app
  answers them with empty details (seen on 2026-11-14), which once made
  every live stream unreadable. After 20 videos in a
  row where the first app answered without captions and the others did
  not tell either, only one video in 20 still asks the others.
- Every signed-out `/player` request (language checks, quick starts,
  video facts) carries a visitor: the `VISITOR_DATA` and visitor cookies
  of YouTube's home page, opened once every 30 minutes (again after 5
  minutes if it failed), with the consent cookie (`SOCS`). When the page
  names none (seen on 2026-11-14: the page came back without readable
  `VISITOR_DATA`), requests go without a field mask, the
  `responseContext.visitorData` of the first answer becomes the visitor,
  and a request refused with `LOGIN_REQUIRED` is asked once more with it
  (verified the same day: such a visitor gets `OK`). Without one,
  YouTube answers most videos with `LOGIN_REQUIRED` "Sign in to confirm
  you're not a bot" (seen on 2026-11-14 for every app, on a home
  connection in Germany; with any visitor data every answer was `OK`).
- Answers are cut down with `X-Goog-FieldMask` to a few kilobytes of a few
  hundred; if the mask loses the video or is refused, whole answers are
  asked for.
- Explore's listing is already in the language picked, so its titles
  are shown as they are and `/player` is asked in English, for rule 3
  to compare. A caller whose listing is in English asks `/player` in the
  language picked and shows the title it gives.
- If YouTube leaves the video out of half of the last 20 answers (as when
  it asks this network to sign in), or takes the lookups of 5 videos in a
  row for a bot's, nothing is asked for 10 minutes. A video refused is
  not asked about again, whole, as another app or as another visitor:
  that only keeps YouTube refusing, playback included, and one video once
  counted as up to six refusals. The account never goes with these
  lookups: asking this much with it risks the account.
- While nothing is asked, or once the hour's lookups are used up, the
  listing decides, and a page that stays empty says YouTube stopped
  answering for now.

## Channels

The videos heard of each channel are counted by language. A channel with
at least 3 heard videos, all in one language other than the one picked,
is left out without asking about its other videos. A channel heard in
two languages is never skipped. A channel is never let in this way:
each of its videos still has to be heard.

## Keeping answers

Answers told by audio or captions are kept in memory and in
`cache/heard_languages_2.json` (up to 20 000). Answers told by the video's
texts are kept in `cache/heard_languages_text.json` for the language they were
asked in, for a week, then asked again, as YouTube may have made captions
by then. Answers that told nothing are kept in memory only, until Lumtub
is closed (up to 5 000 unheard answers in all). Guesses from titles kept
by earlier versions in `heard_languages.json` are not read back.

## When nothing is found

- Each search of a page (the zone's, then each wider one it goes on
  with) is checked on its own. One that, after 60 answers, has kept none
  and was told another language by audio, captions or the channel for
  at least three in four, stops, and the next search starts.
- After 240 videos with none kept (more after Keep looking), it stops
  and offers to look further.
- Every check writes one log line:
  `Language <name>: kept K of N videos in S s, H told by audio or captions,
  …; <source and language> <count>, …` (`captions fr 12, text en 3`).
  That line is the first thing to read when the filter misbehaves.

## Time limits

Filters together (a language, a viewpoint, a type, 4K) can leave one
video in dozens, and each video read costs a lookup.

- What is found shows as it is found (at most a few times a second),
  not once a page of 20 is together.
- One load looks for 15 s once it has found something, and for 40 s
  while it has found nothing. Then it stops: the videos found stay, the
  check of further videos stops (no lookups go on unseen).
- With 3 or more found, scrolling down goes on from there, as on any
  list. With fewer, the page says how many videos it asked about (not how
  many the searches listed) and only **Keep looking** goes on, from where
  it stopped. Beside it, one chip per filter that is set takes that
  filter off, the narrowest first (quality, viewpoint, type, duration,
  period, sub-category, region) and the language last.
- The log says `<list> stopped looking after its time with N found`.

## News

News is recent: until a time is picked, a search for news keeps to the
last week, and news documentaries and investigations to the last year
(`news_period` in `search_words.rs`, read from the zone's own words). The
Upload date filter shows that period, and **Without This week** takes it
off as it does any filter. In the mix of "All" each news search keeps to
it by itself. Latest and live streams go by periods of their own.
