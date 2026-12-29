// What the designer shows: the skin open, how it is looked at, and what the
// Rust side (`lumtub-designer`: the app's own skin drawing) says of it.
import {signal} from 'nsh';
import {type SkinFacts, Skins} from 'lumtub-designer';

export type Device = 'desktop' | 'tablet' | 'mobile' | 'tv';
export type Page = 'home' | 'watch';

/** The kinds of device a skin is shown for, at the Flutter designer's sizes.
 * A TV lays out 960 × 540 points, a 1080p picture at a pixel ratio of 2
 * (docs/TV.md). */
export const DEVICES: {
  id: Device;
  label: string;
  width: number;
  height: number;
}[] = [
  {id: 'desktop', label: 'Desktop', width: 1280, height: 800},
  {id: 'tablet', label: 'Tablet', width: 1180, height: 820},
  {id: 'mobile', label: 'Phone', width: 390, height: 844},
  {id: 'tv', label: 'TV', width: 960, height: 540},
];

export const device = signal<Device>('desktop');
export const page = signal<Page>('home');
export const dark = signal(false);

/** The text of skin.jsonc as it is edited. */
export const source = signal('');
/** What the skin open says of itself; null before the first one is read. */
export const facts = signal<SkinFacts | null>(null);
/** Why the text cannot be read as a skin, "" when it can. */
export const problem = signal('');
/** The built-in skin the text came from, "" for the visitor's own. */
export const builtIn = signal('mint');
/** Counts every change of what is drawn: the skin, its files, the device. */
export const revision = signal(0);

type Tokens = Record<string, string | number>;
const light = signal<Tokens>({});
const night = signal<Tokens>({});

/** A token of the skin shown, in the appearance looked at: the same names
 * the app's theme has (`Skins.theme`). */
export function tok(name: string): string {
  const value = (dark() ? night() : light())[name];
  return value === undefined ? '' : String(value);
}

/** A token that is a number of points (`radius` is "6px"). */
export function num(name: string): number {
  return parseFloat(tok(name)) || 0;
}

/** The skin's font stacks (`font-sans`, `font-display`, `font-mono`). */
export const faces = signal<Record<string, string>>({});

function redraw(): void {
  try {
    const theme = JSON.parse(Skins.theme()) as {
      cssVars: {theme: Record<string, string>; light: Tokens; dark: Tokens};
    };
    light.set(theme.cssVars.light);
    night.set(theme.cssVars.dark);
    faces.set(theme.cssVars.theme);
    problem.set('');
  } catch (error) {
    problem.set(String(error instanceof Error ? error.message : error));
  }
  revision.set(revision() + 1);
}

/** Shows `text` as the skin, when it can be read; the one shown stays
 * otherwise, and `problem` says why. */
export function show(text: string): void {
  source.set(text);
  try {
    const opened = Skins.open(text);
    facts.set(opened);
    if (opened.sides !== 'both') dark.set(opened.sides === 'dark');
    redraw();
  } catch (error) {
    problem.set(String(error instanceof Error ? error.message : error));
  }
}

export function setDevice(next: Device): void {
  device.set(next);
  Skins.setDevice(next);
  redraw();
}

/** Where the built-in skins are served from, beside the page. */
const SKINS = 'skins';

/** The files a skin names are fetched at most this large in all. */
async function fetchFile(id: string, name: string): Promise<void> {
  if (name.includes('/') || name.includes('\\') || name.startsWith('.')) return;
  const answer = await fetch(`${SKINS}/${id}/${encodeURIComponent(name)}`);
  if (!answer.ok) return;
  Skins.keepFile(name, new Uint8Array(await answer.arrayBuffer()));
}

let opening = 0;

/** Opens built-in skin `id` with the pictures and fonts it names. One at a
 * time: a later choice wins over one still loading. */
export async function openBuiltIn(id: string): Promise<void> {
  const mine = ++opening;
  const answer = await fetch(`${SKINS}/${id}/skin.jsonc`);
  if (!answer.ok || mine !== opening) return;
  const text = await answer.text();
  if (mine !== opening) return;
  Skins.forgetFiles();
  builtIn.set(id);
  show(text);
  const missing = facts()?.missing ?? [];
  await Promise.all(missing.map(name => fetchFile(id, name)));
  if (mine !== opening) return;
  show(text);
}
