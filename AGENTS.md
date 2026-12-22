# Working on Lumtub

Read the rule documents before writing code, and meet them while writing it,
not in a later audit. A change that breaks one of them is not finished.

| Document | Covers |
| --- | --- |
| [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md) | what every change must meet (performance, network, design, usability) |
| [docs/PERFORMANCE.md](docs/PERFORMANCE.md) | time and memory budgets, time complexity, work off the UI thread |
| [docs/SECURE-CODING.md](docs/SECURE-CODING.md), [docs/SECURITY.md](docs/SECURITY.md) | input handling, secrets, logging, supply chain |
| [docs/CODE-STYLE.md](docs/CODE-STYLE.md), [docs/RUST-STYLE.md](docs/RUST-STYLE.md) | the style guide of each language |
| [docs/ACCESSIBILITY.md](docs/ACCESSIBILITY.md), [docs/TV.md](docs/TV.md) | screen readers, touch targets, remote control |
| [docs/CI.md](docs/CI.md), [docs/RELEASING.md](docs/RELEASING.md) | workflows and releases |
| [nsh-shell/DESIGN.md](nsh-shell/DESIGN.md) | the NSH version (branch `nsh-shell`) |

## Architecture

Lumtub is moving off Flutter. The goal is one code base for Android,
Android TV, iOS, Windows, macOS and Linux, built from three layers:

| Layer | Where | Does |
| --- | --- | --- |
| UI | `nsh-shell/App.tsx`, `nsh-shell/src` (TSX on NSH) | shows state and sends the user's actions, nothing else |
| Native bridge | `nsh-shell/ext/lumtub-native` | NSH modules and native components, including the libmpv player view |
| Rust crates | `crates/` | every piece of logic, split by function |

The Rust code is split into crates by function, each with its own tests:
extraction (YouTube, yt-dlp), player (libmpv and the platform video
output), database, subtitles and translation, learning (dictionary,
review, FSRS), downloads and cache, settings and sync, and the platform
layer. `native/lumtub_core` stays as the facade the Flutter app calls
until the Flutter app is retired; it holds no logic of its own.

- Reuse the working Rust code; move it into the crates, don't rewrite it.
- New logic goes into the crate of its function, never into TSX, Java,
  Swift or the facade.
- A crate depends only on the crates below it, never on the UI or on NSH,
  so it can be tested alone.
- Flutter (`lib/`) is the reference for behaviour and look until every
  platform has the NSH version.

Before each change:

- Know the cost of each loop: nothing quadratic over a list that can grow,
  no full rescan on every event, a cap on every queue and cache.
- Keep blocking work (files, network, processes) off the UI thread.
- Put logic in Rust; the UI layer only shows it.
- Never log tokens, cookies, signed stream addresses or local user paths.
- Match the Flutter app's behaviour and look on phone, tablet, desktop and
  TV, checked by screenshots side by side.
- Run the checks of the code you touched before pushing (tests, lints,
  type check), and add a test for what you changed.

Commits, pull requests and code carry no AI attribution of any kind, and
pull request titles, descriptions and commit messages are in English.
