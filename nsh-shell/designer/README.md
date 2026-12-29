# The skin designer

The page at [lumtub.app/skin-preview](https://lumtub.app/skin-preview/): a
skin's file on one side, Lumtub drawn in it on the other, for the people who
write skins ([skins/README.md](../../skins/README.md)). It is an NSH app of
its own, built for the web (`nsh package --target web`), and it draws a skin
with the app's code, not a copy of it.

## What is where

| Path | Holds |
| --- | --- |
| `native/` | The Rust side, crate `lumtub-designer`. `src/lib.rs` takes the app's skin files by path (`../ext/lumtub-native/src/skin_*.rs`, `crates/lumtub-settings/src/skin_tsx.rs`) and gives them small stand-ins (`accent.rs`, `fonts.rs`, `warm.rs`) for the parts of the app that do not build for a browser. |
| `native/src/skins.rs` | The one skin open, and all the page asks of it: `Skins` in TSX. |
| `native/src/design.rs`, `skin_edit.rs` | The Design panel's fields and how a change is written into the file. |
| `native/build.rs` | The built-in skins' ids and names for "Start from", from `skins/order.txt`. |
| `App.tsx`, `src/` | The page: `preview.tsx` and `tv.tsx` draw Lumtub's window, `panel.tsx` the fields, `ui.tsx` the page's own controls. |
| `host.js` | What only the browser page can do: pick a folder, save a file, read the address. |
| `package.sh` | Builds the site, with the built-in skins' folders beside it. |

The skin check (`Skins.warnings`) is the app's
`ext/lumtub-native/src/skin_check.rs`; the app has the same lines as
`Skins.warnings(id, dark)`.

## Rules it keeps

- Logic is in Rust: TSX draws rows and sends back what was chosen.
- The preview's parts are drawn here, over the app's surfaces, ornaments
  and theme tokens. The app's own components need the whole app (some sixty
  native modules) and are not used.
- One skin is open at a time. Its files are capped (64 files, 16 MiB each,
  64 MiB in all, the file itself 1 MiB), the drawing caches too (`skin.tsx`),
  and the check stops at 64 lines.
- Nothing is sent anywhere: a visitor's skin stays in the page. The built-in
  skins are read from `skins/` beside the page.
- A change from typing or dragging is written after a short rest, not on
  every event.

## Addresses

`?skin=<id>&device=desktop|tablet|mobile|tv&page=home|watch&side=dark`
opens the page on a built-in skin and a view.

## Building and checking

```sh
../fetch-nsh.sh --cli        # once: NSH at the pinned commit, with its CLI
./package.sh /tmp/designer   # the site
nsh check                    # types
nsh test App.test.tsx        # the page, headless
cd native && cargo test -- design:: skin_edit:: skin_check::
```

The tests inside the app's own files are the app's: they run in
`ext/lumtub-native`, where the parts they ask for exist.
