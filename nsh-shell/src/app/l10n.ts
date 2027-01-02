// The interface language, as the Flutter app's (lib/l10n/l10n.dart): every
// string is written in English and wrapped in `tr`, and each other
// language is assets/l10n/<tag>.json mapping the English to its
// translation, with `{0}`, `{1}` for what is filled in. Only the file of
// the language shown is read. Which language "Follow system" means, and
// each one's own name, come from the Rust side (`Languages`).
import {locale, platform, signal, Storage, untracked} from 'nsh';
import {setLocale} from 'nsh/i18n';
import {
  Church,
  Diagnostics,
  Failures,
  Languages,
  Logs,
  Schedule,
  type LanguageName,
} from 'lumtub-native';
import {keysFile, translationFiles} from './l10n-files';
import {keep} from './keep';

const STORAGE_KEY = 'language';
const offered = Object.keys(translationFiles);

const strings = signal<Record<string, string>>({});
/** The tag of the language shown. */
export const language = signal('en');
/** The languages written right to left among those offered. */
const RIGHT_TO_LEFT = new Set(['ar', 'fa', 'he', 'ur']);

/** Whether the language shown is written right to left, so the layout is
 * mirrored (a swipe to go back goes the other way). */
export function rtl(): boolean {
  return RIGHT_TO_LEFT.has(language().split('-')[0] ?? '');
}

/** What Settings has chosen: a tag, or `"system"`. */
export const languageChoice = signal('system');

/** The languages Settings offers, simplified Chinese and English first. */
export function languages(): LanguageName[] {
  return Languages.list(offered);
}

/** A Mac's names for the keys in [text] (`keyNames`). */
export function keyNames(text: string): string {
  return platform.os === 'macos'
    ? text
        .replaceAll('Ctrl + ', '⌘ + ')
        .replaceAll('Ctrl+', '⌘')
        .replaceAll('Alt + ', '⌥ + ')
        .replaceAll('Alt+', '⌥')
    : text;
}

/** `text` in the language shown, with `{0}`, `{1}` filled from `args`. */
export function tr(text: string, ...args: (string | number)[]): string {
  return fill(strings()[text] ?? text, args);
}

/** The text for [count] of something, with `{0}` the count in the language's
 * digits: [one] or [other] in English, else the translation of whichever of
 * them the language's plural form for [count] has (a count that is text, such
 * as `1.2K`, is shown as it is) (a form its file lacks
 * is [other]'s translation, as before). A language's few, many, two and zero
 * forms are the translations of `<other>|few` and so on. */
export function trn(
  count: number | string,
  one: string,
  other: string,
): string {
  const form = Schedule.plural(language(), Number(count) || 0);
  const found = strings();
  let text: string | undefined;
  if (language() === 'en') text = form === 'one' ? one : other;
  else text = found[form === 'one' ? one : `${other}|${form}`] ?? found[other];
  return fill(text ?? other, [
    typeof count === 'number' ? count.toLocaleString(language()) : count,
  ]);
}

function fill(text: string, args: (string | number)[]): string {
  if (args.length === 0) return text;
  return text.replace(/\{(\d+)\}/g, (whole, index: string) => {
    const i = Number(index);
    return i < args.length ? String(args[i]) : whole;
  });
}

/** An array of strings from a packed file (tools/l10n.py); empty when it
 * cannot be read. */
async function unpack(url: string): Promise<string[]> {
  const response = await fetch(url);
  const text = Languages.unpack(new Uint8Array(await response.arrayBuffer()));
  const data: unknown = text == null ? null : JSON.parse(text);
  return Array.isArray(data)
    ? data.map(s => (typeof s === 'string' ? s : ''))
    : [];
}

/** The English keys, read with the first translation. */
let keys: string[] | null = null;

async function read(tag: string): Promise<Record<string, string>> {
  const url = translationFiles[tag];
  if (!url) return {};
  keys ??= await unpack(keysFile);
  const values = await unpack(url);
  const out: Record<string, string> = {};
  keys.forEach((key, i) => {
    const value = values[i];
    if (value) out[key] = value;
  });
  return out;
}

/** The system's language: `locale()` as the app starts, since it follows
 * `setLocale` from then on. */
export const systemLanguage = untracked(locale);

/** Shows the interface in `choice` (a tag, or `"system"`), kept when it was
 * [chosen]. */
export async function useLanguage(
  choice: string,
  chosen = true,
): Promise<void> {
  const tag = Languages.resolve(choice, systemLanguage, offered);
  try {
    strings.set(tag === 'en' ? {} : await read(tag));
  } catch (error) {
    console.warn(`translation ${tag} was not read: ${String(error)}`);
    strings.set({});
  }
  languageChoice.set(choice);
  language.set(tag);
  setLocale(tag);
  Languages.show(tag);
  Church.locale(tag, systemLanguage);
  if (chosen) await keep(STORAGE_KEY, choice);
}

/** The language kept from the last run, else the system's. */
export async function startLanguage(): Promise<void> {
  const kept = await Storage.getItem(STORAGE_KEY).catch(() => null);
  await useLanguage(kept ?? 'system', false);
}

/** The errors already logged, so a page drawn again says each once. */
const logged = new WeakSet<Error>();

function logShown(error: Error): void {
  if (logged.has(error)) return;
  logged.add(error);
  // Without paths on this device, which the system's messages name.
  const said = Diagnostics.shareable(error.message.split('\u001f').join(' '));
  Logs.write('warn', `Shown as an error: ${said}`);
}

/** A message from the Rust side (`message` in ext/lumtub-native/src/youtube.rs):
 * its English text, then what fills its `{0}`, `{1}`, each after U+001F,
 * shown in the language shown. */
export function trMessage(error: unknown): string {
  if (error instanceof Error) logShown(error);
  const raw = String(error instanceof Error ? error.message : error);
  const [text, ...args] = (
    raw.includes('\u001f') ? raw : Failures.request(raw)
  ).split('\u001f');
  const said = plainError(text ?? '');
  // Here what fills the sentence is a sentence of ours too.
  return said === "Couldn't save sign-in credentials: {0}"
    ? tr(said, ...args.map(arg => tr(arg)))
    : tr(said, ...args);
}

/** [trMessage] for a file or folder that could not be used. */
export function trFileMessage(error: unknown): string {
  if (error instanceof Error) logShown(error);
  return trMessage(
    Failures.file(String(error instanceof Error ? error.message : error)),
  );
}

/** [text] without the name of the exception that carried it, such as
 * "Bad state: " or "TypeError: ", which says nothing to a person
 * (`friendlyError`); a general sentence when nothing is left. */
export function plainError(text: string): string {
  if (!text.trim()) return text;
  const said = text
    .replace(
      /^(?:Bad state|Unsupported operation|Invalid argument\(s\)):\s*/i,
      '',
    )
    .replace(/^(?:\w+(?:Exception|Error)|Exception|Error):\s*/, '')
    .trim();
  return said || tr('Something went wrong; please try again');
}
