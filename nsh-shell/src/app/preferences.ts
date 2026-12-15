// The playback and network settings, kept across runs, as the Flutter app
// keeps them (lib/player_settings.dart): the default speed and quality, the
// subtitles turned on at start and their language, and the proxy. The proxy
// is handed to the Rust side (Network.setProxy) at start and on each change.
import { signal, Storage } from "nsh";
import { Network } from "lumtub-native";

/** Speeds offered (lib/player_settings.dart `defaultSpeeds`). */
export const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 3];
/** Heights offered as the default quality, 0 for Auto (`qualityHeights`). */
export const QUALITY_HEIGHTS = [0, 2160, 1440, 1080, 720, 480, 360];

export type ProxyMode = "system" | "none" | "manual";

export const defaultSpeed = signal(1);
export const defaultQuality = signal(0);
/** Subtitles turned on when a video starts. */
export const subtitlesOn = signal(false);
/** Their language: a tag, or "interface" for the interface language's. */
export const subtitleLanguage = signal("interface");
export const proxyMode = signal<ProxyMode>("system");
/** The address typed in for the manual proxy. */
export const proxyAddress = signal("");

const KEY = "preferences";

interface Kept {
  defaultSpeed?: number;
  defaultQuality?: number;
  subtitlesOn?: boolean;
  subtitleLanguage?: string;
  proxyMode?: ProxyMode;
  proxyAddress?: string;
}

function save(): void {
  const kept: Kept = {
    defaultSpeed: defaultSpeed(),
    defaultQuality: defaultQuality(),
    subtitlesOn: subtitlesOn(),
    subtitleLanguage: subtitleLanguage(),
    proxyMode: proxyMode(),
    proxyAddress: proxyAddress(),
  };
  void Storage.setItem(KEY, JSON.stringify(kept));
}

/** Reads the kept settings (a value of the wrong kind is left at its
 * default) and hands the proxy to the Rust side. */
export async function startPreferences(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  let kept: Kept = {};
  try {
    kept = raw ? (JSON.parse(raw) as Kept) : {};
  } catch {
    kept = {};
  }
  if (typeof kept.defaultSpeed === "number" && SPEEDS.includes(kept.defaultSpeed)) defaultSpeed.set(kept.defaultSpeed);
  if (typeof kept.defaultQuality === "number" && QUALITY_HEIGHTS.includes(kept.defaultQuality)) defaultQuality.set(kept.defaultQuality);
  if (typeof kept.subtitlesOn === "boolean") subtitlesOn.set(kept.subtitlesOn);
  if (typeof kept.subtitleLanguage === "string" && kept.subtitleLanguage.length <= 16) subtitleLanguage.set(kept.subtitleLanguage);
  if (kept.proxyMode === "system" || kept.proxyMode === "none" || kept.proxyMode === "manual") proxyMode.set(kept.proxyMode);
  if (typeof kept.proxyAddress === "string" && kept.proxyAddress.length <= 300) proxyAddress.set(kept.proxyAddress);
  if (!Network.setProxy(proxyMode(), proxyAddress())) Network.setProxy("system", "");
}

export function useDefaultSpeed(value: number): void {
  defaultSpeed.set(value);
  save();
}

export function useDefaultQuality(height: number): void {
  defaultQuality.set(height);
  save();
}

export function useSubtitlesOn(on: boolean): void {
  subtitlesOn.set(on);
  save();
}

export function useSubtitleLanguage(tag: string): void {
  subtitleLanguage.set(tag);
  save();
}

/** Uses proxy `mode` (with `address` for "manual"); false, and nothing
 * changed, when the address is not a proxy address. */
export function useProxy(mode: ProxyMode, address = proxyAddress()): boolean {
  const kept = mode === "manual" ? Network.proxyAddress(address) : address;
  if (kept === null || kept === undefined || !Network.setProxy(mode, kept)) return false;
  proxyMode.set(mode);
  proxyAddress.set(kept);
  save();
  return true;
}
