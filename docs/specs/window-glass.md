# Window transparency

What 窗口透明 (Settings › Style › Window transparency) promises, and how
it keeps that promise. Code: `nsh-shell/src/app/glass.ts`,
`nsh-shell/ext/lumtub-native/src/glass.rs`, `glass_floor` in
`skin_theme.rs` beside it, `nsh-shell/ci/nsh-window-kept-transparent.patch`.
Tests: the `#[test]` in `glass.rs` and the window transparency tests in
`nsh-shell/App.test.tsx`. CI: the Windows pictures in
`.github/workflows/build.yml`.

## Promise

With it on, the **desktop** (on a phone or tablet, the wallpaper) shows
through the window, blurred where the system can blur, the way Windows
Vista and 7 showed it through their glass. It works with every skin and
both brightnesses; it is not a skin. Every word on the window stays as
readable as without it, at every setting.

It is not the skins' own glass look (the 玻璃 slider on some skins),
which only lets the skin's own background show through its bars, nor
the Liquid Glass of a glass skin's menus and phone bottom bar
([nsh-shell/DESIGN.md](../../nsh-shell/DESIGN.md), "Liquid Glass").

## Settings

All kept by `glass.ts`, shown on the Skins page under Window
transparency when `glassPossible`:

- `windowGlass` (off by default): on or off.
- `windowGlassClarity` (0.7): how much shows through, 0 to 1. 1 is the
  clearest the skin allows (see Floors), 0 is solid.
- `windowGlassWhole` (off): **Frame only** lets the desktop through the
  title bar, menu bar, top bar, side rail, tabs and status bar, the pages
  stay solid; **Whole window** lets it through the pages too.
- `windowGlassBlur` (on): ask the system to blur what lies behind.

## Platforms

| Platform | Through the window | Blur |
| --- | --- | --- |
| Windows 11 22H2+ | the window's `backdrop` | the system's backdrop |
| Windows 10 1803+ | a window made see-through | `SetWindowCompositionAttribute` acrylic accent frosted with the skin's page colour, from 90% at clarity 0 to 25% at clarity 1 |
| Windows older | same | the blur-behind accent |
| Linux | `transparent` window | none |
| macOS | `transparent` window | the window's `backdrop` |
| Android phones and tablets | `transparent` window | none |

With Transparency effects off on Windows (Settings › Personalisation ›
Colours) the system would draw its blur as a solid colour, so the glass stays
clear and unblurred instead.

Not TVs (no wallpaper behind apps) nor iOS. On Windows a window is made
see-through only as it opens, so without the backdrop a change takes effect
at the next start and the setting says so (`restart`). On Linux without a
compositor nothing shows through.

`Glass.apply` answers `{shown, blurred, restart, …}`; the setting shows what
was managed, never what was only asked.

## Readability

The app lays the skin's page colour over what the system lets through, at
an alpha (`glassAlpha` in `glass.ts`).

**Floor.** `glass_floor` is the clearest alpha, never below 0.3, at which the
skin's text and muted text keep 4.5:1 over each of a set of desktop colours:
greys every 15 steps and the six pure colours. Clarity 1 is that floor.

## Why the first try failed

PR #59 added see-through only to skins with a glass look, and laid the
skin's tint (about 70%) and a veil (about 70%) over the desktop: about
91% opaque, with the bars opaque too, so nothing of the desktop could be
seen. It was never checked on a real desktop.

## CI check

`nsh-shell/ci/windows-look.ps1`, run by the Windows job, starts the app with
window transparency on (clarity 1, no blur) over a magenta window: the first
start keeps the wish and the second shows it. It fails the job when the side
bar turns paler than the solid one, which means the frame was drawn thin over
a window that is not see-through. The blur itself needs checking on a real
machine.
