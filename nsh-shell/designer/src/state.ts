// What the designer shows: the skin open, how it is looked at, and what the
// Rust side (`lumtub-designer`: the app's own skin drawing) says of it.
import {registerFont, signal} from 'nsh';
import {type DesignRow, type SkinFacts, Skins} from 'lumtub-designer';
import {flush} from './ui';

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
/** The Design panel's rows for the side looked at. */
export const rows = signal<DesignRow[]>([]);
/** What the check says is wrong with the skin, a line each. */
export const warnings = signal<string[]>([]);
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

function said(error: unknown): string {
  return String(error instanceof Error ? error.message : error);
}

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
    problem.set(said(error));
  }
  rows.set(Skins.design(dark()));
  warnings.set(Skins.warnings());
  revision.set(revision() + 1);
}

/** Shows `text` as the skin, when it can be read; the one shown stays
 * otherwise, and `problem` says why. */
export function show(text: string): void {
  source.set(text);
  try {
    const opened = Skins.open(text);
    if (opened.sides !== 'both') dark.set(opened.sides === 'dark');
    redraw();
    facts.set(opened);
  } catch (error) {
    problem.set(said(error));
  }
}

/** Looks at the skin's dark or light side. */
export function setDark(next: boolean): void {
  flush();
  if (facts()?.sides !== 'both' || next === dark()) return;
  dark.set(next);
  rows.set(Skins.design(next));
}

/** Shows what a change of the Design panel wrote: `change` answers with the
 * file's new text, or throws when the field does not take the change. */
export function edit(change: () => string): void {
  flush();
  try {
    show(change());
  } catch (error) {
    problem.set(said(error));
  }
}

export function setDevice(next: Device): void {
  device.set(next);
  Skins.setDevice(next);
  redraw();
}

/** Where the built-in skins are served from: `skins/` beside the page,
 * as the page says it (`address` in files.ts). */
let skinsFolder = '';

export function setSkinsFolder(url: string): void {
  if (/^https?:\/\//.test(url)) skinsFolder = url.endsWith('/') ? url : `${url}/`;
}

/** The files a skin names are fetched at most this large in all. */
async function fetchFile(id: string, name: string): Promise<void> {
  if (name.includes('/') || name.includes('\\') || name.startsWith('.')) return;
  const answer = await fetch(`${skinsFolder}${id}/${encodeURIComponent(name)}`);
  if (!answer.ok) return;
  Skins.keepFile(name, new Uint8Array(await answer.arrayBuffer()));
}

let opening = 0;

/** Opens built-in skin `id` with the pictures and fonts it names. One at a
 * time: a later choice wins over one still loading. */
export async function openBuiltIn(id: string): Promise<void> {
  const mine = ++opening;
  if (skinsFolder === '' || !/^[a-z0-9][a-z0-9._-]{0,63}$/.test(id)) return;
  const answer = await fetch(`${skinsFolder}${id}/skin.jsonc`);
  if (!answer.ok || mine !== opening) return;
  const text = await answer.text();
  if (mine !== opening) return;
  flush();
  Skins.forgetFiles();
  builtIn.set(id);
  show(text);
  const missing = facts()?.missing ?? [];
  await Promise.all(missing.map(name => fetchFile(id, name)));
  if (mine !== opening) return;
  // Drawn again with the files, as the text is now: it may have been edited.
  flush();
  show(source());
}

/** A file of the visitor's skin folder. */
export interface OwnFile {
  name: string;
  bytes: Uint8Array;
}

const FONT = /\.(ttf|otf|woff2?)$/i;
const SKIN = /\.jsonc?$/i;

/** Opens the visitor's files: skin.jsonc becomes the skin shown, and the
 * pictures and fonts beside it are kept for it. Files given without a skin
 * file join the skin already open. The Rust side caps what is kept. */
export async function openOwn(files: OwnFile[]): Promise<void> {
  const mine = ++opening;
  const skin =
    files.find(file => file.name.toLowerCase() === 'skin.jsonc') ??
    files.find(file => SKIN.test(file.name));
  if (skin) Skins.forgetFiles();
  for (const file of files) {
    if (file === skin) continue;
    if (!Skins.keepFile(file.name, file.bytes)) continue;
    if (FONT.test(file.name)) {
      try {
        await registerFont(file.bytes);
      } catch {
        // Not a font the browser reads: the skin's text falls back.
      }
    }
  }
  if (mine !== opening) return;
  flush();
  if (skin) builtIn.set('');
  show(skin ? new TextDecoder().decode(skin.bytes) : source());
}
