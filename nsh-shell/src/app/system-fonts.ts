// The fonts installed on the computer, listed in Settings for the app font
// and the subtitle font (`SystemFonts`, system_fonts.rs): read once, the
// first time a font row is drawn. Phones have none.
import {signal} from 'nsh';
import {SystemFonts} from 'lumtub-native';

/** The installed families, A to Z; empty until read, and on phones. */
export const installedFonts = signal<string[]>([]);
/** Whether they were read. */
export const fontsRead = signal(false);

let asked = false;

/** Reads the installed fonts, once. */
export function loadInstalledFonts(): void {
  if (asked) return;
  asked = true;
  SystemFonts.installed().then(
    names => {
      installedFonts.set(names);
      fontsRead.set(true);
    },
    () => {
      asked = false;
    },
  );
}
