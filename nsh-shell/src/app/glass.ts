// 窗口透明 (docs/specs/window-glass.md): the desktop seen through the
// window, kept as the Flutter app keeps it (`windowGlass`,
// `windowGlassClarity`, `windowGlassWhole`, `windowGlassBlur`).
import {effect, signal, Storage, token, untracked} from 'nsh';
import {currentWindow} from 'nsh/desktop';
import {Glass, type GlassState} from 'lumtub-native';

export const glassOn = signal(false);
/** 0 (as solid as without) to 1 (as clear as words stay readable). */
export const glassClarity = signal(0.7);
/** The pages are see-through too, not only the frame round them. */
export const glassWhole = signal(false);
export const glassBlur = signal(true);
/** What the system managed. */
export const glassState = signal<GlassState>({
  shown: false,
  blurred: false,
  system: 'none',
  restart: false,
  transparent: false,
  clear: false,
});

const KEY = 'glass';
/** Read by NSH's Windows runner before it makes the window
 * (ci/nsh-window-kept-transparent.patch): "1" opens it see-through. */
const OPEN_CLEAR_KEY = 'nsh.window:main:transparent';

interface Kept {
  on?: boolean;
  clarity?: number;
  whole?: boolean;
  blur?: boolean;
}

/** How much of the skin's colour the see-through parts keep: 1 without
 * glass, down to the skin's `glass-floor` at full clarity. */
export function glassAlpha(): number {
  if (!glassOn() || !glassState().shown) return 1;
  const floor = token('glass-floor');
  return 1 - glassClarity() * (1 - floor);
}

/** The page colour at [alpha], as `#rrggbbaa`. */
export function pageAt(alpha: number): string {
  return `${token('background').slice(0, 7)}${Math.round(alpha * 255)
    .toString(16)
    .padStart(2, '0')}`;
}

function save(): void {
  const kept: Kept = {
    on: glassOn(),
    clarity: glassClarity(),
    whole: glassWhole(),
    blur: glassBlur(),
  };
  void Storage.setItem(KEY, JSON.stringify(kept));
}

/** Changes one of the glass settings and keeps it. */
export function useGlass(change: Kept): void {
  if (change.on !== undefined) glassOn.set(change.on);
  if (change.clarity !== undefined)
    glassClarity.set(Math.min(1, Math.max(0, change.clarity)));
  if (change.whole !== undefined) glassWhole.set(change.whole);
  if (change.blur !== undefined) glassBlur.set(change.blur);
  save();
}

/** Reads the kept settings once [carried] is done, then keeps the window
 * in step with them. Called while the app renders, for its window. */
export async function startGlass(carried: Promise<unknown>): Promise<void> {
  const win = currentWindow();
  await carried;
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept = raw ? (JSON.parse(raw) as Kept) : {};
    if (typeof kept.on === 'boolean') glassOn.set(kept.on);
    if (typeof kept.clarity === 'number')
      glassClarity.set(Math.min(1, Math.max(0, kept.clarity)));
    if (typeof kept.whole === 'boolean') glassWhole.set(kept.whole);
    if (typeof kept.blur === 'boolean') glassBlur.set(kept.blur);
  } catch {
    // Unreadable: the defaults stay.
  }
  // How the window was made, and what is kept for its next making.
  const opened =
    (await Storage.getItem(OPEN_CLEAR_KEY).catch(() => null)) === '1';
  let clear = opened;
  let wasOn = opened;
  effect(() => {
    const on = glassOn();
    // Nothing to undo at start while it was never on.
    if (!on && !wasOn) return;
    wasOn = on;
    // The skin's page colour frosts Windows 10's blur, as thick as the
    // glass's alpha (0xAARRGGBB).
    const alpha = on ? 1 - glassClarity() * (1 - token('glass-floor')) : 0;
    const tint =
      Math.round(Math.max(0.25, Math.min(0.9, alpha)) * 255) * 0x1000000 +
      parseInt(token('background').slice(1, 7), 16);
    const state = Glass.apply(on, glassBlur(), tint, opened);
    untracked(() => glassState.set(state));
    // Written only as it changes: the slider comes here at every step.
    if (state.clear !== clear) {
      clear = state.clear;
      void (clear
        ? Storage.setItem(OPEN_CLEAR_KEY, '1')
        : Storage.removeItem(OPEN_CLEAR_KEY));
    }
    win.set({
      transparent: state.transparent,
      backdrop: state.system === 'backdrop' ? 'popover' : 'none',
    });
  });
}
