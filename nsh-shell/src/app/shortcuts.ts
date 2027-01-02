// Keyboard shortcuts whose keys Settings can change, kept in the Flutter
// app's saved form (`shortcutKeys`) so the two read one another's. Which
// key belongs to which action is decided by the Rust side (`Shortcuts`).
import {
  cleanup,
  effect,
  keymap,
  type KeyBindingOptions,
  signal,
  untracked,
} from 'nsh';
import {type ActionKeys, Shortcuts} from 'lumtub-native';

/** The saved keys, as JSON text; "" for none changed. */
export const savedShortcuts = signal('');
/** Every action's keys now. */
export const shortcutKeys = signal<ActionKeys[]>(Shortcuts.keys(''));

/** Takes the saved keys read at start. */
export function loadShortcuts(saved: string): void {
  savedShortcuts.set(saved);
  shortcutKeys.set(Shortcuts.keys(saved));
}

/** Gives [action] [keys], taking them from other actions of its kind. */
export function setShortcut(action: string, keys: string[]): void {
  loadShortcuts(Shortcuts.set(savedShortcuts(), action, keys));
}

/** Puts [action] back on its default keys. */
export function resetShortcut(action: string): void {
  loadShortcuts(Shortcuts.reset(savedShortcuts(), action));
}

/** The keys of [action] now. */
export function keysOf(action: string): string[] {
  return shortcutKeys().find(a => a.action === action)?.keys ?? [];
}

/** Binds the keys of each action in [handlers], following Settings'
 * changes, for as long as the calling component lives. */
export function bindShortcuts(
  handlers: Record<string, (key?: {keystroke: string}) => void>,
  options?: KeyBindingOptions,
): void {
  let unbind: (() => void) | undefined;
  bound.set({...untracked(bound), ...handlers});
  effect(() => {
    const table: typeof handlers = {};
    for (const entry of shortcutKeys()) {
      const handler = handlers[entry.action];
      if (!handler) continue;
      for (const key of entry.keys) table[key] ??= handler;
    }
    untracked(() => {
      unbind?.();
      unbind = keymap.bind(table, options);
    });
  });
  cleanup(() => {
    unbind?.();
    bound.set(
      Object.fromEntries(
        Object.entries(untracked(bound)).filter(
          ([action, handler]) => handlers[action] !== handler,
        ),
      ),
    );
  });
}

/** What each action's keys do now, for the menu bar's entries. */
const bound = signal<Record<string, () => void>>({});

/** Does what [action]'s keys do now; undefined while nothing binds it. */
export function actionOf(action: string): (() => void) | undefined {
  return bound()[action];
}

/** Settings waits for a key to give an action: the app's own keys rest. */
export const recordingKey = signal(false);
