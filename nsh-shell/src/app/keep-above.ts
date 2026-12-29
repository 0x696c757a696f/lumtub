// Keeping the window above the others where a program cannot do it itself
// and NSH's window level has no effect: on KDE Plasma under Wayland a KWin
// script the Rust side runs (lib/kwin_keep_above.dart); on other Wayland
// desktops X11 compatibility mode, offered once per run
// (lib/app/app_controller.dart `_noteWaylandTop`).
import {Application} from 'nsh/desktop';
import {KeepAbove, X11Mode} from 'lumtub-native';
import {tr} from './l10n';
import {say} from './say';

let waylandNoted = false;

/** Turns X11 compatibility mode on and starts again with it. */
function switchToX11(): void {
  if (X11Mode.set(true)) Application.restart();
  else say(tr('Could not switch: {0}', tr('see the logs for details')));
}

/** Asks KWin to keep the window above the others, or to let it go; where
 * the desktop refuses to keep it on top, says so once, with the way out. */
export function keepAboveOnKde(on: boolean): void {
  if (KeepAbove.needed()) {
    void KeepAbove.set(on);
    return;
  }
  if (!on || waylandNoted || !X11Mode.topRefused()) return;
  waylandNoted = true;
  say(
    tr(
      "This Wayland desktop doesn't let apps keep a window on top. X11 compatibility mode allows it and needs a restart of Lumtub.",
    ),
    {label: tr('Switch and restart'), run: switchToX11},
  );
}
