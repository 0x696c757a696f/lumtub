# Security

## Reporting a problem

Please report a security problem privately, through **Security › Report a
vulnerability** on GitHub, rather than in a public issue.

## Checking a download

Every package on the Releases page comes with two independent proofs.

- **The update signature** (`<package>.sig`): Ed448 (RFC 8032), ML-DSA-65
  (FIPS 204) and SLH-DSA-SHAKE-256s (FIPS 205) over the file's name and
  SHA-256. Lumtub installs an update only when all three hold. The three
  rest on unrelated problems (an elliptic curve, a structured lattice and a
  hash function), so a forged package needs all three broken. Ed448 replaced
  Ed25519 after the December 2026 NSA/CISA advisory against 256-bit curves.
  From 0.2.80 on this is the only signature, published as `.sig`; a
  `<package>.sig3` beside it is the same file, for 0.2.79, which reads only
  that name. Up to 0.2.79 the `.sig` held Ed25519 and ML-DSA-65 and a
  `.sig2` added SLH-DSA; versions that read those (0.2.76 and older) install
  0.2.80 by hand once. Block lists, packs, stream settings and the trust
  policy are signed the same way.
- **Build provenance**: a Sigstore-signed statement that the file was built by
  this repository's `Build` workflow from a given commit. Check it with the
  GitHub CLI:

  ```
  gh attestation verify Lumtub_0.2.50-abc1234_windows-x64-setup.exe --repo 0x696c757a696f/lumtub
  ```

Each release also lists its software bill of materials
(`Lumtub_<version>_sbom.cdx.json`, CycloneDX): NSH at the commit it is built
from, every Rust crate by version and checksum, the TypeScript packages of
`nsh.lock` and the Linux libmpv build.

## What the app does to stay safe

- **Updates** install only when all three signatures hold, only for a newer version,
  and only for the package of the running architecture. On Windows the
  installer is checked once more through a handle that keeps the file from
  changing until it has started.
- **Connections** use rustls with the X25519MLKEM768 post-quantum hybrid key
  exchange first, then P-384, with X25519 and P-256 offered last (256-bit
  curves alone are a last resort since the December 2026 NSA/CISA
  advisory); yt-dlp's OpenSSL uses the same order. A TLS 1.3 server still
  picks by its own preference: YouTube, googlevideo and Cloudflare agree on
  the hybrid, while a server without it (api.github.com) or with it turned
  off usually picks X25519 over P-384.
  TLS 1.2 and 1.3 only. Certificates are checked against
  Mozilla's root list by default (Google's, or the system's store, can be
  chosen in Settings), so a root certificate added to the system, as an
  interception tool or a state-mandated root would be, is not trusted. A
  failed check is never retried with a looser one.
- **YouTube and Google hosts** (youtube.com, youtu.be, googlevideo.com,
  ytimg.com, ggpht.com, googleapis.com, googleusercontent.com, gstatic.com,
  google.com and their subdomains) are reached only through a chain that holds
  one of Google's own keys: the "google" key pins Chromium ships, refreshed
  with the lockfiles (`crates/lumtub-net/roots/update-pins.sh`). A key is
  matched anywhere in the verified chain, so Google's backup key and
  cross-signed roots count, and a certificate a server merely sends along does
  not. The pins stop being enforced a year after Chromium last changed them,
  so an app left without updates falls back to its root list instead of
  losing YouTube. With the system's store chosen there is no pinning, for
  networks that inspect HTTPS on purpose.
- **Restricted CA trust** (off by default) refuses any chain with a
  certificate authority of chosen jurisdictions anywhere in it, root,
  intermediate or cross-signed copy, judged by the country in each
  authority's subject and by the keys of those countries' roots in Mozilla's
  and Chrome's lists. The groups follow censorship and known HTTPS
  interception, not any authority's own record. yt-dlp's own HTTPS applies
  the same pins, restrictions and distrust through Lumtub's plugin.
- **Certificate Transparency**: with Mozilla's or Google's list, a site's
  certificate must carry signed certificate timestamps (RFC 6962, embedded in
  the certificate) that verify, from logs in Chrome's log list, under
  Chrome's policy: two for a certificate valid 180 days or less, three
  beyond, from at least two log operators, at least one from a log still
  usable. A certificate forged with a trusted authority's key but never
  logged is refused. The log list is refreshed with the lockfiles
  (`crates/lumtub-net/roots/update-ct-logs.sh`) and by the trust policy; a
  list more than 70 days old is no longer enforced, as in Chrome. Not with
  the system's store, whose private roots are never logged.
- **The trust policy** (`lumtub-trust-policy.json` on the `trust-policy`
  release, built weekly by `.github/workflows/trust-policy.yml`) is signed
  like an update package (Ed448, ML-DSA-65 and SLH-DSA-SHAKE-256s) and
  taken only when all three signatures hold and it is newer than the one in force, so an old policy
  served again changes nothing. It can add Google keys to the pins and keep
  them enforced past the built-in date (at most two years ahead, while the
  policy has not expired), distrust keys on every list, the system's store
  included, and bring a newer log list. It cannot trust anything new.
- **Media controls pictures**: the playing video's picture for the system's
  media controls is fetched by the app with the checks above and handed to
  the system as a file, not as an address the system's HTTPS would fetch.
- **Sign-ins** are sealed with AES-256-GCM under a key the system keeps: a TPM
  key with DPAPI on Windows, the keychain on macOS, the Secret Service keyring
  on Linux. In memory they stay in locked pages that are wiped after use.
- **yt-dlp** runs with `--ignore-config --no-plugin-dirs`: no yt-dlp
  configuration file or plugin left on the computer changes what it does.
- **Windows**: Control Flow Guard in the app and the core; DLLs load only from
  Lumtub's folder and System32, never from the current folder or `PATH`.
  The shader cache's stand-in compiler (`shader-cache\d3dcompiler_47.dll`)
  is loaded by its full path and loads the system's compiler from System32
  by its full path; a kept shader is used only when its SHA-256 matches.
- **Android**: the browser sign-in for cookies (`WebSignInActivity`) opens
  only https pages of google.com, youtube.com and gstatic.com and their
  subdomains, with no file or content access. It drops the `; wv` that marks
  a WebView from its user agent, because Google turns such pages away from
  sign-in; the page is the same one a phone's own browser gets, shown for
  the sign-in only and wiped afterwards.
- **Linux**: stack protection, fortified libc calls and read-only relocations.
- **Dependencies**: GitHub Actions are pinned by commit; new versions of
  dependencies wait a week before they are taken; `cargo deny` checks the
  Rust core's advisories and sources; the parsers of outside data are fuzzed
  every night.

## For contributors

The rules code and workflows follow are in [SECURE-CODING.md](SECURE-CODING.md);
the Security job of Checks enforces the ones a machine can check.

## For maintainers: the "release" environment

The signing keys belong in a GitHub environment that only `main` and release
tags may use, so a workflow on any other branch, or a compromised dependency
in a pull request build, cannot read them. The workflows already ask for the
environment; until the keys are moved, the repository-level secrets keep
working as before.

1. **Settings › Environments › New environment**, name it `release`.
2. Under **Deployment branches and tags**, choose **Selected branches and
   tags** and add the branch rule `main` and the tag rule `v*`.
3. Optionally, under **Required reviewers**, add yourself: every main build and
   release then waits for your approval before it can sign.
4. Under **Environment secrets**, add these with the same values as the
   repository secrets of the same names:
   `LUMTUB_UPDATE_KEY`, `LUMTUB_UPDATE_SLH_KEY`, `LUMTUB_ANDROID_KEYSTORE`,
   `LUMTUB_ANDROID_KEYSTORE_PASSWORD`, `LUMTUB_ANDROID_HYBRID_CLASSICAL_KEY`,
   `LUMTUB_ANDROID_HYBRID_CLASSICAL_CERT`, `LUMTUB_ANDROID_HYBRID_PQC_KEY`,
   `LUMTUB_ANDROID_HYBRID_PQC_CERT`, and, if set, `APPLE_CERTIFICATE_P12`,
   `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_TEAM_ID`,
   `APPLE_APP_PASSWORD`.
5. Delete those secrets under **Settings › Secrets and variables › Actions ›
   Repository secrets**.
6. Run **Build** on `main` once and check the Android APKs are signed with the
   release key (the job prints a warning when it falls back to the debug key).
