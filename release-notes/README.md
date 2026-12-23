# Release notes

One file per version, `<version>.md`, in English. The release job publishes
it as the text of the GitHub Release and adds [_which-file.md](_which-file.md)
under it; the iPhone source for SideStore and AltStore shows the same text.
How a release is made: [docs/RELEASING.md](../docs/RELEASING.md).

## Shape

```markdown
One or two sentences: what this version is about, for someone deciding
whether to update.

> **Before you update:** only when the user has to do something
> (sign in again, a setting that moved, a system no longer supported).

## New
- **Short name of the thing.** What you can do now, and where to find it.

## Improved
- **What got better.** What you will notice.

## Fixed
- **What was wrong, in the user's words.** What happens now. Name the
  system when it is only one (Windows, Android).

## Under the hood
- Changes users don't see but may ask about: a newer libmpv or yt-dlp,
  build and signing changes.
```

Leave out a heading that has nothing under it. A version with one or two
fixes needs no opening sentences.

## Wording

- Write for the person using the app, not the one who made the change:
  say what they see, not which function changed. No pull request numbers,
  file names or internal names.
- Lead each line with a bold phrase a reader can scan, then one or two
  sentences. One change per line.
- Order by how many people it touches: crashes and playback first.
- Say the system when a change is for one of them, and the menu path when
  there is a setting (Settings › Playback › …).
- A fix for a security problem names the versions it affects
  ([docs/REQUIREMENTS.md](../docs/REQUIREMENTS.md), section 4).
- Changes with nothing for users (tests, CI, refactoring) are left out, or
  go in one line under "Under the hood".
- Plain words, present tense, no exclamation marks. Don't promise what the
  next version will do.

## The footer

`_which-file.md` is the same for every release: which file is for which
device. The release job turns each file name in backticks into a link to
that release's own copy, and puts the package managers that list Lumtub
where the `<!-- package managers -->` line is. A new package gets a row
there, in the README's "Get it" table and on the website.
