# Accessibility

Lumtub aims at WCAG 2.2 AA on every platform it ships on (Windows, macOS,
Linux, Android, Android TV, iOS), with the platform guides on top. NSH
hands the labels, roles and states the app gives its elements to each
system's assistive tools (Narrator, NVDA, JAWS, VoiceOver, Switch Control,
TalkBack, Switch Access, Voice Access, Orca). What the app labels is what
those tools get.

## What is in place

| Need | How |
| --- | --- |
| Screen readers | Video cards and rows are one stop each (`src/ui/VideoBadges.tsx` `spokenFacts`): title, live/upcoming, members only, channel, views, age, length, how much was watched, why it is recommended. Page and section titles are headers. Errors and states are alerts or statuses; changes such as a line explanation are live regions. |
| Player controls | Bars do not hide while a screen reader runs (`screenReaderEnabled`), or ever when 播放控件显示时间 is set to Never hide. The play button is named by what a press does now. |
| Subtitles | Size, font, colour, opacity, outline, background, bold and position. Read subtitles aloud makes the screen reader say each new line (`announce`); subtitles drawn by libmpv are pixels it cannot read otherwise. |
| Audio description | Described sound tracks (yt-dlp `language` `xx-desc`) are listed in the audio track menu as “(audio description)”. The Audio description setting, or Android 13's system setting, plays them first when a video has one, in the same yt-dlp call. |
| Keyboard and remote | Every control is reachable; Tab walks the top bar, the rail and the page each as a group. Shortcuts can be rebound. Opening a video from a card and coming back gives the card the focus again. The focus ring keeps 3:1 against the page in every palette and skin. |
| Text size | 80–200 % in Appearance, on top of the system's size (`fontScale`). Layouts that switch at a width switch sooner with larger text (`textGrowth`). |
| Contrast | A test in `skin_theme.rs` (`every_skin_converts_with_readable_text_and_fields`) checks every built-in skin, light and dark. Text 4.5:1, icons and focus 3:1. A High Contrast skin. The system's Reduce Transparency turns Liquid Glass off. |
| Motion | Windows' “Show animations”, the platform's reduce-motion setting, or Appearance › Motion turn animations off everywhere (`motionReduced`). |
| Colour | Live, members-only, chosen items and errors say so in words or shape too, never by colour alone. |

## Rules for new code

1. Controls come from `src/ui` (`Pressable`, `Tap`, `Button`), which give a
   role, a name and keyboard focus. A control drawn by hand gets `accessible`,
   `role` and `accessibilityLabel`.
2. Every icon-only button has a `label`; it is its tooltip and spoken name. A
   button that toggles is named by what a press does now.
3. A list item that shows several pieces of text is one stop, with one
   `accessibilityLabel` holding the sentence the eye reads.
4. Something that appears without the user moving to it (an error, a result,
   a state change) is a live region (`accessibilityLiveRegion`, an `alert` or
   `status` role) or goes through `announce`. Never announce playback time
   every second.
5. No fixed heights or widths for text: size from `fontScale` or
   `textGrowth`. Check pages at text ×2 on phone, tablet, TV, small window and
   full HD sizes.
6. Text colours come from the theme (`foreground`, `muted-foreground`), not the accent, unless the contrast test covers the
   pair.
7. Animations take their length from `duration` (`src/ui/tokens.ts`).
8. New strings go through `tr` and into every `assets/l10n` file.

Keep accessibility cheap: no work only for it beyond joining a few strings.

## Before a release: manual checks

Automated tests cannot hear a screen reader. Check these by hand on real
devices when the player, cards or settings change:

| Platform / tool | Text size | Focus | Announcements | Subtitles aloud | Playback |
| --- | --- | --- | --- | --- | --- |
| Windows · Narrator | | | | | |
| Windows · NVDA | | | | | |
| Windows · JAWS | | | | | |
| macOS · VoiceOver | | | | | |
| Linux · Orca | | | | | |
| Android · TalkBack | | | | | |
| iOS · VoiceOver | | | | | |
| Android TV · TalkBack | | | | | |
| Android TV · remote only | | | | | |

Known limits: there is no tvOS build.
