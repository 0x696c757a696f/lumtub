// Keeping the window above the others on KDE Plasma under Wayland, where a
// program cannot do it itself and NSH's window level has no effect
// (lib/kwin_keep_above.dart): a KWin script the Rust side runs.
import {KeepAbove} from 'lumtub-native';

/** Asks KWin to keep the window above the others, or to let it go; nothing elsewhere. */
export function keepAboveOnKde(on: boolean): void {
  if (KeepAbove.needed()) void KeepAbove.set(on);
}
