# App icons

`make_icons.py` draws the three icons in code and writes them as `lumtub-classic.svg`, `lumtub-tabor.svg` and `lumtub-gold.svg`. Change the drawing there, not in the SVGs, then run

    python3 packaging/icon/make_icons.py --export

to render every file below with Chromium (Playwright for Node and Pillow are needed).

- **Classic** (default): mint tile with a dark play button.
- **Light of Tabor**: the mandorla of Transfiguration icons, darker toward the centre, with three rays from the play button.
- **Gold ground**: the gold ground of Byzantine icons with a lapis nimbus and a gold play button.

Classic is the program's own icon everywhere. The other two are chosen under Settings › Appearance › App icon (`app_icon.rs`).

NSH makes each program's own icon from `platform/` (`nsh-shell/nsh.json`); the pictures for Android's other launcher entries and its TV banners are in `nsh-shell/android/res`.

| Platform | Classic | Light of Tabor / Gold ground |
| --- | --- | --- |
| Windows | `platform/windows.ico` | `platform/windows-tabor.ico`, `windows-gold.ico`, set on the window and tray at run time |
| Linux | `platform/linux.png`, `packaging/aur/lumtub.png` | `platform/linux-tabor.png`, `linux-gold.png` |
| macOS | `platform/macos.png` (824/1024 body with a soft shadow) | `assets/app_icons/tabor-mac.png`, `gold-mac.png`, set as the Dock icon at run time |
| iOS | `platform/ios.png` (square, no alpha) | – |
| Android | `platform/android.png`, `drawable-xhdpi/banner.png` | `mipmap-xxxhdpi/ic_launcher_tabor.png`, `ic_launcher_gold.png`, `banner_tabor.png`, `banner_gold.png` (launcher aliases `.TaborIcon`, `.GoldIcon`) |
| Settings preview | `assets/app_icons/classic.png` | `tabor.png`, `gold.png` (128 px) |
| Website, cards | `website/public/icon.png`, `favicon.png`, `docs/cards/icon.png` | – |

The Android alias `.SunlightIcon` is left over from an earlier optional icon. It now shows the classic icon and is turned off at start, so installs that had it chosen keep a launcher entry through the update.
