# Code style

Each language follows Google's published guide for it, or the guide Google
points to for that language. This page says which guide applies, what is
checked by machine, and where Lumtub reads a guide in its own way. Rust has
its own page, [RUST-STYLE.md](RUST-STYLE.md). The rules in
[SECURE-CODING.md](SECURE-CODING.md) come first wherever they meet. What a change must
meet beyond style (performance, network, design, usability and more) is in
[REQUIREMENTS.md](REQUIREMENTS.md).

| Code | Guide | Checked by |
| --- | --- | --- |
| TypeScript and TSX (`nsh-shell/`) | [Google TypeScript Style Guide][ts] | `nsh check`; format as `nsh-shell/.prettierrc.json` |
| Rust (`crates/`, `native/lumtub_core`, `website/`) | [Google's Rust style guide][rust] | rustfmt, clippy ([RUST-STYLE.md](RUST-STYLE.md)) |
| Java (`nsh-shell/android/java`) | [Google Java Style Guide][java] | review |
| C (`android/packaging/python-launcher.c`) | [Google C++ Style Guide][cpp] | review; `.clang-format` |
| Python (yt-dlp runner, CI and packaging scripts) | [Google Python Style Guide][python] | Ruff with `ruff.toml` |
| Shell (`*.sh`, workflow steps) | [Google Shell Style Guide][shell] | ShellCheck, actionlint |
| JavaScript (`license-server/`, `docs/cards/`, `assets/botguard/`) | [Google JavaScript Style Guide][js] | ESLint with `.github/lint/eslint.config.mjs` |
| GitHub Actions workflows | the rules below, [SECURE-CODING.md](SECURE-CODING.md) | actionlint, zizmor |

[ts]: https://google.github.io/styleguide/tsguide.html
[rust]: https://google.github.io/styleguide/rustguide.html
[cpp]: https://google.github.io/styleguide/cppguide.html
[java]: https://google.github.io/styleguide/javaguide.html
[python]: https://google.github.io/styleguide/pyguide.html
[shell]: https://google.github.io/styleguide/shellguide.html
[js]: https://google.github.io/styleguide/jsguide.html

## Every language

- **English.** Names, comments, log lines, exception and `expect`
  messages are in English. Chinese may follow the English, such as an
  interface name in brackets (`Shuffles the home feed (换一批)`), but never
  stands alone. Text in other languages appears only as data: what a
  parser reads, test fixtures, licence texts as their authors wrote them,
  and the strings the interface shows (those live in `assets/l10n`).
- **Comments say what the code does not:** why, the limits, what outside
  data can do. Full sentences.
- **No author or tool lines** in code, commits or pull requests. Licence
  and copyright notices that a licence requires stay.
- **Line ends and paths.** Shell and Python files keep LF
  (`.gitattributes`). Code never assumes a case-insensitive file system,
  and paths shown to the user use the platform's separator.
- **Outside data never crashes the app.** Check its type and size before use
  (SECURE-CODING rule 13); a wrong value is skipped or reported, not cast
  blindly.
- **Performance is part of correctness.** Say the complexity of work that
  grows with outside data and keep it linear or `n log n`, or bound its
  input and say why (REQUIREMENTS.md section 7); nothing slow or blocking
  on the UI thread.

## TypeScript and TSX

The Google TypeScript Style Guide, formatted as `nsh-shell/.prettierrc.json`
says (single quotes, trailing commas, no spaces in braces). The Build
workflow runs `nsh check`, which type-checks the app.

- Values from outside (storage, files, the network) are `unknown` until
  checked; no `any`, and no cast on data from outside.
- Promises are awaited or marked: `void call()` says on purpose that nothing
  waits, and the promise still handles its own errors.
- The UI shows state and sends the user's actions; logic goes in the Rust
  core (SECURE-CODING rule 17).
- Timers, subscriptions and listeners are ended by their owner's `cleanup`.

## Java (Android)

The Google Java Style Guide.

- `PascalCase` classes, `camelCase` methods and fields, `UPPER_SNAKE_CASE`
  constants.
- Values from the system or from Rust are checked for `null` before use.
- Javadoc (`/** */`) on classes and on methods Rust calls.

## C

`android/packaging/python-launcher.c` follows Google's style with the
settings in `.clang-format`.

- Check every system call's result.
- Sizes and numbers from outside are clamped before they size a buffer or go
  into `int` arithmetic.
- New logic goes in the Rust core, not here (SECURE-CODING rule 17).

## Python

Google's Python style, checked by Ruff (`ruff.toml`) in Checks › Scripts:
pycodestyle, pyflakes, bugbear, import order, naming, newer syntax,
shadowed builtins, catch-all excepts, a set of security checks (`exec`,
`eval`, pickle, unsafe YAML, `shell=True`, weak hashes) and Ruff's own
rules. Files are formatted with `ruff format`.

Where Lumtub differs from Google's guide, on purpose:

- **100 columns, not 80**, the same as the Rust and Java code.
- **No docstring or annotation checks** (Ruff `D`, `ANN`) and no type
  checker yet: the Python is scripts and one runner, not a library.
  Functions others call still get a docstring.
- **`from module import name`** is allowed for standard library names;
  Ruff does not check Google's modules-only import rule.

- Scripts that read outside data (`.github/scripts`, the yt-dlp runner)
  check its type before use, like the app does.
- `subprocess.run` says `check=True` or `check=False`; a command is a list,
  never a shell string.
- Python that ships in the app (`crates/lumtub-extractor/src/python_runner.py`,
  `python/`) reads its settings from the runner, not from `os.environ`,
  which other threads may be changing.
- Scripts run with `python3 -I` in CI, so nothing in the working directory
  is imported by accident.
- `# noqa: CODE` only with a reason after it.

## Shell

Google's Shell style, checked by ShellCheck for `*.sh` files and by
actionlint (which runs ShellCheck) for every workflow step.

- Bash, starting with `set -euo pipefail`. Scripts that must go on to collect
  every log are the exception (`set -uo pipefail`).
- Quote every expansion. Where words are split on purpose, split them
  into an array with `read -ra` first; a `# shellcheck disable=` line
  says why.
- `rm -rf` on a variable path uses `"${dir:?}/…"`, so an empty variable
  can never remove `/`.
- Anything longer than a page, or with real logic, is Python instead.

## JavaScript

Google's JavaScript style, checked by ESLint (`@eslint/js` recommended
rules plus Google's: `const` by default, `let` when reassigned, never
`var`; one variable per declaration; braces except for a one-line `if`
with no `else` (Google 4.1.1); `===`, with `== null` allowed; no thrown
literals; no `eval`, `new Function` or changes to built-in prototypes).
ESLint's versions are locked in `.github/lint/package-lock.json`.

Google has frozen its JavaScript guide and points to its TypeScript guide.
The license server is small and runs as plain JavaScript on Cloudflare, so
it stays on the JavaScript guide; a rewrite would move it to TypeScript.

- Two-space indent, single quotes, semicolons, as the files already are.
  No formatter checks them yet.
- The license server checks every field of a request before use and
  never trusts a webhook without its signature.

## Workflows

- Every action is pinned by commit hash with its version in a comment;
  every download is pinned by checksum (`.github/pins.env` or the step).
- `persist-credentials: false` on checkout, the smallest `permissions`,
  and no `${{ }}` of outside data inside `run:` (zizmor checks these).
- Tools installed with pip use `--require-hashes --only-binary=:all:`;
  npm uses `npm ci --ignore-scripts` from a lockfile.

## Other files

Checked by review only:

- **PowerShell** (`nsh-shell/ci/*.ps1`, `windows/installer`):
  `$ErrorActionPreference = 'Stop'` except in the checks that collect
  logs, full cmdlet names rather than aliases.
- **Inno Setup** (`windows/installer/lumtub.iss`) and **CSS**
  (`website/style.css`): the style of the file.
- **GLSL shaders** (`assets/shaders`) come from their authors unchanged,
  with their licence headers.
- **Data** (JSON, JSONC, TSV, XML, plist): valid for its format, read by
  code that checks it (rule 13).
