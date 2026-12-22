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
