# TV layout (电视界面)

How Lumtub looks and works on Android TV and Google TV. A TV is read from a
sofa about 3 m away and worked with a remote, so its layout is its own, not
the desktop's made larger. The rules use the levels of
[REQUIREMENTS.md](REQUIREMENTS.md#how-to-read-this-page) (MUST, SHOULD,
DEFAULT), and that page's rules hold here too; this page adds what is
particular to a TV.

Sources: Android TV's layout and focus guides (5 % safe area, 196 dp
four-card rows), Google TV's side menu, Apple's tvOS Human Interface
Guidelines (focus that grows 1.05–1.1, 56 pt targets) and the remote habits
of TV YouTube clients (OK acts when let go, OK held opens a menu, Back goes
to the menu before leaving). Values marked *project value* are Lumtub's own.

Code: `Device.tv`, `lib/ui/tv/` (`TvLayout` holds the sizes),
`lib/ui/player_controls_tv.dart`, and the TV branches of `app_shell.dart`,
`settings_page.dart`, `video_pages.dart` and `video_card.dart`.

## 1. Screen (屏幕)

- **DEFAULT — canvas.** The page is laid out on 960 × 540 logical pixels (a
  1080p picture at a pixel ratio of 2, a 4K one at 4). Sizes on this page
  are in those pixels.
- **MUST — safe area.** Nothing to read or press lies in the outer 5 % of
  the screen (48 × 27 px), which some TVs crop. `_TvFrame` keeps the pages
  inside it; the full-screen player keeps its bars inside
  `TvLayout.safeArea` while the picture fills the screen.
- **MUST — no window.** No title bar, menu bar, window buttons, fill-window,
  theatre or fullscreen buttons; skins' `titleBar` and `menuBar` are not
  drawn.

## 2. Focus and the remote (焦点和遥控器)

- **MUST — one clear focus.** Exactly one thing shows the remote's focus at
  any time, and it is seen at once: a focused card grows by
  `TvLayout.focusScale` (1.06) and gets a 3 px ring in the text colour; a
  focused menu row, key or player button is filled with the text colour
  (on the side menu, the skin's menu text colour) and its words turn black
  or white, whichever reads on the fill; the app's standard rows (settings,
  sheets) take the theme's focus wash, at 20 % of the text colour on a TV.
  The fill and the ring are the text colour, so they keep the text's
  contrast against the page in every palette and skin.
- **MUST — targets.** Everything the remote can focus is at least
  `TvLayout.focusMin` (56 px) in its smaller side: menu rows, keyboard keys,
  player buttons, sheet rows. A list with more rows than fit scrolls; rows
  never shrink below 56 px.
- **MUST — keys.**

  | Key | Does |
  | --- | --- |
  | Arrows | Move the focus; in the player with the bars hidden, left and right seek and up or down show the bars. |
  | OK (Select, Enter, game A) | Acts when it is let go. |
  | OK held 600 ms, or Menu/Info | Opens the focused item's menu (`TvLayout.holdForMenu`). |
  | Back | Closes what is open; on a page, goes to the side menu; on the menu, leaves. |

- **SHOULD — focus memory.** A row gives the focus back to the card it was
  left on; coming back from a video focuses its card; closing a sheet or
  dialog focuses what opened it; a page opened from the menu focuses its
  first item.
- **MUST — nothing by hover or tooltip alone.** A remote has no pointer: a
  name that a computer shows as a tooltip is shown under the focused item
  instead.

## 3. Type (文字)

- **DEFAULT — sizes** are the theme's text styles times the TV text factor
  (1.15, *project value*), then the system's text scale:

  | Use | Theme style | On the TV canvas |
  | --- | --- | --- |
  | Video title in the player, focused video above the rows | `headlineMedium` | 24 × 1.15 |
  | Row and page titles | `titleLarge` | 20 × 1.15 |
  | Card title, menu names | `bodyMedium`, `bodyLarge` | 14–16 × 1.15 |
  | Channel, views, age | `bodySmall`, `bodyMedium` | 12–14 × 1.15 |

  On 960 × 540 this matches Android TV's own type scale (body 14 sp and up).
  Text never goes under 12 px before scaling.
- **SHOULD — fewer words.** Cards show the title (two lines) and channel
  only; views, age and the reason it is recommended show once, above the
  rows, for the focused video. Settings groups show no descriptions.

## 4. Pages (页面)

- **DEFAULT — side menu** (`TvNav`): icons only (64 px) along the left;
  when it takes the focus it opens to 232 px with names over a dimmed page,
  on an opaque panel, and lands on the page shown. From the top: Search,
  Notifications (only when signed in, with the unread count as a badge),
  then the pages (3–7), and Settings at the bottom (with the update dot).
- **DEFAULT — home**: the focused video's details at the top (channel,
  title, facts, reason, picture fading into the page), then horizontal rows
  (Continue watching, Recent) and a grid of large cards, at least
  `TvLayout.cardWidth` (180 px) wide.
- **DEFAULT — search**: an on-screen keyboard (a–z, 0–9, space, delete,
  clear) with recent searches or suggestions beside it, and a key that
  brings up the TV's own keyboard and voice input. Suggestions follow the
  history and suggestion settings.
- **DEFAULT — settings**: groups on the left without a search box or
  descriptions; the group in focus shows its rows on the right.
- **DEFAULT — player**: title and channel large at the top, nothing to press
  there; under the progress bar one row of round buttons (play, next,
  subtitles, bullet chat, speed, quality, more). Volume, Back and power are
  the remote's own keys.
- **SHOULD — choices open as sheets**, not small menus: speed, quality and
  card menus come up as sheets of 56 px rows; lists such as notifications
  open as a side sheet that keeps the focus inside until it closes.

## 5. Learning (学习)

- **DEFAULT** — learning mode is off on a TV until turned on in Settings
  (`AppPreferences.tv`). While it is off, nothing of it shows: no menu
  entry, no handle on the player's edge, no line buttons.

## 6. Skins (皮肤)

- **MUST — every built-in skin works on a TV**, light and dark, with the
  same contrast rules as elsewhere (text 4.5:1, icons and focus 3:1).
- **DEFAULT — what a TV takes from a skin**: the page background and
  decorations, `window.sideBar` for the side menu's panel, `controls.navText`
  and `controls.navSelected` / `navSelectedText` for its rows,
  `cards.video` (with its `focused` state) and `cards.padding` round the
  cards, `cards.durationBadge`, fonts, palette and shapes. `overrides.tv` changes
  any of these for TVs only (see [skins/README.md](../skins/README.md)).
- **MUST** — the remote's focus mark is Lumtub's own (fill or ring in the
  text colour) on top of whatever focused look a skin gives, so a skin can
  add to it but never hide it.

## 7. Checks (检查)

- **MUST — tests** for TV behaviour: `test/tv_layout_test.dart` (OK on
  release, OK held opens the menu, row widths, the menu opening at the page
  shown), the TV cases of `player_controls_test.dart`,
  `narrow_layout_sweep_test.dart` (TV at text × 2) and
  `settings_stores_test.dart` (learning off by default).
- **SHOULD — screenshots** of a TV change at 1920 × 1080 in more than one
  skin, light and dark, attached to the PR.
- **MUST** — the PR says what CI cannot check: how it reads from 3 m on a
  real TV, overscan on older sets, real remotes (Menu key, held OK, key
  repeat) and the TV's own keyboard and voice input.

## Known gaps (已知差距)

1. Not yet checked on a real TV by the project; values marked to check on
   a real TV in REQUIREMENTS.md section 12 still are.
2. Frame-rate matching (REQUIREMENTS.md known gap 11) is not built.
