// The playback and network settings, kept across runs, as the Flutter app
// keeps them (lib/player_settings.dart): the default speed and quality, the
// subtitles turned on at start and their language, and the proxy. The proxy
// is handed to the Rust side (Network.setProxy) at start and on each change.
import {type Bounds, platform, type Signal, signal, Storage} from 'nsh';
import {
  loadShortcuts,
  resetShortcut,
  savedShortcuts,
  setShortcut,
} from './shortcuts';
import {tr} from './l10n';
import {say} from './say';
import {tv} from './tv';
import {
  Account,
  AudioOutput,
  type ConfCheck,
  Filters,
  Formats,
  type FormatStatus,
  Network,
  Playback,
  PlayerTuning,
  Preferences,
  Relays,
  SubtitleStyle,
  Subtitles,
  Translate,
} from 'lumtub-native';
import {keep} from './keep';
import {orderVideos} from './list-order';
import {playlist} from './playlists';
import {followOrder} from './queue';

const DEFAULTS = JSON.parse(Preferences.defaults()) as Record<string, unknown>;
/** The signals kept across runs, by the names the Rust side gives them. */
const slots: Record<string, Signal<unknown>> = {};

/** A setting kept as [key]; its default and checks are the Rust side's. */
function kept<T>(key: string, initial = DEFAULTS[key] as T): Signal<T> {
  const slot = signal<T>(initial);
  slots[key] = slot as Signal<unknown>;
  return slot;
}

/** Heights offered as the default quality, 0 for Auto (`qualityHeights`). */
export const QUALITY_HEIGHTS = [0, 2160, 1440, 1080, 720, 480, 360];

export type ProxyMode = 'system' | 'none' | 'manual';

/** The scaling kinds, the default first (lib/ui/pages/settings_sections.dart
 * `_scaleModes`). */
export const SCALES = [
  'spline36',
  'bilinear',
  'lanczos',
  'ewa_lanczossharp',
] as const;
/** The volume normalization presets as mpv `--af` filters, none first
 * (`audioFilterPresets`). */
export const NORMALIZATIONS = [
  '',
  'dynaudnorm=g=5:f=250:r=0.9:p=0.5',
  'loudnorm=I=-16:LRA=11:TP=-1.5',
] as const;
/** What happens when a video ends (`PlayOrder`). */
export const PLAY_ORDERS = [
  'pause',
  'listOrder',
  'singleCycle',
  'listCycle',
  'autoPlayRelated',
] as const;
export type PlayOrder = (typeof PLAY_ORDERS)[number];

/** The playback strategies (`PlaybackStrategy`), with what each does. */
export const STRATEGIES = [
  {
    id: 'auto',
    name: 'Smart auto (recommended)',
    detail:
      'Chosen automatically from hardware decoding support and video quality',
  },
  {
    id: 'quality',
    name: 'Quality first',
    detail:
      'Prefers resolution, frame rate and quality; software decoding allowed',
  },
  {
    id: 'lowResource',
    name: 'Low resource use first',
    detail: 'Uses hardware decoding wherever possible to lower CPU use',
  },
] as const;
/** Which sound plays when a video has dubs (`DubbedAudio`). */
export const DUBBED_AUDIO = [
  {id: 'original', name: 'Original audio'},
  {id: 'myLanguage', name: 'Dub in my language, if any'},
] as const;
export const dubbedAudio = kept<string>('dubbedAudio');

/** The playback strategies on battery (`BatteryStrategy`). */
export const BATTERY_STRATEGIES = [
  {
    id: 'same',
    name: 'Same as when plugged in',
    detail: 'Uses the playback strategy chosen for mains power',
  },
  ...STRATEGIES,
] as const;
/** The codecs that may be turned off, with their names (`VideoCodec`);
 * H.264 stays on, as nothing here verified VP9 or AV1 in hardware. */
export const CODECS = [
  {id: 'av1', name: 'AV1'},
  {id: 'vp9', name: 'VP9'},
  {id: 'h264', name: 'H.264'},
  {id: 'vp8', name: 'VP8'},
] as const;
/** Audio qualities (`AudioQuality`). */
export const AUDIO_QUALITIES = [
  {id: 'best', name: 'Highest'},
  {id: 'medium', name: 'Medium (≤128 kbps)'},
  {id: 'low', name: 'Data saver (≤64 kbps)'},
] as const;
/** HDR choices (`HdrPreference`). */
export const HDR_CHOICES = [
  {
    id: 'auto',
    name: 'Automatic',
    detail:
      'Standard range version; HDR with Quality first or on a screen that shows HDR',
  },
  {
    id: 'sdr',
    name: 'Standard range version',
    detail:
      'Plays the version YouTube made for normal screens; less decoding work',
  },
  {
    id: 'hdr',
    name: 'HDR version',
    detail: 'Tone mapped to this screen; 10-bit decoding uses more power',
  },
] as const;
/** mpv's hardware decoders offered here (`hwdecChoicesFor`), software
 * first and the default second; names as the Flutter app gives them. */
export const DECODERS: {id: string; name: string}[] = (() => {
  const common = [
    {id: 'no', name: 'Software decoding'},
    {id: 'auto-safe', name: 'Best stable hardware decoder (default)'},
    {id: 'auto', name: 'Any available hardware decoder'},
    {id: 'auto-copy', name: 'Best hardware decoder with copy-back'},
  ];
  const os = platform.os;
  if (os === 'android') {
    return [
      ...common.slice(0, 3),
      {id: 'mediacodec', name: 'MediaCodec (zero-copy)'},
      {id: 'mediacodec-copy', name: 'MediaCodec (copy-back)'},
    ];
  }
  if (os === 'ios') {
    return [
      common[0],
      common[1],
      {id: 'videotoolbox', name: 'VideoToolbox (zero-copy)'},
      {id: 'videotoolbox-copy', name: 'VideoToolbox (copy-back)'},
    ];
  }
  if (os === 'windows') {
    return [
      ...common,
      {id: 'd3d12va-copy', name: 'DirectX 12 (copy-back)'},
      {id: 'd3d11va', name: 'DirectX 11 (Windows 8 and later, zero-copy)'},
      {id: 'd3d11va-copy', name: 'DirectX 11 (copy-back)'},
      {id: 'dxva2', name: 'DXVA2 (Windows 7 and later, zero-copy)'},
      {id: 'dxva2-copy', name: 'DXVA2 (copy-back)'},
      {id: 'nvdec-copy', name: 'NVDEC (NVIDIA only, copy-back)'},
      {id: 'vulkan-copy', name: 'Vulkan (experimental, copy-back)'},
      {id: 'amf-copy', name: 'AMF (AMD only, copy-back)'},
      {id: 'qsv-copy', name: 'Quick Sync Video (Intel only, copy-back)'},
    ];
  }
  if (os === 'macos') {
    return [
      ...common,
      {id: 'videotoolbox', name: 'VideoToolbox (zero-copy)'},
      {id: 'videotoolbox-copy', name: 'VideoToolbox (copy-back)'},
    ];
  }
  return [
    ...common,
    {id: 'vaapi', name: 'VA-API (Intel, AMD, zero-copy)'},
    {id: 'vaapi-copy', name: 'VA-API (copy-back)'},
    {id: 'nvdec', name: 'NVDEC (NVIDIA only, zero-copy)'},
    {id: 'nvdec-copy', name: 'NVDEC (NVIDIA only, copy-back)'},
    {id: 'vulkan-copy', name: 'Vulkan (experimental, copy-back)'},
  ];
})();

/** Encrypted DNS servers (lib/encrypted_dns.dart), "" for the system's. */
export const DNS_SERVERS = [
  {id: '', name: 'Off (system DNS)'},
  {id: 'cloudflare', name: 'Cloudflare'},
  {id: 'google', name: 'Google'},
  {id: 'quad9', name: 'Quad9'},
  {id: 'custom', name: 'Custom'},
] as const;
/** The certificate authorities trusted (`certificateRoots`). */
export const ROOTS = [
  {id: 'mozilla', name: 'Mozilla, the list Firefox uses (default)'},
  {id: 'google', name: 'Google (the list Chrome uses)'},
  {id: 'system', name: 'System'},
] as const;
/** Post-quantum key exchange (`postQuantum`). */
export const QUANTUM = [
  {id: 'prefer', name: 'Prefer (default)'},
  {id: 'off', name: 'Off'},
  {id: 'require', name: 'Require'},
] as const;

/** mpv's `--video-sync` modes (`VideoSync`), the default first. */
export const SYNCS = [
  {id: 'audio', name: 'Sync to audio (default)'},
  {id: 'display-resample', name: 'Resample to display refresh rate (smoother)'},
  {id: 'display-resample-vdrop', name: 'Resample, drop frames if needed'},
  {id: 'display-resample-desync', name: "Resample, don't sync audio"},
  {id: 'display-tempo', name: 'Resample audio to display refresh rate'},
  {id: 'display-vdrop', name: 'Sync to display, drop or repeat video frames'},
  {id: 'display-adrop', name: 'Sync to display, drop or repeat audio'},
  {id: 'display-desync', name: "Sync to display, don't sync audio"},
  {id: 'desync', name: "Don't sync (debug only)"},
] as const;
/** The loudest volume offered, in percent (`_volumeMaxes`). */
export const VOLUME_MAXES = [100, 130, 150, 200];

/** Subtitle fonts offered on this system (lib/ui/subtitle_style.dart
 * `subtitleFonts`), "" for mpv's default; a name with no label shows as
 * itself. */
export const SUBTITLE_FONTS: {id: string; name?: string}[] = (() => {
  const os = platform.os;
  // iOS has no font list of the Mac's or the PC's: libmpv's default.
  if (os === 'ios') return [{id: '', name: 'Default'}];
  // Android takes the Windows list, as the Flutter app does.
  if (os === 'windows' || os === 'android') {
    return [
      {id: '', name: 'Default'},
      {id: 'Microsoft YaHei', name: 'Microsoft YaHei'},
      {id: 'DengXian', name: 'DengXian'},
      {id: 'SimHei', name: 'Sans-serif (Hei)'},
      {id: 'SimSun', name: 'SimSun'},
      {id: 'KaiTi', name: 'KaiTi'},
      {id: 'Microsoft JhengHei', name: 'Microsoft JhengHei'},
      {id: 'Segoe UI'},
      {id: 'Arial'},
      {id: 'Verdana'},
      {id: 'Georgia'},
      {id: 'Yu Gothic'},
      {id: 'Malgun Gothic'},
    ];
  }
  if (os === 'macos') {
    return [
      {id: '', name: 'Default'},
      {id: 'PingFang SC', name: 'PingFang'},
      {id: 'Hiragino Sans GB', name: 'Hiragino Sans GB'},
      {id: 'Songti SC', name: 'SimSun'},
      {id: 'Kaiti SC', name: 'KaiTi'},
      {id: 'PingFang TC', name: 'PingFang (Traditional)'},
      {id: 'Helvetica Neue'},
      {id: 'Arial'},
      {id: 'Verdana'},
      {id: 'Georgia'},
      {id: 'Hiragino Sans'},
      {id: 'Apple SD Gothic Neo'},
    ];
  }
  return [
    {id: '', name: 'Default'},
    {id: 'Noto Sans CJK SC'},
    {id: 'Noto Serif CJK SC'},
    {id: 'WenQuanYi Micro Hei', name: 'WenQuanYi Micro Hei'},
    {id: 'Noto Sans CJK TC'},
    {id: 'Noto Sans'},
    {id: 'DejaVu Sans'},
    {id: 'Liberation Sans'},
    {id: 'Noto Sans CJK JP'},
    {id: 'Noto Sans CJK KR'},
  ];
})();
/** Subtitle colours offered (`subtitleColors`), 0xRRGGBB. */
export const SUBTITLE_COLORS = [
  0xffffff, 0xffe7a8, 0xfff59d, 0xffeb3b, 0xffc107, 0xff9800, 0xf48fb1,
  0x80deea, 0x4fc3f7, 0xa5d6a7, 0x69f0ae, 0xb0bec5,
];
/** The first subtitle's look (`PlayerSettings` defaults). */
export interface SubtitleLook {
  font: string;
  scale: number;
  color: number;
  opacity: number;
  position: number;
  border: number;
  background: boolean;
  bold: boolean;
}
export const DEFAULT_SUBTITLE_LOOK = DEFAULTS.subtitleLook as SubtitleLook;
export const subtitleLook = kept<SubtitleLook>('subtitleLook');

export const defaultSpeed = kept<number>('defaultSpeed');
export const defaultQuality = kept<number>('defaultQuality');
/** The largest height on mobile data; 0: as [defaultQuality]. */
export const meteredQuality = kept<number>('meteredQuality');
/** When subtitles turn on by themselves (`SubtitleMode`): never, when the
 * video has human-made ones, always (auto-generated too), or unless the video
 * is in a language the user understands. */
export type SubtitleMode = 'off' | 'manual' | 'always' | 'foreign';
export const SUBTITLE_MODES: readonly SubtitleMode[] = [
  'off',
  'manual',
  'always',
  'foreign',
];
export const subtitleMode = kept<SubtitleMode>('subtitleMode');
/** The codes of the languages the user understands, for 'foreign'; none
 * means the interface's and the first subtitle's (`knownLanguages`). */
export const knownLanguages = kept<string[]>('knownLanguages');
/** Whether subtitles turn on by themselves at all. */
export const subtitlesOn = (): boolean => subtitleMode() !== 'off';
/** mpv's libass draws the subtitles (it takes styled ones); off, the app
 * draws them with fewer resources (`libassSubtitles`). On, as this build
 * has always drawn them. */
export const libassSubtitles = kept<boolean>('libassSubtitles');
/** Subtitles show in picture in picture, and in the mini player. */
export const pipSubtitles = kept<boolean>('pipSubtitles');
export const miniPlayerSubtitles = kept<boolean>('miniPlayerSubtitles');
/** Their language: a tag, or "interface" for the interface language's. */
export const subtitleLanguage = kept<string>('subtitleLanguage');
/** The first subtitle in the language the video is spoken in, rather than
 * [subtitleLanguage] (`subtitleOriginal`). */
export const subtitleOriginal = kept<boolean>('subtitleOriginal');
/** The second subtitle's language, shown above the first: a tag,
 * "interface", "original" (the language spoken) or "" for none. */
export const secondLanguage = kept<string>('secondarySubtitleLanguageV2');
/** The second subtitle's size, times the first one's font. */
export const secondScale = kept<number>('secondaryScale');
/** The second subtitle's font, empty for the default. */
export const secondFont = kept<string>('secondaryFont');
/** The second subtitle's colour (0xRRGGBB) and opacity. */
export const secondColor = kept<number>('secondaryColor');
export const secondOpacity = kept<number>('secondaryOpacity');
export const proxyMode = kept<ProxyMode>('proxyMode');
/** The address typed in for the manual proxy. */
export const proxyAddress = kept<string>('proxyAddress');
export const dnsServer = kept<string>('dnsServer');
/** The DNS-over-HTTPS address typed in for the custom server. */
export const dnsCustomUrl = kept<string>('dnsCustomUrl');
export const certificateRoots = kept<string>('certificateRoots');
export const postQuantum = kept<string>('postQuantum');
export const strategy = kept<string>('strategy');
export const batteryStrategy = kept<string>('batteryStrategy');
/** The codecs the user turned off; Lumtub's own choice until then
 * (`chosenCodecs` null: VP9 and AV1 off unless decoded in hardware). */
export const disabledCodecs = kept<string[]>('disabledCodecs');
export const codecsChosen = kept<boolean>('codecsChosen');
/** What decides the formats now, read again after each change. */
export const formatStatus = signal<FormatStatus>(Formats.status());
export const audioQuality = kept<string>('audioQuality');
export const hdr = kept<string>('hdr');
/** mpv's `--hwdec`: "no" for software decoding. */
export const hwdec = kept<string>('hwdec');
export const interpolation = kept<boolean>('interpolation');
export const videoSync = kept<string>('videoSync');
export const volumeMax = kept<number>('volumeMax');
export const cacheSeconds = kept<number>('cacheSeconds');
export const cacheMemoryMb = kept<number>('cacheMemoryMb');
export const scale = kept<string>('scale');
export const deband = kept<boolean>('deband');
/** Picture enhancement (`Upscaling`). */
export const UPSCALINGS = [
  {id: 'off', name: 'Off', detail: 'Plain scaling'},
  {
    id: 'light',
    name: 'Light (RAVU)',
    detail: 'Sharper edges for a little GPU work',
  },
  {
    id: 'strong',
    name: 'Strong (FSRCNNX)',
    detail: 'More detail in filmed video; needs a capable graphics card',
  },
  {
    id: 'anime',
    name: 'Anime (Anime4K)',
    detail: 'Cleaner lines in animation; needs a capable graphics card',
  },
] as const;
export const upscaling = kept<string>('upscaling');
export const normalization = kept<string>('normalization');
/** The CA trust limit: the level (`off`, `core`, `extended`, `all`,
 * `custom`), the person's own list and the countries refused now. */
export const caRestrict = kept<string>('caRestrict');
export const caRestrictCustom = kept<string>('caRestrictCustom');
export const restrictedCountries = signal<string[]>([]);
/** The person's own audio filter, used in place of a preset; empty for none. */
export const customAudioFilter = kept<string>('customAudioFilter');
/** The person's own libmpv options in mpv.conf form. */
export const mpvConf = kept<string>('mpvConf');
/** What the Rust side made of [mpvConf]. */
export const confCheck = signal<ConfCheck>({options: 0, rejected: []});
/** mpv's `--autosync`; 0 is off. */
export const autosync = kept<number>('autosync');
/** mpv's `--vd-lavc-dr` choices (`directRendering`). */
export const DIRECT_RENDERING = ['auto', 'yes', 'no'] as const;
export type DirectRendering = (typeof DIRECT_RENDERING)[number];
export const directRendering = kept<DirectRendering>('directRendering');
/** The picture properties offered, kept under these names (`pictureProperties`). */
export const PICTURE_KEYS = [
  'brightness',
  'contrast',
  'saturation',
  'gamma',
  'hue',
] as const;
/** How far each may go either way (`pictureLimit`). */
export const PICTURE_LIMITS = [50, 100, 100, 100, 100] as const;
export const picture = kept<number[]>('picture');
/** Skip silence: silent stretches play at 4×; takes effect on the next video. */
export const skipSilence = kept<boolean>('skipSilence');
/** Whether yt-dlp keeps to IPv4 (`ipVersion`). */
export const IP_VERSIONS = [
  {id: 'auto', name: 'Automatic (default)'},
  {id: 'ipv4', name: 'Always IPv4'},
  {id: 'any', name: 'IPv4 and IPv6'},
] as const;
export const ipVersion = kept<string>('ipVersion');
/** mpv's buffering (`cacheMode`). */
export const CACHE_MODES = [
  {id: 'auto', name: 'Auto (recommended)'},
  {id: 'yes', name: 'Enable'},
  {id: 'no', name: 'Disable'},
] as const;
export const cacheMode = kept<string>('cacheMode');
/** The playback source (`PlaybackSource`): YouTube, or Piped / Invidious, the
 * fastest server or a named one. */
export const PLAYBACK_SOURCES = [
  {id: 'pipedAuto', name: 'Piped · Auto-select server'},
  {id: 'pipedCustom', name: 'Piped · Specific server'},
  {id: 'invidiousAuto', name: 'Invidious · Auto-select instance'},
  {id: 'invidiousCustom', name: 'Invidious · Specified instance'},
  {id: 'youtube', name: 'Connect to YouTube directly (default)'},
] as const;
export const playbackSource = kept<string>('playbackSourceV2');
export const pipedServer = kept<string>('pipedServer');
export const invidiousServer = kept<string>('invidiousServer');
/** Whether Piped and Invidious step in when YouTube refuses (`relayFallback`). */
export const relayFallback = kept<boolean>('relayFallback');
/** Whether a video YouTube asks a bot check for is asked again with the sign-in (`signInWhenBlocked`). */
export const signInWhenBlocked = kept<boolean>('signInWhenBlocked');
/** Following or unfollowing a channel also subscribes or unsubscribes on the signed-in account (`syncFollowToYoutube`). */
export const syncFollowToYoutube = kept<boolean>('syncFollowToYoutube');
/** Videos watched are also added to the account's YouTube watch history, with the browser sign-in (`syncHistoryToYoutube`). */
export const syncHistoryToYoutube = kept<boolean>('syncHistoryToYoutube');
/** The bell shows how many YouTube notifications are new (`bellCount`). */
export const bellCount = kept<boolean>('bellCount');

/** The mouse over the video (`WheelGesture`, `RightClick`, `MiddleClick`). */
export const WHEEL_GESTURES = [
  {id: 'off', name: 'Off'},
  {id: 'volume', name: 'Volume'},
  {id: 'brightness', name: 'Brightness'},
  {id: 'split', name: 'Left half brightness, right half volume'},
] as const;
export const RIGHT_CLICKS = [
  {id: 'fillWindow', name: 'Fill the window'},
  {id: 'back', name: 'Exit fullscreen, or else go back'},
  {id: 'off', name: 'Off'},
] as const;
export const MIDDLE_CLICKS = [
  {id: 'off', name: 'Off'},
  {id: 'playPause', name: 'Play or pause'},
  {id: 'mute', name: 'Mute or unmute'},
  {id: 'fillWindow', name: 'Fill the window'},
  {id: 'pip', name: 'Picture in picture'},
] as const;
/** What an up or down swipe on a phone's player does outside fullscreen
 * (lib/small_player_swipe.dart `SmallPlayerSwipe`). */
export const SMALL_PLAYER_SWIPES = [
  {id: 'adjust', name: 'Left half brightness, right half volume'},
  {id: 'screen', name: 'Up for fullscreen, down to leave the video'},
  {id: 'off', name: 'Off'},
] as const;
/** When the thin progress line shows while the controls are hidden. */
export const PROGRESS_LINES = [
  {id: 'always', name: 'Always'},
  {id: 'fullscreen', name: 'Fullscreen only'},
  {id: 'never', name: 'Never'},
] as const;
export const wheelGesture = kept<string>('wheelGesture');
export const rightClick = kept<string>('rightClick');
export const middleClick = kept<string>('middleClick');
export const smallPlayerSwipe = kept<string>('smallPlayerSwipe');
export const progressLine = kept<string>('progressLine');
/** The "Most replayed" curve above the progress bar. */
export const showHeatmap = kept<boolean>('showHeatmap');

/** Volume balance: 0 (off) to 100 %, in tens. */
export const volumeBalance = kept<number>('volumeBalance');
/** The audio output device, mpv's `audio-device`; `auto` for the system's. */
export const audioDevice = kept<string>('audioDevice');
/** How far the sound is moved against the picture, in milliseconds. */
export const audioDelayMs = kept<number>('audioDelayMs');
/** The volume a video starts at, 0 to 100. */
export const defaultVolume = kept<number>('defaultVolume');
export const playOrder = kept<PlayOrder>('playOrder');
/** What the subtitle list shows while both subtitles are on
 * (`SubtitleListMode`), with each one's name. */
export const SUBTITLE_LIST_MODES = [
  {id: 'firstOver', name: 'Both, first subtitle on top'},
  {id: 'secondOver', name: 'Both, second subtitle on top'},
  {id: 'first', name: 'First subtitle only'},
  {id: 'second', name: 'Second subtitle only'},
] as const;
export type SubtitleListMode = (typeof SUBTITLE_LIST_MODES)[number]['id'];
export const subtitleListMode = kept<SubtitleListMode>('subtitleListMode');
/** Incognito: nothing is added to the watch history. Not kept: it ends
 * when Lumtub closes. */
export const incognito = signal(false);

/** Flips incognito mode and says what it now does, as the Flutter app does. */
export function toggleIncognito() {
  const on = !incognito();
  incognito.set(on);
  say(
    on
      ? tr(
          'Incognito mode is on: nothing you watch or search now will be remembered',
        )
      : tr('Incognito mode is off'),
  );
}
/** How long the player's controls stay after the mouse stops, in
 * seconds; 0 never hides them (`_hideTimes`). */
export const HIDE_TIMES = [2, 3, 5, 10, 30, 0];
export const controlsHide = kept<number>('controlsHideSeconds');
/** Space, the arrow keys, F and the rest work on the watch page. */
export const keyboardControls = kept<boolean>('keyboardShortcuts');
/** How far the arrow keys seek, 1 to 30 seconds. */
export const seekSeconds = kept<number>('seekSeconds');
/** How far J and L seek, 5 to 120 seconds. */
export const longSeekSeconds = kept<number>('longSeekSeconds');
/** How much the arrow keys change the volume, 1 to 20 %. */
export const volumeStep = kept<number>('volumeStep');
/** SponsorBlock's categories, with their names and what they are
 * (`sponsorCategoryNames`); the first three are skipped by default. */
export const SPONSOR_CATEGORIES = [
  {
    id: 'sponsor',
    name: 'Sponsor',
    detail: 'Paid promotions, paid referrals and direct ads',
  },
  {
    id: 'selfpromo',
    name: 'Self-promotion',
    detail: 'Unpaid promotion: merch, donations or collaborator info',
  },
  {
    id: 'interaction',
    name: 'Like and subscribe reminders',
    detail: 'Reminders to like, subscribe or follow',
  },
  {
    id: 'intro',
    name: 'Intro',
    detail: 'Intro animations and pause screens with no real content',
  },
  {
    id: 'outro',
    name: 'Outro',
    detail: 'End credits, outro animations and next-episode previews',
  },
  {
    id: 'preview',
    name: 'Recaps & previews',
    detail: 'Highlights or recap of the previous episode',
  },
  {
    id: 'music_offtopic',
    name: 'Music: non-music section',
    detail: 'Non-music segments in music videos',
  },
  {
    id: 'filler',
    name: 'Off-topic chatter',
    detail: 'Off-topic segments just for entertainment',
  },
] as const;
/** How much goes into Lumtub's log (`LogLevel`): `off`, `error`, `warn`,
 * `info` (the default) or `debug`. */
export const LOG_LEVELS = ['off', 'error', 'warn', 'info', 'debug'] as const;
export type LogLevel = (typeof LOG_LEVELS)[number];
export const logLevel = kept<LogLevel>('logLevel');
/** The close button and minimizing hide the window to the tray. */
export const closeToTray = kept<boolean>('closeToTray');
export const minimizeToTray = kept<boolean>('minimizeToTray');
export const sponsorBlock = kept<boolean>('sponsorBlock');
/** Says what was skipped, over the picture. */
export const sponsorNotice = kept<boolean>('sponsorNotice');
/** Downloads leave the segments out. */
export const sponsorCut = kept<boolean>('sponsorCut');
export const sponsorCategories = kept<string[]>('sponsorCategories');
/** Return YouTube Dislike's estimate shows on the watch page; off by
 * default, as it is sent the video's id. */
export const showDislikes = kept<boolean>('returnDislike');
/** yt-dlp and Deno are checked for newer releases once a day. */
export const autoCheckUpdates = kept<boolean>('autoCheckUpdates');
/** New versions of Lumtub download in the background and install when it
 * closes. */
export const autoUpdateApp = kept<boolean>('autoUpdateApp');
/** Home shows "For you", "Continue watching", "Recently watched". */
export const homeFeed = kept<boolean>('homeShowRecommended');
/** Where "For you" comes from (`FeedSource`); signed out it is always
 * picked on this device. */
export const FEED_SOURCES = [
  {id: 'mixed', name: 'Lumtub and YouTube'},
  {id: 'youtube', name: 'YouTube only'},
  {id: 'local', name: 'Lumtub only'},
] as const;
export const feedSource = kept<string>('feedSource');
/** How much "For you" shows Shorts (`FeedLevel`). */
export const FEED_LEVELS = [
  {id: 'off', name: 'Any'},
  {id: 'reduce', name: 'Fewer'},
  {id: 'drop', name: "Don't recommend"},
] as const;
export const feedShorts = kept<string>('feedShorts');
/** How much "For you" shows vertical videos; Don't recommend also takes
 * them out of Explore, told by their thumbnails. */
export const feedVertical = kept<string>('feedVertical');
/** How far the AI filter goes (`AiFilterMode`). */
export const AI_FILTERS = [
  {id: 'off', name: 'Off'},
  {id: 'labeled', name: 'Hide videos YouTube labels as made with AI'},
  {id: 'labeledAndList', name: 'Also hide known AI content-farm channels'},
] as const;
export const aiFilter = kept<string>('aiFilter');
/** Whether "For you" is gathered again at launch and once it is half an
 * hour old (`homeAutoRefresh`). */
export const homeAutoRefresh = kept<boolean>('homeAutoRefresh');
export const homeContinue = kept<boolean>('homeShowContinue');
export const homeRecent = kept<boolean>('homeShowRecent');
/** Focus mode: no videos on Home, only search. */
export const focusHome = kept<boolean>('focusHideHome');
/** The watch page shows what plays next and the comments. */
/** How wide the column beside the video is, in points. */
export const sidePanelWidth = kept<number>('sidePanelWidth');
/** Where the picture-in-picture window was last left: its left and top
 * edge and its width, in points; empty at first. */
const pipPlace = kept<string>('pipPlace');
export const showRelated = kept<boolean>('showRelated');
export const showComments = kept<boolean>('showComments');
/** A video starts playing as soon as it opens. */
export const autoPlay = kept<boolean>('autoPlay');
/** Not on mobile data or another connection that costs the user. */
export const autoPlayUnmeteredOnly = kept<boolean>('autoPlayUnmeteredOnly');
/** Full screen when a video starts playing, and left when it ends with
 * nothing next. */
export const autoFullscreen = kept<boolean>('autoFullscreen');
export const exitFullscreenOnEnd = kept<boolean>('exitFullscreenOnEnd');
/** The watch page shows the whole description at first. */
export const expandDescription = kept<boolean>('expandDescription');
/** Where each video stopped is remembered (Privacy settings). */
export const recordProgress = kept<boolean>('recordProgress');
/** An unfinished video opens where it stopped. */
export const resumePlayback = kept<boolean>('resumePlayback');
/** The speeds the player's speed menu offers, lowest first. */
export const speeds = kept<number[]>('speeds');
/** Lights off while the video plays, on again when it pauses. */
export const autoLightsOff = kept<boolean>('autoLightsOff');
/** How dark lights off makes the rest of the window, in percent. */
export const lightsOffDim = kept<number>('lightsOffDim');
/** Pauses on minimize and plays again when the window comes back. */
export const pauseOnMinimize = kept<boolean>('pauseOnMinimize');
/** Decodes no picture while the window is minimized. */
export const audioOnlyInBackground = kept<boolean>('audioOnlyInBackground');
/** Phones and tablets: going home while a video plays on the watch page
 * keeps it in the system's picture in picture; otherwise its sound plays
 * on in the background. */
export const pipOnLeave = kept<boolean>('pipOnLeave');
/** Android: the screen switches to a refresh rate that fits the video. */
export const matchFrameRate = kept<boolean>('matchFrameRate');
/** iOS: other apps' sound plays on with the video, and Lumtub stays off the
 * Lock Screen. */
export const mixWithOthers = kept<boolean>('mixWithOthers');
/** Each channel plays at the speed and volume last chosen on it. */
export const rememberChannelPlayback = kept<boolean>('rememberChannelPlayback');
/** Opening Subscriptions reads the feed again once the interval passed. */
export const feedAutoRefresh = kept<boolean>('feedAutoRefresh');
/** Minutes before the feed is read again on opening Subscriptions. */
export const feedRefreshMinutes = kept<number>('feedRefreshMinutes');
export const FEED_INTERVALS = [5, 10, 30, 60, 180];
/** The length of videos Subscriptions shows (`AppPreferences.feedLength`),
 * one of `DURATIONS`. */
export const feedLength = kept<string>('feedLength');
/** Watched videos and searches are written down. */
export const recordHistory = kept<boolean>('recordHistory');
/** The text typed in a search box is sent to YouTube for suggestions. */
export const searchSuggestions = kept<boolean>('searchSuggestions');
/** Leaving the watch page keeps the video playing in a small player. */
export const miniPlayer = kept<boolean>('miniPlayer');
/** DeArrow's titles and thumbnails in place of YouTube's. */
export const deArrowTitles = kept<boolean>('deArrowTitles');
export const deArrowThumbnails = kept<boolean>('deArrowThumbnails');
/** Watch later loses a video once it played to its end. */
export const watchLaterAutoRemove = kept<boolean>('watchLaterAutoRemove');
/** Which messages of a live chat show (`ChatView`). */
export const CHAT_VIEWS = [
  {
    id: 'top',
    name: 'Top chat',
    detail: 'Some messages, such as possible spam, are left out',
  },
  {
    id: 'all',
    name: 'All messages',
    detail: 'Every message, as it is written',
  },
] as const;
export const chatView = kept<string>('chatView');
/** How the playlists are ordered after Favorites and Watch later
 * (`PlaylistOrder`). */
export const PLAYLIST_ORDERS = [
  {id: 'manual', name: 'Custom order'},
  {id: 'name', name: 'Name'},
  {id: 'created', name: 'Recently created'},
  {id: 'size', name: 'Most videos'},
] as const;
export const playlistOrder = kept<string>('playlistOrder');
/** How the videos of one list are ordered (`VideoOrder`). */
export const VIDEO_ORDERS = [
  {id: 'added', name: 'Order added'},
  {id: 'published', name: 'Upload date'},
  {id: 'duration', name: 'Length'},
  {id: 'title', name: 'Title'},
] as const;
/** The order chosen for a list, by its id; lists left out are as added. */
export const videoOrders = kept<Record<string, string>>('videoOrders');
/** The lists shown last to first. */
export const reversedPlaylists = kept<string[]>('reversedPlaylists');
/** How the subscription groups are ordered (`GroupOrder`). */
export const GROUP_ORDERS = [
  {id: 'manual', name: 'Custom order'},
  {id: 'name', name: 'Name'},
  {id: 'size', name: 'Most channels'},
  {id: 'recent', name: 'Newest video first'},
] as const;
export const groupOrder = kept<string>('groupOrder');
/** How the followed channels are ordered on Subscriptions (`ChannelOrder`). */
export const CHANNEL_ORDERS = [
  {id: 'recent', name: 'Newest video first'},
  {id: 'name', name: 'Name'},
  {id: 'followed', name: 'Recently followed'},
  {id: 'watched', name: 'Most watched'},
] as const;
export const channelOrder = kept<string>('channelOrder');
/** Super Chats show in their amount's colour and pinned on top. */
export const superChatHighlights = kept<boolean>('superChatHighlights');
/** The tallest picture cast to a TV (`AppPreferences.castMaxHeight`). */
export const CAST_HEIGHTS = [720, 1080, 1440, 2160, 4320] as const;
export const castMaxHeight = kept<number>('castMaxHeight');
/** Audio only: cast only the sound, whatever the device; a speaker gets it
 * alone anyway (`AppPreferences.castAudioOnly`). */
export const castAudioOnly = kept<boolean>('castAudioOnly');
/** The format cast to each device, by its id (`castFormats`); a device
 * left out is cast in Auto. */
export const castFormats = kept<Record<string, string>>('castFormats');
/** Translation: the target language's code, "" for the interface language's. */
export const translateLanguage = kept<string>('translateLanguage');
/** The service's settings as the Flutter app keeps them
 * (`TranslationConfig`), defaults filled by the Rust side. */
export const translationConfig = kept<Record<string, unknown>>(
  'translation',
  JSON.parse(Translate.config()) as Record<string, unknown>,
);
/** Translated subtitles come from the chosen service, not YouTube's. */
export const subtitlesByService = kept<boolean>('subtitlesByService');
/** Comments, posts and live chat in other languages are translated. */
export const immersiveTranslation = kept<boolean>('immersiveTranslation');
/** Into which language, "" for the target language. */
export const immersiveLanguage = kept<string>('immersiveLanguage');
/** How titles in lists are translated (`TitleTranslation`). */
export const TITLE_TRANSLATIONS = [
  {id: 'off', name: 'Off'},
  {id: 'replace', name: 'Translation replaces the title'},
  {id: 'translationFirst', name: 'Translation above, original below'},
  {id: 'originalFirst', name: 'Original above, translation below'},
] as const;
export const titleTranslation = kept<string>('titleTranslation');
/** The languages left untranslated besides the target. */
export const neverTranslate = kept<string[]>('neverTranslate');
/** The translation shows with its original, under it unless first. */
export const bilingualTranslation = kept<boolean>('bilingualTranslation');
export const translationFirst = kept<boolean>('translationFirst');
/** How a translation under its original looks (`TranslationStyle`). */
export const TRANSLATION_STYLES = [
  {id: 'quote', name: 'Quote bar'},
  {id: 'plain', name: 'Plain'},
  {id: 'highlight', name: 'Highlighted'},
  {id: 'underline', name: 'Dashed underline'},
  {id: 'box', name: 'Dashed box'},
  {id: 'blur', name: 'Blurred (hover to reveal)'},
] as const;
export const translationStyle = kept<string>('translationStyle');
export const skipSameLanguage = kept<boolean>('skipSameLanguage');
export const chineseAsOne = kept<boolean>('chineseAsOne');
/** A running screen reader says each new subtitle line. */
export const speakSubtitles = kept<boolean>('speakSubtitles');
/** Learning mode: subtitle words can be tapped for their meanings. */
export const learningMode = kept<boolean>('learningMode');
/** Pause after each line: playback pauses as each subtitle line ends. */
export const pauseEachLine = kept<boolean>('pauseEachLine');
/** The system's closed captions were seen on once (`systemCaptionsSeen`). */
kept<boolean>('systemCaptionsSeen');
/** What the words' colours mean is told under the learning drawer's lists, until closed. */
export const learningLegend = kept<boolean>('learningLegend');
/** Blurred translation: the second subtitle is blurred until pointed at or pressed. */
export const blurSecondary = kept<boolean>('blurSecondary');
/** The described sound track plays where a video has one. */
export const audioDescription = kept<boolean>('audioDescription');

/** Danmaku: the chat flying across the picture (`DanmakuSettings`). */
export interface DanmakuLook {
  enabled: boolean;
  /** 0.2 to 1. */
  opacity: number;
  /** Text height for a 1080-line picture, 24 to 96. */
  size: number;
  /** How long a message takes to cross, 4 to 20 seconds. */
  seconds: number;
  /** The share of the picture from the top, one of [DANMAKU_AREAS]. */
  area: number;
  /** Super Chats, stickers and memberships too. */
  paid: boolean;
  /** On a video without a chat, comments naming a moment fly then. */
  comments: boolean;
}
/** A bullet chat message said again while it crosses is counted on the
 * first. Beside [DanmakuLook], which the Flutter app shares as it is. */
export const danmakuMerge = kept<boolean>('danmakuMerge');
export const DANMAKU_AREAS = [
  {value: 0.25, name: 'Top quarter'},
  {value: 0.5, name: 'Top half'},
  {value: 1, name: 'Fullscreen'},
] as const;
export const DEFAULT_DANMAKU = DEFAULTS.danmaku as DanmakuLook;
export const danmaku = kept<DanmakuLook>('danmaku');

const KEY = 'preferences';

/** The settings as they are now, as the Rust side takes them. */
function current(): string {
  return JSON.stringify({
    ...Object.fromEntries(
      Object.entries(slots).map(([key, slot]) => [key, slot()]),
    ),
    shortcuts: savedShortcuts(),
  });
}

function save(): void {
  void saved();
}

/** Writes the settings, settled once they are kept. */
function saved(): Promise<void> {
  return keep(KEY, Preferences.stored(current())).catch(() =>
    say(tr("Couldn't save settings. They still apply for this session.")),
  );
}

let read = (): void => {};
/** Settles once the kept settings are read, so a start that depends on
 * one (the home feed's `homeAutoRefresh`) does not act on its default. */
export const preferencesRead = new Promise<void>(done => (read = done));

/** Reads the kept settings and hands them to the Rust side. A TV starts
 * with learning off and its parts hidden (docs/TV.md section 5). */
export async function startPreferences(): Promise<void> {
  try {
    const raw = await Storage.getItem(KEY).catch(() => null);
    take(raw ?? '', tv());
  } finally {
    read();
  }
}

/** Takes the settings [stored] holds. */
function take(stored: string, onTv: boolean): void {
  const values = JSON.parse(Preferences.take(stored, onTv)) as Record<
    string,
    unknown
  >;
  for (const [key, slot] of Object.entries(slots))
    if (key in values) slot.set(values[key]);
  if (values.shortcuts) loadShortcuts(values.shortcuts as string);
  restrictedCountries.set(values.restrictedCountries as string[]);
  confCheck.set(values.confCheck as ConfCheck);
  formatStatus.set(Formats.status());
  if (values.captionsSeen) save();
}

/** Refuses the certificate authorities of the countries [level] names
 * (`custom`: the codes in [custom]) from now on. */
export function useRestrict(
  level: string,
  custom: string = caRestrictCustom(),
): void {
  const countries = Network.setRestrict(level, custom);
  if (countries == null) return;
  caRestrict.set(level);
  if (level === 'custom') caRestrictCustom.set(countries.join(' '));
  restrictedCountries.set(countries);
  save();
}

/** Puts every player setting back as it was at first (the cache folder
 * and what the GPU decodes stay). */
export function restorePlayerDefaults(): void {
  take(Preferences.withoutPlayer(current()), false);
  save();
}

/** Hands the finer player settings to the Rust side and keeps what it
 * made of the custom lines. */
function applyTuning(): void {
  confCheck.set(
    PlayerTuning.set(
      mpvConf(),
      customAudioFilter(),
      autosync(),
      directRendering(),
      mixWithOthers(),
    ),
  );
}

/** Uses the custom mpv.conf lines, audio filter, autosync, direct
 * rendering and mixing with other apps from the next video on. */
export function useTuning(change: {
  mpvConf?: string;
  customAudioFilter?: string;
  autosync?: number;
  directRendering?: DirectRendering;
  mixWithOthers?: boolean;
}): void {
  if (
    change.customAudioFilter !== undefined &&
    !PlayerTuning.filterUsable(change.customAudioFilter)
  )
    return;
  if (change.mpvConf !== undefined)
    mpvConf.set(change.mpvConf.slice(0, 200000));
  if (change.customAudioFilter !== undefined) {
    customAudioFilter.set(change.customAudioFilter.trim());
    if (customAudioFilter()) usePlayback({normalization: NORMALIZATIONS[0]});
  }
  if (
    change.autosync !== undefined &&
    Preferences.accepts('autosync', change.autosync)
  )
    autosync.set(change.autosync);
  if (change.directRendering !== undefined)
    directRendering.set(change.directRendering);
  if (change.mixWithOthers !== undefined)
    mixWithOthers.set(change.mixWithOthers);
  applyTuning();
  save();
}

/** Moves picture property [index] (as [PICTURE_KEYS]) or the audio
 * delay; a playing video takes it at once. A [preview] is not kept. */
export function useAdjustment(
  change: {index?: number; value?: number; audioDelayMs?: number},
  preview = false,
): void {
  const next = [...picture()];
  if (change.index !== undefined && change.value !== undefined)
    next[change.index] = change.value;
  const delay = change.audioDelayMs ?? audioDelayMs();
  if (!PlayerTuning.adjust(next, delay)) return;
  picture.set(next);
  audioDelayMs.set(delay);
  if (!preview) save();
}

/** Plays to audio device [name] (`auto` for the system's default); a
 * playing video moves to it at once. */
export function useAudioDevice(name: string): void {
  if (!AudioOutput.set(name)) return;
  audioDevice.set(name);
  save();
}

/** Puts every picture property and the audio delay back to 0. */
export function resetAdjustments(): void {
  if (
    !PlayerTuning.adjust(
      PICTURE_KEYS.map(() => 0),
      0,
    )
  )
    return;
  picture.set(PICTURE_KEYS.map(() => 0));
  audioDelayMs.set(0);
  save();
}

/** Changes the translation service's settings (`TranslationConfig`). */
export function useTranslationConfig(change: Record<string, unknown>): void {
  if (!Translate.configure(JSON.stringify({...translationConfig(), ...change})))
    return;
  translationConfig.set(
    JSON.parse(Translate.config()) as Record<string, unknown>,
  );
  save();
}

/** Sets one of the translation choices kept as text or a list. */
export function useTranslationChoice(change: {
  target?: string;
  immersive?: string;
  never?: string[];
}): void {
  if (change.target !== undefined) translateLanguage.set(change.target);
  if (change.immersive !== undefined) {
    immersiveTranslation.set(change.immersive !== 'off');
    if (change.immersive !== 'off') immersiveLanguage.set(change.immersive);
  }
  if (change.never !== undefined) neverTranslate.set(change.never);
  save();
}

/** Changes the danmaku settings; a playing video takes them at once. */
export function useDanmaku(change: Partial<DanmakuLook>): void {
  const next = JSON.stringify({...danmaku(), ...change, version: 4});
  danmaku.set(JSON.parse(Preferences.danmaku(next)) as DanmakuLook);
  save();
}

export function useControlsHide(seconds: number): void {
  if (!HIDE_TIMES.includes(seconds)) return;
  controlsHide.set(seconds);
  save();
}

/** Shows list [id] in order [order] (`setVideoOrder`); as added is the
 * default and is not kept. */
export function useVideoOrder(id: string, order: string): void {
  if (!VIDEO_ORDERS.some(o => o.id === order)) return;
  const rest = {...videoOrders()};
  delete rest[id];
  videoOrders.set(order === 'added' ? rest : {...rest, [id]: order});
  save();
  const saved = playlist(id)?.items;
  if (!saved) return;
  const items = orderVideos(saved, order);
  followOrder(id, () =>
    reversedPlaylists().includes(id) ? [...items].reverse() : items,
  );
}

/** Shows list [id] last to first, or as it is (`setReversed`). */
export function useReversed(id: string, reversed: boolean): void {
  if (reversedPlaylists().includes(id) !== reversed)
    followOrder(id, now => [...now].reverse());
  reversedPlaylists.set([
    ...reversedPlaylists().filter(other => other !== id),
    ...(reversed ? [id] : []),
  ]);
  save();
}

export function useLogLevel(level: LogLevel): void {
  logLevel.set(level);
  save();
}

/** Turns one of Home's and the watch page's switches [on]. */
export function useSwitch(which: Signal<boolean>, on: boolean): void {
  which.set(on);
  save();
}

/** Skips SponsorBlock category [id] with [on], or no longer. */
export function useSponsorCategory(id: string, on: boolean): void {
  if (!SPONSOR_CATEGORIES.some(c => c.id === id)) return;
  const rest = sponsorCategories().filter(c => c !== id);
  sponsorCategories.set(on ? [...rest, id] : rest);
  save();
}

export function useKeyboardControls(on: boolean): void {
  keyboardControls.set(on);
  save();
}

export function useSeekSeconds(seconds: number): void {
  if (!Preferences.accepts('seekSeconds', seconds)) return;
  seekSeconds.set(seconds);
  save();
}

export function useLongSeekSeconds(seconds: number): void {
  if (!Preferences.accepts('longSeekSeconds', seconds)) return;
  longSeekSeconds.set(seconds);
  save();
}

/** Gives shortcut [action] [keys], taking them from other actions. */
export function useShortcut(action: string, keys: string[]): void {
  setShortcut(action, keys);
  save();
}

/** Puts shortcut [action], or every one with none, back on its keys. */
export function useShortcutReset(action?: string): void {
  if (action) resetShortcut(action);
  else loadShortcuts('');
  save();
}

/** The column beside the video is [width] wide from now on. */
export function useSidePanelWidth(width: number): void {
  if (width === sidePanelWidth()) return;
  sidePanelWidth.set(width);
  save();
}

export function useVolumeStep(percent: number): void {
  if (!Preferences.accepts('volumeStep', percent)) return;
  volumeStep.set(percent);
  save();
}

/** Uses the picture and sound settings from the next video on. */
export function usePlayback(change: {
  hwdec?: string;
  scale?: string;
  deband?: boolean;
  normalization?: string;
}): void {
  const next = {
    hwdec: change.hwdec ?? hwdec(),
    scale: change.scale ?? scale(),
    deband: change.deband ?? deband(),
    normalization: change.normalization ?? normalization(),
  };
  if (!Playback.set(next.hwdec, next.scale, next.deband, next.normalization))
    return;
  hwdec.set(next.hwdec);
  scale.set(next.scale);
  deband.set(next.deband);
  normalization.set(next.normalization);
  if (change.normalization) {
    customAudioFilter.set('');
    applyTuning();
  }
  save();
}

/** Uses frame interpolation, video sync, the volume boost and how far
 * ahead the player reads from the next video on. */
export function usePlaybackMore(change: {
  interpolation?: boolean;
  sync?: string;
  volumeMax?: number;
  cacheSeconds?: number;
  cacheMemoryMb?: number;
}): void {
  const next = {
    interpolation: change.interpolation ?? interpolation(),
    sync: change.sync ?? videoSync(),
    volumeMax: change.volumeMax ?? volumeMax(),
    cacheSeconds: change.cacheSeconds ?? cacheSeconds(),
    cacheMemoryMb: change.cacheMemoryMb ?? cacheMemoryMb(),
  };
  if (
    !Playback.setMore(
      next.interpolation,
      next.sync,
      next.volumeMax,
      next.cacheSeconds,
      next.cacheMemoryMb,
    )
  )
    return;
  interpolation.set(next.interpolation);
  videoSync.set(next.sync);
  volumeMax.set(next.volumeMax);
  cacheSeconds.set(next.cacheSeconds);
  cacheMemoryMb.set(next.cacheMemoryMb);
  save();
}

function applyLook(look: SubtitleLook): boolean {
  return SubtitleStyle.set(
    look.font,
    look.scale,
    look.color,
    look.opacity,
    look.position,
    look.border,
    look.background,
    look.bold,
  );
}

/** Draws the first subtitle as [change] says, on a playing video too. */
export function useSubtitleLook(
  change: Partial<SubtitleLook>,
  preview = false,
): void {
  const next = {...subtitleLook(), ...change};
  if (!applyLook(next)) return;
  subtitleLook.set(next);
  if (!preview) save();
}

/** Shows the second subtitle in [tag] from now on ("" for none). */
export function useSecondLanguage(tag: string): void {
  if (tag.length > 16) return;
  secondLanguage.set(tag);
  save();
}

/** Keeps the pick of subtitle `index` (-1 off) in the watch page's panel, as
 * the first one or the second, for later videos; [shown] is the interface's
 * language. */
export function rememberSubtitle(
  subtitles: {language: string; kind: string}[],
  primary: boolean,
  index: number,
  shown: string,
): void {
  const next = Subtitles.remember(
    subtitles.map(s => s.language),
    subtitles.map(s => s.kind),
    primary,
    index,
    {
      mode: subtitleMode(),
      original: subtitleOriginal(),
      language: subtitleLanguage(),
      second: secondLanguage(),
    },
    shown,
  );
  subtitleMode.set(next.mode as SubtitleMode);
  subtitleOriginal.set(next.original);
  subtitleLanguage.set(next.language);
  secondLanguage.set(next.second);
  save();
}

/** Draws the second subtitle as [change] says, on a playing video too. */
export function useSecondLook(
  change: {
    font?: string;
    color?: number;
    opacity?: number;
  },
  preview = false,
): void {
  const next = {
    font: change.font ?? secondFont(),
    color: change.color ?? secondColor(),
    opacity: change.opacity ?? secondOpacity(),
  };
  if (!SubtitleStyle.setSecondLook(next.font, next.color, next.opacity)) return;
  secondFont.set(next.font);
  secondColor.set(next.color);
  secondOpacity.set(next.opacity);
  // The playing video restyles on a change of the first one's look.
  subtitleLook.set({...subtitleLook()});
  if (!preview) save();
}

/** The default style of both subtitles (`withDefaultSubtitleStyle`). */
export function restoreSubtitleStyle(): void {
  useSecondScale(DEFAULTS.secondaryScale as number);
  useSecondLook({
    font: DEFAULTS.secondaryFont as string,
    color: DEFAULTS.secondaryColor as number,
    opacity: DEFAULTS.secondaryOpacity as number,
  });
  useSubtitleLook({...DEFAULT_SUBTITLE_LOOK});
}

/** Draws the second subtitle at [scale], on a playing video too. */
export function useSecondScale(scale: number, preview = false): void {
  if (!SubtitleStyle.setSecond(scale)) return;
  secondScale.set(scale);
  if (!preview) save();
}

/** The dub's language: the first subtitle language's, else the
 * interface's (`dubLanguage`); empty for the original sound. */
export function dubLanguage(interfaceLanguage: string): string {
  return Preferences.dubLanguage(
    dubbedAudio(),
    subtitleLanguage(),
    interfaceLanguage,
  );
}

export function useUpscaling(tier: string): void {
  if (!Playback.setUpscaling(tier)) return;
  upscaling.set(tier);
  save();
}

/** Sets one of the mouse or progress bar choices [setting] to [id] from
 * [list], and keeps it. */
export function useChoice(
  setting: Signal<string>,
  list: readonly {id: string}[],
  id: string,
): void {
  if (!list.some(item => item.id === id)) return;
  setting.set(id);
  Playback.setCacheMode(cacheMode());
  Network.setIpVersion(ipVersion());
  applyRelays();
  Filters.setVertical(feedVertical());
  save();
}

/** Casts at most [height] tall from now on. */
export function useCastMaxHeight(height: number): void {
  if (!CAST_HEIGHTS.includes(height as 720)) return;
  castMaxHeight.set(height);
  save();
}

/** Casts only the sound from now on, or the picture too. */
export function useCastAudioOnly(on: boolean): void {
  castAudioOnly.set(on);
  save();
}

/** Casts to device [id] in [format] (`ts`, `hls`, `mp4`, `mkv`; empty for
 * Auto). */
export function useCastFormat(id: string, format: string): void {
  const rest = {...castFormats()};
  delete rest[id];
  castFormats.set(format ? {...rest, [id]: format} : rest);
  save();
}

function applyRelays(): void {
  Relays.set(
    playbackSource(),
    pipedServer(),
    invidiousServer(),
    relayFallback(),
  );
}

/** Plays from Piped or Invidious (`kind`): the fastest server, or
 * [server] when given; false when it is no https address. */
export function useRelay(
  kind: 'piped' | 'invidious',
  server?: string,
): boolean {
  const address = server == null ? '' : Relays.normalize(server);
  if (address == null) return false;
  if (server != null)
    (kind === 'piped' ? pipedServer : invidiousServer).set(address);
  playbackSource.set(`${kind}${server == null ? 'Auto' : 'Custom'}`);
  applyRelays();
  save();
  return true;
}

export function useRelayFallback(on: boolean): void {
  relayFallback.set(on);
  applyRelays();
  save();
}

export function useSignInWhenBlocked(on: boolean): void {
  signInWhenBlocked.set(on);
  Account.setSignInWhenBlocked(on);
  save();
}

export function useVolumeBalance(strength: number): void {
  if (!Preferences.accepts('volumeBalance', strength)) return;
  volumeBalance.set(strength);
  save();
}

export function useDubbedAudio(id: string): void {
  if (!DUBBED_AUDIO.some(d => d.id === id)) return;
  dubbedAudio.set(id);
  save();
}

/** Uses the format choices from the next video on. Codecs turned off as
 * Lumtub would go back to its own choice (`withDisabledCodecs`). */
export function useFormats(change: {
  strategy?: string;
  battery?: string;
  disabled?: string[];
  audio?: string;
  hdr?: string;
}): void {
  const chosen = change.disabled
    ? Preferences.ownCodecs(change.disabled, Formats.automatic())
    : codecsChosen();
  const next = {
    strategy: change.strategy ?? strategy(),
    battery: change.battery ?? batteryStrategy(),
    disabled: change.disabled ?? disabledCodecs(),
    audio: change.audio ?? audioQuality(),
    hdr: change.hdr ?? hdr(),
  };
  if (
    !Formats.set(
      next.strategy,
      next.battery,
      !chosen,
      chosen ? next.disabled : [],
      next.audio,
      next.hdr,
    )
  )
    return;
  strategy.set(next.strategy);
  batteryStrategy.set(next.battery);
  codecsChosen.set(chosen);
  disabledCodecs.set(chosen ? next.disabled : []);
  audioQuality.set(next.audio);
  hdr.set(next.hdr);
  formatStatus.set(Formats.status());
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

export function useSubtitleListMode(mode: SubtitleListMode): void {
  subtitleListMode.set(mode);
  save();
}

export function usePlayOrder(order: PlayOrder): void {
  playOrder.set(order);
  save();
}

/** Adds [value] to the speed list; false when it is not a usable speed. */
export function addSpeed(value: number): boolean {
  const next = Preferences.addSpeed(speeds(), value);
  if (!next) return false;
  speeds.set(next);
  save();
  return true;
}

/** Takes [value] off the speed list, unless it is the default or the last. */
export function removeSpeed(value: number): void {
  if (value === defaultSpeed() || speeds().length <= 1) return;
  speeds.set(speeds().filter(s => s !== value));
  save();
}

/** The Flutter app's speed list again, with 1x the default. */
export function resetSpeeds(): void {
  speeds.set([...(DEFAULTS.speeds as number[])]);
  defaultSpeed.set(1);
  save();
}

export function useFeedLength(length: string): void {
  feedLength.set(length);
  save();
}

export function useFeedRefreshMinutes(minutes: number): void {
  if (!FEED_INTERVALS.includes(minutes)) return;
  feedRefreshMinutes.set(minutes);
  save();
}

export function keptPipPlace(): Bounds | undefined {
  const [x, y, width, height] = pipPlace().split(' ').map(Number);
  if (![x, y, width, height].every(Number.isFinite)) return undefined;
  return {origin: {x, y}, size: {width, height}};
}

export function usePipPlace({origin, size}: Bounds): Promise<void> {
  pipPlace.set([origin.x, origin.y, size.width, size.height].join(' '));
  return saved();
}

/** Lights-off darkness [percent], 50 to 98. */
export function useLightsOffDim(percent: number): void {
  if (!Preferences.accepts('lightsOffDim', percent)) return;
  lightsOffDim.set(percent);
  save();
}

export function useDefaultSpeed(value: number): void {
  if (!speeds().includes(value)) return;
  defaultSpeed.set(value);
  save();
}

export function useDefaultQuality(height: number): void {
  defaultQuality.set(height);
  save();
}

export function useMeteredQuality(height: number): void {
  meteredQuality.set(height);
  save();
}

export function useSubtitleMode(mode: SubtitleMode): void {
  subtitleMode.set(mode);
  save();
}

export function useKnownLanguages(codes: string[]): void {
  knownLanguages.set(codes);
  save();
}

/** Settings' "Subtitles in picture in picture" and "… in the mini player". */
export function useSmallSubtitles(change: {
  pip?: boolean;
  mini?: boolean;
}): void {
  if (change.pip !== undefined) pipSubtitles.set(change.pip);
  if (change.mini !== undefined) miniPlayerSubtitles.set(change.mini);
  save();
}

/** The first subtitle in [tag] from now on, or for "original" in the
 * video's own language. */
export function useSubtitleLanguage(tag: string): void {
  subtitleOriginal.set(tag === 'original');
  if (tag !== 'original') subtitleLanguage.set(tag);
  save();
}

/** Uses proxy `mode` (with `address` for "manual"); false, and nothing
 * changed, when the address is not a proxy address. */
/** Uses the encrypted DNS, certificate and post-quantum choices for every
 * connection from now on. */
export function useSecurity(change: {
  dns?: string;
  custom?: string;
  roots?: string;
  quantum?: string;
}): void {
  const next = {
    dns: change.dns ?? dnsServer(),
    custom: change.custom ?? dnsCustomUrl(),
    roots: change.roots ?? certificateRoots(),
    quantum: change.quantum ?? postQuantum(),
  };
  if (!Network.setSecurity(next.dns, next.custom, next.roots, next.quantum))
    return;
  dnsServer.set(next.dns);
  dnsCustomUrl.set(next.custom);
  certificateRoots.set(next.roots);
  postQuantum.set(next.quantum);
  save();
}

export function useProxy(mode: ProxyMode, address = proxyAddress()): boolean {
  const kept = mode === 'manual' ? Network.proxyAddress(address) : address;
  if (kept === null || kept === undefined || !Network.setProxy(mode, kept))
    return false;
  proxyMode.set(mode);
  proxyAddress.set(kept);
  save();
  return true;
}
