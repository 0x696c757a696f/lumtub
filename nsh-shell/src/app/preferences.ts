// The playback and network settings, kept across runs, as the Flutter app
// keeps them (lib/player_settings.dart): the default speed and quality, the
// subtitles turned on at start and their language, and the proxy. The proxy
// is handed to the Rust side (Network.setProxy) at start and on each change.
import { type Signal, signal, Storage } from "nsh";
import { Network, Playback } from "lumtub-native";

/** Speeds offered (lib/player_settings.dart `defaultSpeeds`). */
export const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 3];
/** Heights offered as the default quality, 0 for Auto (`qualityHeights`). */
export const QUALITY_HEIGHTS = [0, 2160, 1440, 1080, 720, 480, 360];

export type ProxyMode = "system" | "none" | "manual";

/** The scaling kinds, the default first (lib/ui/pages/settings_sections.dart
 * `_scaleModes`). */
export const SCALES = ["spline36", "bilinear", "lanczos", "ewa_lanczossharp"] as const;
/** The volume normalization presets as mpv `--af` filters, none first
 * (`audioFilterPresets`). */
export const NORMALIZATIONS = ["", "dynaudnorm=g=5:f=250:r=0.9:p=0.5", "loudnorm=I=-16:LRA=11:TP=-1.5"] as const;
/** What happens when a video ends (`PlayOrder`; this build has no queue,
 * so no list orders). */
export const PLAY_ORDERS = ["pause", "singleCycle", "autoPlayRelated"] as const;
export type PlayOrder = (typeof PLAY_ORDERS)[number];

export const defaultSpeed = signal(1);
export const defaultQuality = signal(0);
/** Subtitles turned on when a video starts. */
export const subtitlesOn = signal(false);
/** Their language: a tag, or "interface" for the interface language's. */
export const subtitleLanguage = signal("interface");
export const proxyMode = signal<ProxyMode>("system");
/** The address typed in for the manual proxy. */
export const proxyAddress = signal("");
export const scale = signal<string>(SCALES[0]);
export const deband = signal(false);
export const normalization = signal<string>(NORMALIZATIONS[0]);
/** The volume a video starts at, 0 to 100. */
export const defaultVolume = signal(100);
export const playOrder = signal<PlayOrder>("pause");
/** Incognito: nothing is added to the watch history. Not kept: it ends
 * when Lumtub closes. */
export const incognito = signal(false);
/** How long the player's controls stay after the mouse stops, in
 * seconds; 0 never hides them (`_hideTimes`). */
export const HIDE_TIMES = [2, 3, 5, 10, 30, 0];
export const controlsHide = signal(3);
/** Space, the arrow keys, F and the rest work on the watch page. */
export const keyboardControls = signal(true);
/** How far the arrow keys seek, 1 to 30 seconds. */
export const seekSeconds = signal(5);
/** How much the arrow keys change the volume, 1 to 20 %. */
export const volumeStep = signal(5);
/** SponsorBlock's categories, with their names and what they are
 * (`sponsorCategoryNames`); the first three are skipped by default. */
export const SPONSOR_CATEGORIES = [
  { id: "sponsor", name: "Sponsor", detail: "Paid promotions, paid referrals and direct ads" },
  { id: "selfpromo", name: "Self-promotion", detail: "Unpaid promotion: merch, donations or collaborator info" },
  { id: "interaction", name: "Like and subscribe reminders", detail: "Reminders to like, subscribe or follow" },
  { id: "intro", name: "Intro", detail: "Intro animations and pause screens with no real content" },
  { id: "outro", name: "Outro", detail: "End credits, outro animations and next-episode previews" },
  { id: "preview", name: "Recaps & previews", detail: "Highlights or recap of the previous episode" },
  { id: "music_offtopic", name: "Music: non-music section", detail: "Non-music segments in music videos" },
  { id: "filler", name: "Off-topic chatter", detail: "Off-topic segments just for entertainment" },
] as const;
const SPONSOR_IDS: readonly string[] = SPONSOR_CATEGORIES.map((c) => c.id);
/** SponsorBlock skips the parts its users marked; off by default. */
export const sponsorBlock = signal(false);
export const sponsorCategories = signal<string[]>(["sponsor", "selfpromo", "interaction"]);
/** Return YouTube Dislike's estimate shows on the watch page; off by
 * default, as it is sent the video's id. */
export const showDislikes = signal(false);
/** Home shows "For you", "Continue watching", "Recently watched". */
export const homeFeed = signal(true);
export const homeContinue = signal(true);
export const homeRecent = signal(true);
/** Focus mode: no videos on Home, only search. */
export const focusHome = signal(false);
/** The watch page shows what plays next and the comments. */
export const showRelated = signal(true);
export const showComments = signal(true);
/** Where each video stopped is remembered (Privacy settings). */
export const recordProgress = signal(true);
/** An unfinished video opens where it stopped. */
export const resumePlayback = signal(true);

const KEY = "preferences";

interface Kept {
  defaultSpeed?: number;
  defaultQuality?: number;
  subtitlesOn?: boolean;
  subtitleLanguage?: string;
  proxyMode?: ProxyMode;
  proxyAddress?: string;
  scale?: string;
  deband?: boolean;
  audioFilter?: string;
  defaultVolume?: number;
  playOrder?: string;
  recordProgress?: boolean;
  resumePlayback?: boolean;
  controlsHideSeconds?: number;
  keyboardShortcuts?: boolean;
  seekSeconds?: number;
  volumeStep?: number;
  homeShowRecommended?: boolean;
  homeShowContinue?: boolean;
  homeShowRecent?: boolean;
  focusHideHome?: boolean;
  showRelated?: boolean;
  focusHideComments?: boolean;
  sponsorBlock?: boolean;
  sponsorCategories?: unknown;
  returnDislike?: boolean;
}

function save(): void {
  const kept: Kept = {
    defaultSpeed: defaultSpeed(),
    defaultQuality: defaultQuality(),
    subtitlesOn: subtitlesOn(),
    subtitleLanguage: subtitleLanguage(),
    proxyMode: proxyMode(),
    proxyAddress: proxyAddress(),
    scale: scale(),
    deband: deband(),
    audioFilter: normalization(),
    defaultVolume: defaultVolume(),
    playOrder: playOrder(),
    recordProgress: recordProgress(),
    resumePlayback: resumePlayback(),
    controlsHideSeconds: controlsHide(),
    keyboardShortcuts: keyboardControls(),
    seekSeconds: seekSeconds(),
    volumeStep: volumeStep(),
    homeShowRecommended: homeFeed(),
    homeShowContinue: homeContinue(),
    homeShowRecent: homeRecent(),
    focusHideHome: focusHome(),
    showRelated: showRelated(),
    focusHideComments: !showComments(),
    sponsorBlock: sponsorBlock(),
    sponsorCategories: sponsorCategories(),
    returnDislike: showDislikes(),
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
  if ((SCALES as readonly string[]).includes(kept.scale ?? "")) scale.set(kept.scale!);
  if (typeof kept.deband === "boolean") deband.set(kept.deband);
  if ((NORMALIZATIONS as readonly string[]).includes(kept.audioFilter ?? "-")) normalization.set(kept.audioFilter!);
  if (typeof kept.defaultVolume === "number" && kept.defaultVolume >= 0 && kept.defaultVolume <= 100) defaultVolume.set(Math.round(kept.defaultVolume));
  if ((PLAY_ORDERS as readonly string[]).includes(kept.playOrder ?? "")) playOrder.set(kept.playOrder as PlayOrder);
  if (typeof kept.recordProgress === "boolean") recordProgress.set(kept.recordProgress);
  if (typeof kept.resumePlayback === "boolean") resumePlayback.set(kept.resumePlayback);
  if (typeof kept.controlsHideSeconds === "number" && HIDE_TIMES.includes(kept.controlsHideSeconds)) controlsHide.set(kept.controlsHideSeconds);
  if (typeof kept.keyboardShortcuts === "boolean") keyboardControls.set(kept.keyboardShortcuts);
  if (whole(kept.seekSeconds, 1, 30)) seekSeconds.set(kept.seekSeconds);
  if (whole(kept.volumeStep, 1, 20)) volumeStep.set(kept.volumeStep);
  if (typeof kept.homeShowRecommended === "boolean") homeFeed.set(kept.homeShowRecommended);
  if (typeof kept.homeShowContinue === "boolean") homeContinue.set(kept.homeShowContinue);
  if (typeof kept.homeShowRecent === "boolean") homeRecent.set(kept.homeShowRecent);
  if (typeof kept.focusHideHome === "boolean") focusHome.set(kept.focusHideHome);
  if (typeof kept.showRelated === "boolean") showRelated.set(kept.showRelated);
  if (typeof kept.focusHideComments === "boolean") showComments.set(!kept.focusHideComments);
  if (typeof kept.sponsorBlock === "boolean") sponsorBlock.set(kept.sponsorBlock);
  if (Array.isArray(kept.sponsorCategories)) {
    sponsorCategories.set(kept.sponsorCategories.filter((c): c is string => typeof c === "string" && SPONSOR_IDS.includes(c)));
  }
  if (typeof kept.returnDislike === "boolean") showDislikes.set(kept.returnDislike);
  if (!Network.setProxy(proxyMode(), proxyAddress())) Network.setProxy("system", "");
  Playback.set(scale(), deband(), normalization());
}

/** Whether [value] is a whole number from [min] to [max]. */
function whole(value: unknown, min: number, max: number): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= min && value <= max;
}

export function useControlsHide(seconds: number): void {
  if (!HIDE_TIMES.includes(seconds)) return;
  controlsHide.set(seconds);
  save();
}

/** Turns one of Home's and the watch page's switches [on]. */
export function useSwitch(which: Signal<boolean>, on: boolean): void {
  which.set(on);
  save();
}

/** Skips SponsorBlock category [id] with [on], or no longer. */
export function useSponsorCategory(id: string, on: boolean): void {
  if (!SPONSOR_IDS.includes(id)) return;
  const rest = sponsorCategories().filter((c) => c !== id);
  sponsorCategories.set(on ? [...rest, id] : rest);
  save();
}

export function useKeyboardControls(on: boolean): void {
  keyboardControls.set(on);
  save();
}

export function useSeekSeconds(seconds: number): void {
  if (!whole(seconds, 1, 30)) return;
  seekSeconds.set(seconds);
  save();
}

export function useVolumeStep(percent: number): void {
  if (!whole(percent, 1, 20)) return;
  volumeStep.set(percent);
  save();
}

/** Uses the picture and sound settings from the next video on. */
export function usePlayback(change: { scale?: string; deband?: boolean; normalization?: string }): void {
  const next = { scale: change.scale ?? scale(), deband: change.deband ?? deband(), normalization: change.normalization ?? normalization() };
  if (!Playback.set(next.scale, next.deband, next.normalization)) return;
  scale.set(next.scale);
  deband.set(next.deband);
  normalization.set(next.normalization);
  save();
}

export function useDefaultVolume(value: number): void {
  defaultVolume.set(Math.max(0, Math.min(100, Math.round(value))));
  save();
}

export function useRecordProgress(on: boolean): void {
  recordProgress.set(on);
  save();
}

export function useResumePlayback(on: boolean): void {
  resumePlayback.set(on);
  save();
}

export function usePlayOrder(order: PlayOrder): void {
  playOrder.set(order);
  save();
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
