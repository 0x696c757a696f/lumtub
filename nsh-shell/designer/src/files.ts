// The visitor's own skin: picked, dropped, and saved back.
import {host, Picker} from 'nsh';
import {type OwnFile, openOwn, setSkinsFolder, source} from './state';
import {flush} from './ui';

/** The most one file of a skin holds; the Rust side keeps no larger one. */
const MAX_FILE = 16 * 1024 * 1024;
const MAX_FILES = 64;

async function read(
  files: {file: File | null; name: string}[],
): Promise<OwnFile[]> {
  const read: OwnFile[] = [];
  for (const picked of files.slice(0, MAX_FILES)) {
    if (!picked.file || picked.file.size > MAX_FILE) continue;
    read.push({
      name: picked.name,
      bytes: new Uint8Array(await picked.file.arrayBuffer()),
    });
  }
  return read;
}

/** Opens files the visitor picks: skin.jsonc, its pictures and fonts. */
export async function pickFiles(): Promise<void> {
  const picked = await Picker.pickFiles({
    multiple: true,
    limit: MAX_FILES,
    maxSize: MAX_FILE,
  });
  if (picked.length > 0) await openOwn(await read(picked));
}

/** Opens files dropped on the page. */
export async function dropFiles(
  files: {file: File | null; name: string}[],
): Promise<void> {
  if (files.length > 0) await openOwn(await read(files));
}

function bytes(base64: string): Uint8Array {
  const text = atob(base64);
  const out = new Uint8Array(text.length);
  for (let at = 0; at < text.length; at++) out[at] = text.charCodeAt(at);
  return out;
}

/** Opens a skin's folder, which only the browser page can ask for. */
export async function pickFolder(): Promise<void> {
  const files = (await host.call('page.folder', {}, {timeout: 0})) as {
    name: string;
    base64: string;
  }[];
  if (files.length === 0) return;
  await openOwn(files.map(file => ({name: file.name, bytes: bytes(file.base64)})));
}

/** Saves the skin's text as skin.jsonc through the browser. */
export function save(): void {
  flush();
  void host.call('page.save', {name: 'skin.jsonc', text: source()});
}

/** Where the page is: its query, such as `?skin=aero`, and the folder
 * the built-in skins are read from. */
export async function address(): Promise<URLSearchParams> {
  try {
    const at = (await host.call('page.address', {})) as {
      query: string;
      skins: string;
    };
    setSkinsFolder(at.skins);
    return new URLSearchParams(at.query);
  } catch {
    return new URLSearchParams();
  }
}
