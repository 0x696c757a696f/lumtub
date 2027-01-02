# Releasing Lumtub

Every push to `main` whose packages pass their tests is published as a test
build: a prerelease with the tag `v<version>-<tree>-nsh`. Once a version is out as a
formal release, pushes make no more of them until the version goes up.

A formal release is started by hand (GitHub › Actions › **Build** › **Run
workflow** on `main`), in the steps of
[nsh-shell/DESIGN.md](../nsh-shell/DESIGN.md), "Making the formal release":

- **Version.** `version` and `build` in `nsh-shell/nsh.json`, raised in a pull request together: `build` is the version's number (0.3.5 is 305), and Checks fails when it is not.
- **Notes.** `release-notes/<version>.md`; how to write one is in [release-notes/README.md](../release-notes/README.md).
- **Build.** Run Build with `formal`. Nothing is published.
- **Publish.** Once every job of that run passed, run Build again with `packages_run` set to its id. It tags `v<version>-<tree>` and publishes the release with every installer, signed.
- **A failed release** leaves its tag behind. Delete the tag on GitHub (Tags › the tag › Delete) before publishing the same version again.
