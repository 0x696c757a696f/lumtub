// The tray icon the window hides to (lib/windows_shell.dart `setTray`,
// windows/runner/windows_shell.cpp): the close button and minimizing hide
// the window there when the settings say, playback going on; a click on
// the icon brings it back, and its menu plays, pauses, skips or exits.
import {effect, signal} from 'nsh';
import {Application, Tray, type WindowRef} from 'nsh/desktop';
import {setBellVisible} from './account';
import {tr} from './l10n';
import {closeToTray, minimizeToTray} from './preferences';
import {appIconImage} from './app-icon';
import {actionOf} from './shortcuts';

/** The window was hidden to the tray once; the icon stays while either
 * setting is on. */
const hidden = signal(false);

/** Hides [win] to the tray as the settings ask, and keeps the icon. */
export function useTray(win: WindowRef): void {
  const hide = () => {
    hidden.set(true);
    setBellVisible(false);
    win.hide();
  };
  effect(() => win.set({closeOnPress: !closeToTray()}));
  win.on('closePress', () => {
    if (closeToTray()) hide();
  });
  win.on('modeChange', e => {
    if (e.minimized && minimizeToTray()) hide();
    else setBellVisible(!e.minimized);
  });
  const show = () => {
    setBellVisible(true);
    win.show();
    win.focus();
  };
  effect(() => {
    if (!hidden() || !(closeToTray() || minimizeToTray()))
      return Tray.set(null);
    Tray.set({
      icon: appIconImage(),
      tooltip: 'Lumtub',
      onClick: show,
      menu: [
        {label: tr('Show window'), onSelect: show},
        {label: tr('Play/Pause'), onSelect: () => actionOf('playPause')?.()},
        {label: tr('Next'), onSelect: () => actionOf('next')?.()},
        {type: 'separator'},
        {label: tr('Exit'), onSelect: () => Application.quit()},
      ],
    });
  });
}
