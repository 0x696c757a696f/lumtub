# Working on Lumtub

Read the rule documents before writing code, and meet them while writing it,
not in a later audit. A change that breaks one of them is not finished.

| Document | Covers |
| --- | --- |
| [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md) | what every change must meet (performance, network, design, usability) |
| [docs/PERFORMANCE.md](docs/PERFORMANCE.md) | time and memory budgets, time complexity, work off the UI thread |
| [docs/SECURE-CODING.md](docs/SECURE-CODING.md), [docs/SECURITY.md](docs/SECURITY.md) | input handling, secrets, logging, supply chain |
| [docs/CODE-STYLE.md](docs/CODE-STYLE.md), [docs/RUST-STYLE.md](docs/RUST-STYLE.md) | the style guide of each language |
| [skins/README.md](skins/README.md) | skins: the format, sizes, contrast, glass and glows, and the checks before one ships |
| [docs/ACCESSIBILITY.md](docs/ACCESSIBILITY.md), [docs/TV.md](docs/TV.md) | screen readers, touch targets, remote control |
| [docs/CI.md](docs/CI.md), [docs/RELEASING.md](docs/RELEASING.md) | workflows and releases |
| [nsh-shell/DESIGN.md](nsh-shell/DESIGN.md) | the interface, NSH and its patches, formal releases |

## Architecture

One code base for Android, Android TV, iOS, Windows, macOS and Linux, built
from three layers:

| Layer | Where | Does |
| --- | --- | --- |
| UI | `nsh-shell/App.tsx`, `nsh-shell/src` (TSX on NSH) | shows state and sends the user's actions, nothing else |
| Native bridge | `nsh-shell/ext/lumtub-native` | NSH modules and native components, including the libmpv player view |
| Rust crates | `crates/` | every piece of logic, split by function |

The Rust code is split into crates by function, each with its own tests:
extraction (YouTube, yt-dlp), player (libmpv and the platform video
output), database, subtitles and translation, learning (dictionary,
review, FSRS), downloads and cache, settings and sync, and the platform
layer. `native/lumtub_core` holds the command line tools of the workflows
and the library that checks yt-dlp's challenge solver; it has no logic of its
own.

- Reuse the working Rust code; move it into the crates, don't rewrite it.
- New logic goes into the crate of its function, never into TSX, Java,
  Swift or the facade.
- A crate depends only on the crates below it, never on the UI or on NSH,
  so it can be tested alone.
- The Flutter app before this one, up to 0.2.96, is on the branch `legacy`.
  It is the reference for behaviour and look (paths such as `lib/…` in
  comments are there); nothing new is made for it, and no Dart comes to
  `main`.

Before each change:

- Know the cost of each loop: nothing quadratic over a list that can grow,
  no full rescan on every event, a cap on every queue and cache.
- Keep blocking work (files, network, processes) off the UI thread.
- Put logic in Rust; the UI layer only shows it.
- Never log tokens, cookies, signed stream addresses or local user paths.
- Match the last Flutter app's behaviour and look on phone, tablet, desktop and
  TV, checked by screenshots side by side.
- Run the checks of the code you touched before pushing (tests, lints,
  type check), and add a test for what you changed.

## Resources

Every change is weighed against six resources. The numbers are in
[docs/PERFORMANCE.md](docs/PERFORMANCE.md) (section 2, the budget table)
and [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md) (sections 3, 6, 17 and
22). A new request, process, timer, queue or cache joins a row of that
table or adds its own; nothing is unbounded.

| Resource | Rule |
| --- | --- |
| CPU | Work only for what is on screen: lazy lists, one commit per loaded page. Nothing polls or animates while hidden, minimised, in the tray or under another page, and no timer wakes an idle app. Anything longer than a few milliseconds runs in Rust off the UI thread. |
| GPU | One pending frame per video output, the newest wins. A paused video renders no frames and a hidden window renders nothing. Large still areas are drawn once and kept; no blur or opacity layer over a large area. Pictures are decoded at the size they are drawn. Decorations are left out in Low resource mode. |
| Memory | Every cache and queue has a cap and says what leaves first. Caches shrink when the window hides and on low-memory devices. Large data is mapped or streamed, not held whole. The player's cache follows the device class. |
| Network | Time limits and a size cap on every reply, bounded retries with back-off and jitter, one request at a time per action, a cool-down after 429 and bot checks. Leaving a screen cancels its requests. No prefetch on battery, on a metered network, while a video plays or in Low resource mode. The user's proxy, DNS and certificate settings hold on every path. |
| Disk | Files are written atomically and saves are debounced, never one write per event. Every cache on disk has a size and age cap, the oldest out first. Stream addresses are never stored. Logs are capped. |
| Battery and heat | Hardware decoding first. On battery, power saving or Low resource mode: no prefetch, no background jobs, fewer animations. Periodic work runs only for what the user turned on, at a slow interval. |

A change made for speed, memory or power shows numbers from before and
after on the same device and steps (docs/PERFORMANCE.md, "Measure before
and after"). A change that grows a package by more than 1 MiB says why.

Commits, pull requests and code carry no AI attribution of any kind, and
pull request titles, descriptions and commit messages are in English.
