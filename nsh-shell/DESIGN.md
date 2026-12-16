# Lumtub on NSH: design

The test shell draws every control through its own `ui` layer (`src/ui`),
as NSH's design guide asks; pages compose it and never import or style
`nsh/base` elements themselves (see "NSH rules" at the end). It looks like
the Flutter app's default skin, Mint, and takes any other skin while it
runs.

## Tokens and where they come from

| Token | Source |
| --- | --- |
| Colour roles (`background`, `foreground`, `card`, `primary`, `muted`, `accent`, `selected`, `border`, `input`, `ring`, ...) | The skin's `colors` (`page`, `text`, `accent`, `card`, `selected`, `muted`, `border`), with the Flutter app's derivations (`lib/ui/palettes.dart`: text over page, black or white on the accent by contrast) in `ext/lumtub-native/src/skin_theme.rs` |
| `radius`, `radius-lg`, `radius-thumbnail` | The skin's `shape.controlRadius`, `cardRadius`, `thumbnailRadius` (6, 8, 8 when left out) |
| `space` | The Flutter app's 4-point grid |
| `type` | The Flutter app's desktop text sizes |
| `control` | Button and field heights, 28 and 36 points |
| `motion` | The Flutter app's motion durations: 120, 200, 320 ms |

`themes/mint.json` is generated from `skins/mint/skin.jsonc` and checked by a
test (`LUMTUB_WRITE_THEMES=1 cargo test` writes it again). Other skins are
embedded at build time and converted on request (`Skins.theme`).

## Rules taken from ELY's component library

- **Themes are data.** A skin change calls `setTheme`; colours are named
  through classes (`bg-card`, `rounded-(--radius)`), so views recolour in
  place and nothing is rebuilt (tested: typed text survives a skin change).
- **A missing role is a test failure**, never a fallback colour: every skin's
  theme must hold every role in both appearances, with text at 4.5:1 or more.
- **Small component interfaces.** At most eight props; appearance only
  through `variant` and `size`; booleans only for states (`disabled`, `busy`).
- **Press targets.** Controls smaller than 40 points widen their target with
  `hitSlop` and keep their drawn size.
- **Hover only with a pointer**, through `hover:` classes; keyboard focus
  shows as a ring (`focus-visible:`).
- **Reduced motion.** `duration()` gives 0 and transitions turn off
  (`motion-reduce:`) while the system asks for less motion.
- **A gallery** (ctrl+shift+g) shows every component in each state, and
  `review/shots.test.tsx` takes its pictures in light and dark, Mint and
  another skin.

## Motion inventory

Durations come from `motion` in `src/ui/tokens.ts` (120, 200, 320 ms, the
Flutter app's) or the `duration-200` step; every transition is written
through `moving()` and every timed value through `duration()`, which give
none while the system or Settings asks for less motion.

| Where | What changes | Motion | Reduced motion |
| --- | --- | --- | --- |
| Buttons, rows, chips, tabs (`Button`, `Tap`, `Pressable`, `OnOff`, `Swatch`) | Hover, press, selected | Colour wash, `transition-colors` | Instant |
| Switch (`OnOff`) | On and off | Thumb slides, `transition-transform` | Instant |
| Pages | A page opens | The chosen page transition (fade, zoom, slide, Cupertino; `app/page-motion.ts`), 250–350 ms | None |
| Dialogs (`Modal`) | Open and close | `animation="fade"` | NSH's own fade |
| Video cards | Hover | Thumbnail grows, `transition-transform duration-200` | Instant |
| Seek bar | Hover, drag | Track thickens, thumb grows (`transition-all`) | Instant |
| Player bars, picture in picture, TV bars | Shown and hidden | Fade, `transition-opacity duration-200` | Instant |
| TV side menu, TV cards | Focus moves | Fill and scale, `duration-200` | Instant |
| Spinner | Work running | `animate-spin` | Still |
| Menus, popovers, selects | Open and close | none yet: see "Kept deviations" | — |
| Lists | Rows arrive | none: rows appear at once, as the Flutter app's | — |
| Play and pause, other glyphs | Glyph changes | none: swapped in place, as the Flutter app's | — |

## Icons

The Flutter app's Phosphor icon fonts (MIT, assets/fonts/phosphor), the
same glyphs by the same names: `tools/icons.py` writes `src/ui/icons.ts`
from lib/ui/app_icons.dart, and `Icon` draws a glyph tinted with a theme
role. No emoji as icons.

## Type

The Flutter app's fonts and their order, worked out on the Rust side
(`ext/lumtub-native/src/fonts.rs`) and put in the theme as `font-sans`,
`font-display` (headings, the logo) and `font-mono` (lengths, times):
Inter for Latin, Cyrillic and Greek, the bundled Noto Sans SC for Chinese,
the blank face for invisible characters, then the system's. In Japanese,
Korean and traditional Chinese the bundled face is left out, so the system
picks a face with that language's character forms: the app sets its
locale to the interface language (`setLocale`), which the platform's text
engine shapes with. A skin's own faces (skin.jsonc `text`) go first.
Numbers that change in place use tabular figures.

On Windows NSH draws text with DirectWrite, grayscale antialiased with the
monitor's ClearType gamma and contrast raised to Chromium's, so text looks
like other Windows programs' rather than Skia's.

## Words

Every string is the Flutter app's English, wrapped in `tr` (src/app/l10n.ts),
so the 82 translations in assets/l10n apply unchanged; only the file of the
language shown is read. A message from the Rust side is its English text
and its arguments (`trMessage`).

## Code style

TypeScript and TSX follow the Google TypeScript Style Guide
(https://google.github.io/styleguide/tsguide.html). Formatting is Google's
own `gts` Prettier settings (`.prettierrc.json`): single quotes, no spaces
inside braces, trailing commas, 80 columns. `gts`'s ESLint rules pass, with
`== null` allowed as the guide allows it.

## NSH rules

The rules of NSH's Coding Guides and Design Guides
(`.nsh-src/skills/nsh/references/coding-guides.md`,
`.nsh-src/skills/nsh-design-guides/references/design-guides.md`) that this
app keeps; the audit is in the project files
(`nsh-shell-audit/nsh-spec-audit.md`).

- **Features compose `ui`.** Pages and the shell import controls from
  `src/ui` (`Button`, `Pressable`, `Tap`, `TextInput`, `TextField`,
  `VideoSelect`, `VideoSlider`, `Picker`, `Choice`, `MenuItem`,
  `MenuSeparator`, `ChipMenu`, `Popover`, `ProgressBar`, `Modal`,
  `confirm`, `AlertDialog`), never from `nsh/base`, and give them a
  `look`, `variant` or `size`, never classes with colours or radii. Their
  `style` only places them (flex, width, margins).
- **Every `ui` control wraps its `nsh/base` element** (Button, Input,
  Select, Slider, Progress, Menu, ContextMenu, Popover, Dialog), so focus,
  keys, dismissal and screen readers come from NSH.
- **No colour literals outside the theme.** Every colour is a theme role:
  through a class (`bg-card`, `text-on-video`, `bg-learn/10`) or
  `tint(role, alpha)` (`src/ui/colors.ts`) in a computed style. Colours
  that stay the same under every skin (over the video, the learning pack's
  glass, the difficulty badges, Windows' close button) are fixed roles of
  every skin's theme (`skin_theme.rs` `FIXED_ROLES`, checked by
  `every_skin_has_every_role`). Colours that are data stay data: the
  subtitle and accent colours the user picks, a Super Chat's tier.
- **Scales, not numbers.** Spacing from `space`, text sizes from `type` and
  `display`, control heights from `control`, radii from the theme
  (`rounded-(--radius)`, `--radius-lg`, `--radius-thumbnail`); classes are
  Tailwind steps (`px-1.75`, `min-w-55`), not arbitrary `[..px]` values.
- **Focus ring on everything pressable** (`focus-visible:ring-2`), hover
  only as a wash, no leading-edge bar to mark a selection (the selected
  fill does), the default cursor on controls.
- **Components run once**: props and signals are read in bindings;
  timers and listeners a component starts stop in `cleanup`; lists of
  growing data are `List`, rows keyed by id.
- **Decisions the system needs at once are props** (`closeOnEscape`,
  `disabled`), confirmations of consequential acts are `AlertDialog`
  (`confirm`), forms use `TextField` with a visible label.
- **macOS's menu bar** carries the app's menus (`applicationMenu` in
  `src/shell/WindowBars.tsx`): the app menu with Settings, Hide and Quit,
  File, Edit, View, Play, Tools, Window and Help.
- **Rust** (`ext/lumtub-native`): one `#[native_module]` at the crate root,
  every export documented (it is the TypeScript declaration), the core's
  lints (`undocumented_unsafe_blocks`, `unwrap_used`, `redundant_clone`,
  `needless_for_each`), `// SAFETY:` on every `unsafe`, clippy clean on
  Linux, Windows, Android, iOS and macOS.

### Kept deviations

- **Icons are the Phosphor icon fonts** the Flutter app ships, not SVGs
  (see "Icons"): the same glyphs by the same names on every platform.
- **The window's chrome** (`src/shell/WindowBars.tsx`: title bar, menu
  bar, window buttons) is drawn from `nsh/base` (`MenuBar`'s parts,
  `TitleBar`, `Toolbar`) with the skin's `titlebar-*` and `menubar-*`
  roles: it is the skin's own control, shown once, not a feature's.
- **TV remote stops** (`src/shell/TvNav.tsx`, `src/features/tv-search.tsx`,
  `src/features/player-tv.tsx`) are views with `role="button"` and the
  app's own focus (`app/tv.ts`, docs/TV.md), as the remote moves focus by
  the app's rules rather than the platform's.
- **Motion beyond the Flutter app's** (menus growing from their trigger,
  a press scale, one sliding selection, rows arriving as a wave, glyph
  swaps) is not added yet: the motion inventory above says what moves.
- **Locks read through a poisoned lock** (`unwrap_or_else(|e|
  e.into_inner())`) in the ext crate, where RUST-STYLE.md says `expect`:
  NSH catches a panic in a native call instead of aborting, so an `expect`
  would turn one panic into a failure of every later call.
- **Quote and tier bars**: a wander pick's note and a Super Chat keep a
  bar at their start edge (`border-s-3`), as the Flutter app and YouTube
  draw them; it marks a quotation, not a selection.
