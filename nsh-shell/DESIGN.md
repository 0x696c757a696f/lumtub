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
| Spinner | Indeterminate bar | Platform progress bar |

## Icons

Lucide (ISC), drawn as SVG data URIs and tinted with theme roles
(`src/ui/icons.ts`). No text characters or emoji as icons.
