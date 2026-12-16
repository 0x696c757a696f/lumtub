# Lumtub on NSH: design

The test shell draws every control through its own `ui` layer (`src/ui`),
as NSH's design guide asks; pages compose it and never style `nsh/base`
elements themselves. It looks like the Flutter app's default skin, Mint, and
takes any other skin while it runs.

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

| Where | What moves | Duration |
| --- | --- | --- |
| Buttons, rows | Background colour on hover and press | `transition-colors` (NSH default), none with reduced motion |
| Spinner | Ring turning | `animate-spin`, still with reduced motion |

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
