// The tray icon the window hides to (lib/windows_shell.dart `setTray`,
// windows/runner/windows_shell.cpp): the close button and minimizing hide
// the window there when the settings say, playback going on; a click on
// the icon brings it back, and its menu plays, pauses, skips or exits. On
// the Mac it is the menu bar icon (macos/Runner/MacShell.swift
// `setStatusItem`): there while either setting is on, a template drawn in
// the menu bar's colour, and a click on the Dock icon brings the window
// back too.
import {effect, platform, signal} from 'nsh';
import {Application, Tray, type WindowRef} from 'nsh/desktop';
import {KeepAbove, Playback} from 'lumtub-native';
import {setBellVisible} from './account';
import {tr} from './l10n';
import {closeToTray, minimizeToTray} from './preferences';
import {appIconImage} from './app-icon';
import {actionOf} from './shortcuts';
import {quit, syncing} from './sync';
import {installsOnQuit} from './updates';
import macIcon from './icons/tray-mac.svg';

const MAC = platform.os === 'macos';

/** The window is in the tray now. */
export const inTray = signal(false);

/** Brings [win] forward, also out of the tray. */
export function raise(win: WindowRef): void {
  inTray.set(false);
  setBellVisible(true);
  win.show();
  win.focus();
}

/** Hides [win] to the tray as the settings ask, and keeps the icon. */
export function useTray(win: WindowRef): void {
  // Where no tray shows icons (GNOME), the window stays minimised instead.
  const hide = async (minimized: boolean) => {
    setBellVisible(false);
    if (!(await KeepAbove.trayRuns())) {
      if (!minimized) win.minimize();
      return;
    }
    inTray.set(true);
    win.hide();
  };
  const waits = () => syncing() || installsOnQuit();
  effect(() => win.set({closeOnPress: !closeToTray() && !waits()}));
  win.on('closePress', () => {
    if (closeToTray()) void hide(false);
    // The red button quits on the Mac too, not only closes the window.
    else if (MAC || waits()) void quit(win);
    else Playback.hush();
  });
  win.on('modeChange', e => {
    if (e.minimized && minimizeToTray()) void hide(true);
    else setBellVisible(!e.minimized);
  });
  // KDE under Wayland tells no program it was minimised; a KWin script does.
  if (KeepAbove.needed()) {
    effect(() => void KeepAbove.watchMinimize(minimizeToTray()));
    void (async () => {
      while (await KeepAbove.minimized())
        if (minimizeToTray() && !inTray()) await hide(true);
    })();
  }
  const show = () => raise(win);
  // The Dock icon on the Mac; a second launch on Windows and Linux
  // (`singleInstance`, windows/runner/main.cpp) brings the window back too.
  Application.on('reopen', show);
  if (!MAC) Application.on('secondInstance', show);
  effect(() => {
    if (!(closeToTray() || minimizeToTray())) return Tray.set(null);
    Tray.set({
      icon: MAC ? macIcon : appIconImage(),
      tooltip: 'Lumtub',
      onClick: show,
      menu: [
        {label: tr('Show window'), onSelect: show},
        {label: tr('Play/Pause'), onSelect: () => actionOf('playPause')?.()},
        {label: tr('Next'), onSelect: () => actionOf('next')?.()},
        {type: 'separator'},
        {label: tr('Exit'), onSelect: () => void quit(win)},
      ],
    });
  });
}
