// The playback and network settings, kept across runs, as the Flutter app
// keeps them (lib/player_settings.dart): the default speed and quality, the
// subtitles turned on at start and their language, and the proxy. The proxy
// is handed to the Rust side (Network.setProxy) at start and on each change.
import {platform, type Signal, signal, Storage} from 'nsh';
import {
  loadShortcuts,
  resetShortcut,
  savedShortcuts,
  setShortcut,
} from './shortcuts';
import {DURATIONS} from './durations';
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
  Relays,
  SubtitleStyle,
  SystemSettings,
  Translate,
} from 'lumtub-native';

/** The speeds offered at first (lib/player_settings.dart `defaultSpeeds`). */
export const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 3];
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
export const dubbedAudio = signal<string>('original');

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
/** How far ahead the player reads: MiB of memory, and seconds. */
export const CACHE_SIZES = [32, 64, 100, 150, 200, 300, 500];
export const CACHE_TIMES = [10, 30, 60, 120, 300, 600];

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
export const DEFAULT_SUBTITLE_LOOK: SubtitleLook = {
  font: platform.os === 'windows' ? 'Microsoft YaHei' : '',
  scale: 1,
  color: 0xffffff,
  opacity: 1,
  position: 100,
  border: 3,
  background: false,
  bold: false,
};
export const subtitleLook = signal<SubtitleLook>({...DEFAULT_SUBTITLE_LOOK});

export const defaultSpeed = signal(1);
export const defaultQuality = signal(0);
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
export const subtitleMode = signal<SubtitleMode>('off');
/** The codes of the languages the user understands, for 'foreign'; none
 * means the interface's and the first subtitle's (`knownLanguages`). */
export const knownLanguages = signal<string[]>([]);
/** Whether subtitles turn on by themselves at all. */
export const subtitlesOn = (): boolean => subtitleMode() !== 'off';
/** mpv's libass draws the subtitles (it takes styled ones); off, the app
 * draws them with fewer resources (`libassSubtitles`). On, as this build
 * has always drawn them. */
export const libassSubtitles = signal(true);
/** Subtitles show in picture in picture, and in the mini player. */
export const pipSubtitles = signal(true);
export const miniPlayerSubtitles = signal(true);
/** Their language: a tag, or "interface" for the interface language's. */
export const subtitleLanguage = signal('interface');
/** The second subtitle's language, shown above the first: a tag,
 * "interface", "original" (the language spoken) or "" for none. */
export const secondLanguage = signal('interface');
/** The second subtitle's size, times the first one's font. */
export const secondScale = signal(0.8);
export const proxyMode = signal<ProxyMode>('system');
/** The address typed in for the manual proxy. */
export const proxyAddress = signal('');
export const dnsServer = signal<string>('');
/** The DNS-over-HTTPS address typed in for the custom server. */
export const dnsCustomUrl = signal('');
export const certificateRoots = signal<string>('mozilla');
export const postQuantum = signal<string>('prefer');
export const strategy = signal<string>('auto');
export const batteryStrategy = signal<string>('same');
/** The codecs the user turned off; Lumtub's own choice until then
 * (`chosenCodecs` null: VP9 and AV1 off unless decoded in hardware). */
export const disabledCodecs = signal<string[]>([]);
export const codecsChosen = signal(false);
/** What decides the formats now, read again after each change. */
export const formatStatus = signal<FormatStatus>(Formats.status());
export const audioQuality = signal<string>('best');
export const hdr = signal<string>('auto');
/** mpv's `--hwdec`: "no" for software decoding. */
export const hwdec = signal('auto-safe');
export const interpolation = signal(false);
export const videoSync = signal<string>('audio');
export const volumeMax = signal(100);
export const cacheSeconds = signal(60);
export const cacheMemoryMb = signal(100);
export const scale = signal<string>(SCALES[0]);
export const deband = signal(false);
/** 画质增强 (`Upscaling`). */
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
export const upscaling = signal<string>('off');
export const normalization = signal<string>(NORMALIZATIONS[0]);
/** 限制 CA 信任范围: the level (`off`, `core`, `extended`, `all`,
 * `custom`), the person's own list and the countries refused now. */
export const caRestrict = signal('off');
export const caRestrictCustom = signal('');
export const restrictedCountries = signal<string[]>([]);
/** The person's own audio filter, used in place of a preset; empty for none. */
export const customAudioFilter = signal('');
/** The person's own libmpv options in mpv.conf form. */
export const mpvConf = signal('');
/** What the Rust side made of [mpvConf]. */
export const confCheck = signal<ConfCheck>({options: 0, rejected: []});
/** mpv's `--autosync`; 0 is off. */
export const autosync = signal(0);
/** mpv's `--vd-lavc-dr` choices (`directRendering`). */
export const DIRECT_RENDERING = ['auto', 'yes', 'no'] as const;
export type DirectRendering = (typeof DIRECT_RENDERING)[number];
export const directRendering = signal<DirectRendering>('auto');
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
export const picture = signal<number[]>(PICTURE_KEYS.map(() => 0));
/** 跳过静音: silent stretches play at 4×; takes effect on the next video. */
export const skipSilence = signal(false);
/** Whether yt-dlp keeps to IPv4 (`ipVersion`). */
export const IP_VERSIONS = [
  {id: 'auto', name: 'Automatic (default)'},
  {id: 'ipv4', name: 'Always IPv4'},
  {id: 'any', name: 'IPv4 and IPv6'},
] as const;
export const ipVersion = signal<string>('auto');
/** mpv's buffering (`cacheMode`). */
export const CACHE_MODES = [
  {id: 'auto', name: 'Auto (recommended)'},
  {id: 'yes', name: 'Enable'},
  {id: 'no', name: 'Disable'},
] as const;
export const cacheMode = signal<string>('auto');
/** 播放来源 (`PlaybackSource`): YouTube, or Piped / Invidious, the
 * fastest server or a named one. */
export const PLAYBACK_SOURCES = [
  {id: 'pipedAuto', name: 'Piped · Auto-select server'},
  {id: 'pipedCustom', name: 'Piped · Specific server'},
  {id: 'invidiousAuto', name: 'Invidious · Auto-select instance'},
  {id: 'invidiousCustom', name: 'Invidious · Specified instance'},
  {id: 'youtube', name: 'Connect to YouTube directly (default)'},
] as const;
export const playbackSource = signal<string>('youtube');
export const pipedServer = signal('');
export const invidiousServer = signal('');
/** Whether Piped and Invidious step in when YouTube refuses (`relayFallback`). */
export const relayFallback = signal(true);
/** Whether a video YouTube asks a bot check for is asked again with the sign-in (`signInWhenBlocked`). */
export const signInWhenBlocked = signal(false);
/** Following or unfollowing a channel also subscribes or unsubscribes on the signed-in account (`syncFollowToYoutube`). */
export const syncFollowToYoutube = signal(true);
/** Videos watched are also added to the account's YouTube watch history, with the browser sign-in (`syncHistoryToYoutube`). */
export const syncHistoryToYoutube = signal(false);
/** The bell shows how many YouTube notifications are new (`bellCount`). */
export const bellCount = signal(true);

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
export const wheelGesture = signal<string>('off');
export const rightClick = signal<string>('fillWindow');
export const middleClick = signal<string>('off');
export const smallPlayerSwipe = signal<string>('adjust');
export const progressLine = signal<string>('always');
/** The "Most replayed" curve above the progress bar. */
export const showHeatmap = signal(true);

/** 音量平衡: 0 (off) to 100 %, in tens. */
export const VOLUME_BALANCES = Array.from({length: 11}, (_, i) => i * 10);
export const volumeBalance = signal(0);
/** The audio output device, mpv's `audio-device`; `auto` for the system's. */
export const audioDevice = signal('auto');
/** How far the sound is moved against the picture, in milliseconds. */
export const audioDelayMs = signal(0);
/** The volume a video starts at, 0 to 100. */
export const defaultVolume = signal(100);
export const playOrder = signal<PlayOrder>('pause');
/** What the subtitle list shows while both subtitles are on
 * (`SubtitleListMode`), with each one's name. */
export const SUBTITLE_LIST_MODES = [
  {id: 'firstOver', name: 'Both, first subtitle on top'},
  {id: 'secondOver', name: 'Both, second subtitle on top'},
  {id: 'first', name: 'First subtitle only'},
  {id: 'second', name: 'Second subtitle only'},
] as const;
export type SubtitleListMode = (typeof SUBTITLE_LIST_MODES)[number]['id'];
export const subtitleListMode = signal<SubtitleListMode>('firstOver');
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
export const controlsHide = signal(3);
/** Space, the arrow keys, F and the rest work on the watch page. */
export const keyboardControls = signal(true);
/** How far the arrow keys seek, 1 to 30 seconds. */
export const seekSeconds = signal(5);
/** How far J and L seek, 5 to 120 seconds. */
export const longSeekSeconds = signal(10);
/** How much the arrow keys change the volume, 1 to 20 %. */
export const volumeStep = signal(5);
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
const SPONSOR_IDS: readonly string[] = SPONSOR_CATEGORIES.map(c => c.id);
/** SponsorBlock skips the parts its users marked; off by default. */
/** How much goes into Lumtub's log (`LogLevel`): `off`, `error`, `warn`,
 * `info` (the default) or `debug`. */
export const LOG_LEVELS = ['off', 'error', 'warn', 'info', 'debug'] as const;
export type LogLevel = (typeof LOG_LEVELS)[number];
export const logLevel = signal<LogLevel>('info');
/** The close button and minimizing hide the window to the tray. */
export const closeToTray = signal(false);
export const minimizeToTray = signal(false);
export const sponsorBlock = signal(false);
/** Says what was skipped, over the picture. */
export const sponsorNotice = signal(true);
/** Downloads leave the segments out. */
export const sponsorCut = signal(false);
export const sponsorCategories = signal<string[]>([
  'sponsor',
  'selfpromo',
  'interaction',
]);
/** Return YouTube Dislike's estimate shows on the watch page; off by
 * default, as it is sent the video's id. */
export const showDislikes = signal(false);
/** yt-dlp and Deno are checked for newer releases once a day. */
export const autoCheckUpdates = signal(true);
/** New versions of Lumtub download in the background and install when it
 * closes. */
export const autoUpdateApp = signal(true);
/** Home shows "For you", "Continue watching", "Recently watched". */
export const homeFeed = signal(true);
/** Where "For you" comes from (`FeedSource`); signed out it is always
 * picked on this device. */
export const FEED_SOURCES = [
  {id: 'mixed', name: 'Lumtub and YouTube'},
  {id: 'youtube', name: 'YouTube only'},
  {id: 'local', name: 'Lumtub only'},
] as const;
export const feedSource = signal<string>('mixed');
/** How much "For you" shows Shorts (`FeedLevel`). */
export const FEED_LEVELS = [
  {id: 'off', name: 'Any'},
  {id: 'reduce', name: 'Fewer'},
  {id: 'drop', name: "Don't recommend"},
] as const;
export const feedShorts = signal<string>('reduce');
/** How much "For you" shows vertical videos; Don't recommend also takes
 * them out of Explore, told by their thumbnails. */
export const feedVertical = signal<string>('reduce');
/** How far the AI filter goes (`AiFilterMode`). */
export const AI_FILTERS = [
  {id: 'off', name: 'Close'},
  {id: 'labeled', name: 'Hide videos YouTube labels as made with AI'},
  {id: 'labeledAndList', name: 'Also hide known AI content-farm channels'},
] as const;
export const aiFilter = signal<string>('off');
/** Whether "For you" is gathered again at launch and once it is half an
 * hour old (`homeAutoRefresh`). */
export const homeAutoRefresh = signal(true);
export const homeContinue = signal(false);
export const homeRecent = signal(false);
/** Focus mode: no videos on Home, only search. */
export const focusHome = signal(false);
/** The watch page shows what plays next and the comments. */
export const showRelated = signal(true);
export const showComments = signal(true);
/** A video starts playing as soon as it opens. */
export const autoPlay = signal(true);
/** Full screen when a video starts playing, and left when it ends with
 * nothing next. */
export const autoFullscreen = signal(false);
export const exitFullscreenOnEnd = signal(false);
/** The watch page shows the whole description at first. */
export const expandDescription = signal(false);
/** Where each video stopped is remembered (Privacy settings). */
export const recordProgress = signal(true);
/** An unfinished video opens where it stopped. */
export const resumePlayback = signal(true);
/** The speeds the player's speed menu offers, lowest first. */
export const speeds = signal<number[]>([...SPEEDS]);
/** Lights off while the video plays, on again when it pauses. */
export const autoLightsOff = signal(false);
/** How dark lights off makes the rest of the window, in percent. */
export const lightsOffDim = signal(85);
/** Darkness steps offered, in percent (50 to 98, as the Flutter app). */
export const LIGHTS_OFF_DIMS = [50, 60, 70, 75, 80, 85, 90, 95, 98];
/** Pauses on minimize and plays again when the window comes back. */
export const pauseOnMinimize = signal(false);
/** Decodes no picture while the window is minimized. */
export const audioOnlyInBackground = signal(false);
/** Phones and tablets: going home while a video plays on the watch page
 * keeps it in the system's picture in picture; otherwise its sound plays
 * on in the background. */
export const pipOnLeave = signal(false);
/** Android: the screen switches to a refresh rate that fits the video. */
export const matchFrameRate = signal(true);
/** iOS: other apps' sound plays on with the video, and Lumtub stays off the
 * Lock Screen. */
export const mixWithOthers = signal(false);
/** Each channel plays at the speed and volume last chosen on it. */
export const rememberChannelPlayback = signal(false);
/** Opening Subscriptions reads the feed again once the interval passed. */
export const feedAutoRefresh = signal(true);
/** Minutes before the feed is read again on opening Subscriptions. */
export const feedRefreshMinutes = signal(10);
export const FEED_INTERVALS = [5, 10, 30, 60, 180];
/** The length of videos Subscriptions shows (`AppPreferences.feedLength`),
 * one of `DURATIONS`. */
export const feedLength = signal('any');
/** Watched videos and searches are written down. */
export const recordHistory = signal(true);
/** The text typed in a search box is sent to YouTube for suggestions. */
export const searchSuggestions = signal(false);
/** Leaving the watch page keeps the video playing in a small player. */
export const miniPlayer = signal(true);
/** DeArrow's titles and thumbnails in place of YouTube's. */
export const deArrowTitles = signal(false);
export const deArrowThumbnails = signal(false);
/** Watch later loses a video once it played to its end. */
export const watchLaterAutoRemove = signal(true);
/** Which messages of a live chat show (`ChatView`). */
export const CHAT_VIEWS = [
  {id: 'top', name: 'Top chat'},
  {id: 'all', name: 'All messages'},
] as const;
export const chatView = signal<string>('top');
/** How the playlists are ordered after Favorites and Watch later
 * (`PlaylistOrder`). */
export const PLAYLIST_ORDERS = [
  {id: 'manual', name: 'Custom order'},
  {id: 'name', name: 'Name'},
  {id: 'created', name: 'Recently created'},
  {id: 'size', name: 'Most videos'},
] as const;
export const playlistOrder = signal<string>('manual');
/** How the videos of one list are ordered (`VideoOrder`). */
export const VIDEO_ORDERS = [
  {id: 'added', name: 'Order added'},
  {id: 'duration', name: 'Length'},
  {id: 'title', name: 'Title'},
] as const;
/** The order chosen for a list, by its id; lists left out are as added. */
export const videoOrders = signal<Record<string, string>>({});
/** The lists shown last to first. */
export const reversedPlaylists = signal<string[]>([]);
/** How the subscription groups are ordered (`GroupOrder`). */
export const GROUP_ORDERS = [
  {id: 'manual', name: 'Custom order'},
  {id: 'name', name: 'Name'},
  {id: 'size', name: 'Most channels'},
  {id: 'recent', name: 'Newest video first'},
] as const;
export const groupOrder = signal<string>('manual');
/** How the followed channels are ordered on Subscriptions (`ChannelOrder`). */
export const CHANNEL_ORDERS = [
  {id: 'recent', name: 'Newest video first'},
  {id: 'name', name: 'Name'},
  {id: 'followed', name: 'Recently followed'},
  {id: 'watched', name: 'Most watched'},
] as const;
export const channelOrder = signal<string>('recent');
/** Super Chats show in their amount's colour and pinned on top. */
export const superChatHighlights = signal(true);
/** The tallest picture cast to a TV (`AppPreferences.castMaxHeight`). */
export const CAST_HEIGHTS = [720, 1080, 1440, 2160, 4320] as const;
export const castMaxHeight = signal<number>(1080);
/** 仅音频: cast only the sound, whatever the device; a speaker gets it
 * alone anyway (`AppPreferences.castAudioOnly`). */
export const castAudioOnly = signal(false);
/** The format cast to each device, by its id (`castFormats`); a device
 * left out is cast in Auto. */
export const castFormats = signal<Record<string, string>>({});
/** 翻译: the target language's code, "" for the interface language's. */
export const translateLanguage = signal('');
/** The service's settings as the Flutter app keeps them
 * (`TranslationConfig`), defaults filled by the Rust side. */
export const translationConfig = signal<Record<string, unknown>>(
  JSON.parse(Translate.config()) as Record<string, unknown>,
);
/** Translated subtitles come from the chosen service, not YouTube's. */
export const subtitlesByService = signal(false);
/** Comments, posts and live chat in other languages are translated. */
export const immersiveTranslation = signal(false);
/** Into which language, "" for the target language. */
export const immersiveLanguage = signal('');
/** How titles in lists are translated (`TitleTranslation`). */
export const TITLE_TRANSLATIONS = [
  {id: 'off', name: 'Close'},
  {id: 'replace', name: 'Translation replaces the title'},
  {id: 'translationFirst', name: 'Translation above, original below'},
  {id: 'originalFirst', name: 'Original above, translation below'},
] as const;
export const titleTranslation = signal<string>('replace');
/** The languages left untranslated besides the target. */
export const neverTranslate = signal<string[]>([]);
/** The translation shows with its original, under it unless first. */
export const bilingualTranslation = signal(true);
export const translationFirst = signal(false);
/** How a translation under its original looks (`TranslationStyle`). */
export const TRANSLATION_STYLES = [
  {id: 'quote', name: 'Quote bar'},
  {id: 'plain', name: 'Plain'},
  {id: 'highlight', name: 'Highlighted'},
  {id: 'underline', name: 'Dashed underline'},
  {id: 'box', name: 'Dashed box'},
  {id: 'blur', name: 'Blurred (hover to reveal)'},
] as const;
export const translationStyle = signal<string>('quote');
export const skipSameLanguage = signal(true);
export const chineseAsOne = signal(true);
/** A running screen reader says each new subtitle line. */
export const speakSubtitles = signal(false);
/** 学习模式: subtitle words can be tapped for their meanings. */
export const learningMode = signal(true);
/** 每句说完暂停: playback pauses as each subtitle line ends. */
export const pauseEachLine = signal(false);
/** The system's closed captions were seen on once (`systemCaptionsSeen`). */
const systemCaptionsSeen = signal(false);
/** What the words' colours mean is told under the learning drawer's lists, until closed. */
export const learningLegend = signal(true);
/** 模糊翻译: the second subtitle is blurred until pointed at or pressed. */
export const blurSecondary = signal(false);
/** The described sound track plays where a video has one. */
export const audioDescription = signal(false);

/** 弹幕: the chat flying across the picture (`DanmakuSettings`). */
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
export const DANMAKU_AREAS = [
  {value: 0.25, name: 'Top quarter'},
  {value: 0.5, name: 'Top half'},
  {value: 1, name: 'Fullscreen'},
] as const;
export const DEFAULT_DANMAKU: DanmakuLook = {
  enabled: false,
  opacity: 0.85,
  size: 52,
  seconds: 16,
  area: 0.5,
  paid: true,
  comments: true,
};
export const danmaku = signal<DanmakuLook>({...DEFAULT_DANMAKU});

const KEY = 'preferences';

interface Kept {
  defaultSpeed?: number;
  defaultQuality?: number;
  /** Before the mode: on meant any subtitle, auto-generated included. */
  subtitlesOn?: boolean;
  subtitleMode?: string;
  libassSubtitles?: boolean;
  knownLanguages?: string[];
  pipSubtitles?: boolean;
  miniPlayerSubtitles?: boolean;
  subtitleLanguage?: string;
  proxyMode?: ProxyMode;
  proxyAddress?: string;
  dnsServer?: string;
  dnsCustomUrl?: string;
  certificateRoots?: string;
  postQuantum?: string;
  caRestrict?: string;
  caRestrictCustom?: string;
  strategy?: string;
  disabledCodecs?: unknown;
  dubbedAudio?: string;
  batteryStrategy?: string;
  audioQuality?: string;
  hdr?: string;
  hwdec?: string;
  interpolation?: boolean;
  videoSync?: string;
  volumeMax?: number;
  cacheSeconds?: number;
  cacheMemoryMb?: number;
  subtitleFont?: string;
  subtitleScale?: number;
  subtitleColor?: number;
  subtitleOpacity?: number;
  subtitlePosition?: number;
  subtitleBorder?: number;
  subtitleBackground?: boolean;
  subtitleBold?: boolean;
  secondarySubtitleLanguageV2?: string;
  secondaryScale?: number;
  scale?: string;
  deband?: boolean;
  upscaling?: string;
  audioFilter?: string;
  mpvConf?: string;
  autosync?: number;
  directRendering?: string;
  picture?: unknown;
  audioDelayMs?: number;
  audioDevice?: string;
  skipSilence?: boolean;
  volumeBalance?: number;
  wheelGesture?: string;
  ipVersion?: string;
  cacheMode?: string;
  playbackSourceV2?: string;
  pipedServer?: string;
  invidiousServer?: string;
  relayFallback?: boolean;
  signInWhenBlocked?: boolean;
  syncFollowToYoutube?: boolean;
  syncHistoryToYoutube?: boolean;
  bellCount?: boolean;
  rightClick?: string;
  middleClick?: string;
  smallPlayerSwipe?: string;
  progressLine?: string;
  showHeatmap?: boolean;
  defaultVolume?: number;
  playOrder?: string;
  subtitleListMode?: string;
  autoPlay?: boolean;
  speeds?: unknown;
  autoLightsOff?: boolean;
  lightsOffDim?: number;
  pauseOnMinimize?: boolean;
  audioOnlyInBackground?: boolean;
  pipOnLeave?: boolean;
  matchFrameRate?: boolean;
  mixWithOthers?: boolean;
  rememberChannelPlayback?: boolean;
  watchLaterAutoRemove?: boolean;
  deArrowTitles?: boolean;
  miniPlayer?: boolean;
  feedAutoRefresh?: boolean;
  feedRefreshMinutes?: number;
  feedLength?: string;
  recordHistory?: boolean;
  searchSuggestions?: boolean;
  deArrowThumbnails?: boolean;
  autoFullscreen?: boolean;
  exitFullscreenOnEnd?: boolean;
  expandDescription?: boolean;
  recordProgress?: boolean;
  resumePlayback?: boolean;
  controlsHideSeconds?: number;
  keyboardShortcuts?: boolean;
  seekSeconds?: number;
  longSeekSeconds?: number;
  shortcutKeys?: unknown;
  volumeStep?: number;
  homeShowRecommended?: boolean;
  feedSource?: string;
  feedShorts?: string;
  feedVertical?: string;
  aiFilter?: string;
  homeAutoRefresh?: boolean;
  homeShowContinue?: boolean;
  homeShowRecent?: boolean;
  focusHideHome?: boolean;
  showRelated?: boolean;
  focusHideComments?: boolean;
  closeToTray?: boolean;
  minimizeToTray?: boolean;
  logLevel?: string;
  sponsorBlock?: boolean;
  sponsorNotice?: boolean;
  sponsorCut?: boolean;
  sponsorCategories?: unknown;
  returnDislike?: boolean;
  autoCheckUpdates?: boolean;
  autoUpdateApp?: boolean;
  chatView?: string;
  superChatHighlights?: boolean;
  playlistOrder?: string;
  videoOrders?: unknown;
  reversedPlaylists?: unknown;
  groupOrder?: string;
  channelOrder?: string;
  castMaxHeight?: number;
  castAudioOnly?: boolean;
  castFormats?: unknown;
  danmaku?: unknown;
  speakSubtitles?: boolean;
  learningMode?: boolean;
  pauseEachLine?: boolean;
  systemCaptionsSeen?: boolean;
  blurSecondary?: boolean;
  learningLegend?: boolean;
  audioDescription?: boolean;
  translateLanguage?: string;
  translateLanguageV2?: string;
  translation?: unknown;
  subtitlesByService?: boolean;
  immersiveTranslation?: boolean;
  immersiveLanguage?: string;
  titleTranslation?: string;
  neverTranslate?: unknown;
  bilingualTranslation?: boolean;
  translationFirst?: boolean;
  translationStyle?: string;
  skipSameLanguage?: boolean;
  chineseAsOne?: boolean;
}

function save(): void {
  void Storage.setItem(KEY, JSON.stringify(keptNow()));
}

/** The settings as they are kept. */
function keptNow(): Kept {
  return {
    defaultSpeed: defaultSpeed(),
    defaultQuality: defaultQuality(),
    subtitleMode: subtitleMode(),
    libassSubtitles: libassSubtitles(),
    knownLanguages: knownLanguages(),
    pipSubtitles: pipSubtitles(),
    miniPlayerSubtitles: miniPlayerSubtitles(),
    subtitleLanguage: subtitleLanguage(),
    proxyMode: proxyMode(),
    proxyAddress: proxyAddress(),
    dnsServer: dnsServer(),
    dnsCustomUrl: dnsCustomUrl(),
    certificateRoots: certificateRoots(),
    postQuantum: postQuantum(),
    caRestrict: caRestrict(),
    caRestrictCustom: caRestrictCustom(),
    strategy: strategy(),
    disabledCodecs: codecsChosen() ? disabledCodecs() : undefined,
    batteryStrategy: batteryStrategy(),
    dubbedAudio: dubbedAudio(),
    audioQuality: audioQuality(),
    hdr: hdr(),
    hwdec: hwdec(),
    interpolation: interpolation(),
    videoSync: videoSync(),
    volumeMax: volumeMax(),
    cacheSeconds: cacheSeconds(),
    cacheMemoryMb: cacheMemoryMb(),
    subtitleFont: subtitleLook().font,
    subtitleScale: subtitleLook().scale,
    subtitleColor: subtitleLook().color,
    subtitleOpacity: subtitleLook().opacity,
    subtitlePosition: subtitleLook().position,
    subtitleBorder: subtitleLook().border,
    subtitleBackground: subtitleLook().background,
    subtitleBold: subtitleLook().bold,
    secondarySubtitleLanguageV2: secondLanguage(),
    secondaryScale: secondScale(),
    scale: scale(),
    deband: deband(),
    upscaling: upscaling(),
    audioFilter: customAudioFilter() || normalization(),
    mpvConf: mpvConf(),
    autosync: autosync(),
    directRendering: directRendering(),
    picture: Object.fromEntries(
      PICTURE_KEYS.map((key, i) => [key, picture()[i]]).filter(
        ([, v]) => v !== 0,
      ),
    ),
    audioDelayMs: audioDelayMs(),
    audioDevice: audioDevice(),
    skipSilence: skipSilence(),
    volumeBalance: volumeBalance(),
    wheelGesture: wheelGesture(),
    ipVersion: ipVersion(),
    cacheMode: cacheMode(),
    playbackSourceV2: playbackSource(),
    pipedServer: pipedServer(),
    invidiousServer: invidiousServer(),
    relayFallback: relayFallback(),
    signInWhenBlocked: signInWhenBlocked(),
    syncFollowToYoutube: syncFollowToYoutube(),
    syncHistoryToYoutube: syncHistoryToYoutube(),
    bellCount: bellCount(),
    rightClick: rightClick(),
    smallPlayerSwipe: smallPlayerSwipe(),
    middleClick: middleClick(),
    progressLine: progressLine(),
    showHeatmap: showHeatmap(),
    defaultVolume: defaultVolume(),
    playOrder: playOrder(),
    subtitleListMode: subtitleListMode(),
    autoPlay: autoPlay(),
    speeds: speeds(),
    autoLightsOff: autoLightsOff(),
    lightsOffDim: lightsOffDim(),
    pauseOnMinimize: pauseOnMinimize(),
    audioOnlyInBackground: audioOnlyInBackground(),
    pipOnLeave: pipOnLeave(),
    matchFrameRate: matchFrameRate(),
    mixWithOthers: mixWithOthers(),
    rememberChannelPlayback: rememberChannelPlayback(),
    watchLaterAutoRemove: watchLaterAutoRemove(),
    deArrowTitles: deArrowTitles(),
    miniPlayer: miniPlayer(),
    feedAutoRefresh: feedAutoRefresh(),
    feedRefreshMinutes: feedRefreshMinutes(),
    feedLength: feedLength(),
    recordHistory: recordHistory(),
    searchSuggestions: searchSuggestions(),
    deArrowThumbnails: deArrowThumbnails(),
    autoFullscreen: autoFullscreen(),
    exitFullscreenOnEnd: exitFullscreenOnEnd(),
    expandDescription: expandDescription(),
    recordProgress: recordProgress(),
    resumePlayback: resumePlayback(),
    controlsHideSeconds: controlsHide(),
    keyboardShortcuts: keyboardControls(),
    seekSeconds: seekSeconds(),
    longSeekSeconds: longSeekSeconds(),
    shortcutKeys: JSON.parse(savedShortcuts() || '{}') as unknown,
    volumeStep: volumeStep(),
    homeShowRecommended: homeFeed(),
    feedSource: feedSource(),
    feedShorts: feedShorts(),
    feedVertical: feedVertical(),
    aiFilter: aiFilter(),
    homeAutoRefresh: homeAutoRefresh(),
    homeShowContinue: homeContinue(),
    homeShowRecent: homeRecent(),
    focusHideHome: focusHome(),
    showRelated: showRelated(),
    focusHideComments: !showComments(),
    closeToTray: closeToTray(),
    minimizeToTray: minimizeToTray(),
    logLevel: logLevel(),
    sponsorBlock: sponsorBlock(),
    sponsorNotice: sponsorNotice(),
    sponsorCut: sponsorCut(),
    sponsorCategories: sponsorCategories(),
    returnDislike: showDislikes(),
    autoCheckUpdates: autoCheckUpdates(),
    autoUpdateApp: autoUpdateApp(),
    chatView: chatView(),
    superChatHighlights: superChatHighlights(),
    playlistOrder: playlistOrder(),
    videoOrders: videoOrders(),
    reversedPlaylists: reversedPlaylists(),
    groupOrder: groupOrder(),
    channelOrder: channelOrder(),
    castMaxHeight: castMaxHeight(),
    castAudioOnly: castAudioOnly(),
    castFormats: castFormats(),
    danmaku: {...danmaku(), version: 4},
    speakSubtitles: speakSubtitles(),
    learningMode: learningMode(),
    pauseEachLine: pauseEachLine(),
    systemCaptionsSeen: systemCaptionsSeen(),
    blurSecondary: blurSecondary(),
    learningLegend: learningLegend(),
    audioDescription: audioDescription(),
    translateLanguageV2: translateLanguage(),
    translation: translationConfig(),
    subtitlesByService: subtitlesByService(),
    immersiveTranslation: immersiveTranslation(),
    immersiveLanguage: immersiveLanguage(),
    titleTranslation: titleTranslation(),
    neverTranslate: neverTranslate(),
    bilingualTranslation: bilingualTranslation(),
    translationFirst: translationFirst(),
    translationStyle: translationStyle(),
    skipSameLanguage: skipSameLanguage(),
    chineseAsOne: chineseAsOne(),
  };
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
  // A TV starts with learning off and its parts hidden
  // (`AppPreferences.tv`, docs/TV.md section 5).
  if (tv()) learningMode.set(false);
  applyKept(kept);
  followSystemCaptions();
}

/** Closed captions turned on in the system turn subtitles on the first time
 * the app sees it; a later choice here is left alone
 * (`_followSystemCaptions`). */
function followSystemCaptions(): void {
  if (systemCaptionsSeen() || !SystemSettings.access().captions) return;
  systemCaptionsSeen.set(true);
  if (subtitleMode() === 'off') subtitleMode.set('always');
  save();
}

/** Takes the settings [kept] holds and hands them to the Rust side. */
function applyKept(kept: Kept): void {
  if (typeof kept.defaultSpeed === 'number' && usableSpeed(kept.defaultSpeed))
    defaultSpeed.set(kept.defaultSpeed);
  if (
    typeof kept.defaultQuality === 'number' &&
    QUALITY_HEIGHTS.includes(kept.defaultQuality)
  )
    defaultQuality.set(kept.defaultQuality);
  if (SUBTITLE_MODES.includes(kept.subtitleMode as SubtitleMode))
    subtitleMode.set(kept.subtitleMode as SubtitleMode);
  else if (typeof kept.subtitlesOn === 'boolean')
    subtitleMode.set(kept.subtitlesOn ? 'always' : 'off');
  if (typeof kept.libassSubtitles === 'boolean')
    libassSubtitles.set(kept.libassSubtitles);
  if (Array.isArray(kept.knownLanguages))
    knownLanguages.set(
      kept.knownLanguages.filter(c => typeof c === 'string').slice(0, 200),
    );
  if (typeof kept.pipSubtitles === 'boolean')
    pipSubtitles.set(kept.pipSubtitles);
  if (typeof kept.miniPlayerSubtitles === 'boolean')
    miniPlayerSubtitles.set(kept.miniPlayerSubtitles);
  if (
    typeof kept.subtitleLanguage === 'string' &&
    kept.subtitleLanguage.length <= 16
  )
    subtitleLanguage.set(kept.subtitleLanguage);
  if (
    kept.proxyMode === 'system' ||
    kept.proxyMode === 'none' ||
    kept.proxyMode === 'manual'
  )
    proxyMode.set(kept.proxyMode);
  if (typeof kept.proxyAddress === 'string' && kept.proxyAddress.length <= 300)
    proxyAddress.set(kept.proxyAddress);
  const ids = (list: readonly {id: string}[]) => list.map(item => item.id);
  if (ids(DNS_SERVERS).includes(kept.dnsServer ?? '-'))
    dnsServer.set(kept.dnsServer!);
  if (typeof kept.dnsCustomUrl === 'string' && kept.dnsCustomUrl.length <= 300)
    dnsCustomUrl.set(kept.dnsCustomUrl);
  if (ids(ROOTS).includes(kept.certificateRoots ?? ''))
    certificateRoots.set(kept.certificateRoots!);
  if (ids(QUANTUM).includes(kept.postQuantum ?? ''))
    postQuantum.set(kept.postQuantum!);
  if (ids(STRATEGIES).includes(kept.strategy ?? ''))
    strategy.set(kept.strategy!);
  if (Array.isArray(kept.disabledCodecs)) {
    disabledCodecs.set(
      ids(CODECS).filter(c => (kept.disabledCodecs as unknown[]).includes(c)),
    );
    codecsChosen.set(true);
  }
  if (ids(BATTERY_STRATEGIES).includes(kept.batteryStrategy ?? ''))
    batteryStrategy.set(kept.batteryStrategy!);
  if (ids(DUBBED_AUDIO).includes(kept.dubbedAudio ?? ''))
    dubbedAudio.set(kept.dubbedAudio!);
  if (ids(AUDIO_QUALITIES).includes(kept.audioQuality ?? ''))
    audioQuality.set(kept.audioQuality!);
  if (ids(HDR_CHOICES).includes(kept.hdr ?? '')) hdr.set(kept.hdr!);
  if (ids(DECODERS).includes(kept.hwdec ?? '')) hwdec.set(kept.hwdec!);
  if (typeof kept.interpolation === 'boolean')
    interpolation.set(kept.interpolation);
  if (ids(SYNCS).includes(kept.videoSync ?? '')) videoSync.set(kept.videoSync!);
  if (VOLUME_MAXES.includes(kept.volumeMax ?? -1))
    volumeMax.set(kept.volumeMax!);
  if (CACHE_TIMES.includes(kept.cacheSeconds ?? -1))
    cacheSeconds.set(kept.cacheSeconds!);
  if (CACHE_SIZES.includes(kept.cacheMemoryMb ?? -1))
    cacheMemoryMb.set(kept.cacheMemoryMb!);
  const look: SubtitleLook = {
    font:
      typeof kept.subtitleFont === 'string'
        ? kept.subtitleFont
        : DEFAULT_SUBTITLE_LOOK.font,
    scale: kept.subtitleScale ?? DEFAULT_SUBTITLE_LOOK.scale,
    color: kept.subtitleColor ?? DEFAULT_SUBTITLE_LOOK.color,
    opacity: kept.subtitleOpacity ?? DEFAULT_SUBTITLE_LOOK.opacity,
    position: kept.subtitlePosition ?? DEFAULT_SUBTITLE_LOOK.position,
    border: kept.subtitleBorder ?? DEFAULT_SUBTITLE_LOOK.border,
    background: kept.subtitleBackground ?? DEFAULT_SUBTITLE_LOOK.background,
    bold: kept.subtitleBold ?? DEFAULT_SUBTITLE_LOOK.bold,
  };
  if (applyLook(look)) subtitleLook.set(look);
  else applyLook(subtitleLook());
  if (
    typeof kept.secondarySubtitleLanguageV2 === 'string' &&
    kept.secondarySubtitleLanguageV2.length <= 16
  )
    secondLanguage.set(kept.secondarySubtitleLanguageV2);
  if (
    typeof kept.secondaryScale === 'number' &&
    SubtitleStyle.setSecond(kept.secondaryScale)
  )
    secondScale.set(kept.secondaryScale);
  if ((SCALES as readonly string[]).includes(kept.scale ?? ''))
    scale.set(kept.scale!);
  if (typeof kept.deband === 'boolean') deband.set(kept.deband);
  if (ids(UPSCALINGS).includes(kept.upscaling ?? ''))
    upscaling.set(kept.upscaling!);
  if ((NORMALIZATIONS as readonly string[]).includes(kept.audioFilter ?? '-'))
    normalization.set(kept.audioFilter!);
  else if (
    typeof kept.audioFilter === 'string' &&
    PlayerTuning.filterUsable(kept.audioFilter)
  )
    customAudioFilter.set(kept.audioFilter.trim());
  if (typeof kept.mpvConf === 'string' && kept.mpvConf.length <= 200000)
    mpvConf.set(kept.mpvConf);
  if (whole(kept.autosync, 0, 100)) autosync.set(kept.autosync);
  if (
    (DIRECT_RENDERING as readonly string[]).includes(kept.directRendering ?? '')
  )
    directRendering.set(kept.directRendering as DirectRendering);
  if (typeof kept.picture === 'object' && kept.picture !== null) {
    const saved = kept.picture as Record<string, unknown>;
    picture.set(
      PICTURE_KEYS.map((key, i) =>
        whole(saved[key], -PICTURE_LIMITS[i], PICTURE_LIMITS[i])
          ? (saved[key] as number)
          : 0,
      ),
    );
  }
  if (whole(kept.audioDelayMs, -5000, 5000))
    audioDelayMs.set(kept.audioDelayMs);
  if (typeof kept.skipSilence === 'boolean') skipSilence.set(kept.skipSilence);
  if (VOLUME_BALANCES.includes(kept.volumeBalance ?? -1))
    volumeBalance.set(kept.volumeBalance!);
  for (const [setting, list, value] of [
    [wheelGesture, WHEEL_GESTURES, kept.wheelGesture],
    [rightClick, RIGHT_CLICKS, kept.rightClick],
    [middleClick, MIDDLE_CLICKS, kept.middleClick],
    [smallPlayerSwipe, SMALL_PLAYER_SWIPES, kept.smallPlayerSwipe],
    [progressLine, PROGRESS_LINES, kept.progressLine],
    [ipVersion, IP_VERSIONS, kept.ipVersion],
    [cacheMode, CACHE_MODES, kept.cacheMode],
    [playbackSource, PLAYBACK_SOURCES, kept.playbackSourceV2],
    [feedSource, FEED_SOURCES, kept.feedSource],
    [feedShorts, FEED_LEVELS, kept.feedShorts],
    [feedVertical, FEED_LEVELS, kept.feedVertical],
    [aiFilter, AI_FILTERS, kept.aiFilter],
    [chatView, CHAT_VIEWS, kept.chatView],
    [playlistOrder, PLAYLIST_ORDERS, kept.playlistOrder],
    [groupOrder, GROUP_ORDERS, kept.groupOrder],
    [channelOrder, CHANNEL_ORDERS, kept.channelOrder],
    [titleTranslation, TITLE_TRANSLATIONS, kept.titleTranslation],
    [translationStyle, TRANSLATION_STYLES, kept.translationStyle],
  ] as const) {
    if (ids(list).includes(value ?? '')) setting.set(value!);
  }
  if (CAST_HEIGHTS.includes(kept.castMaxHeight as 720))
    castMaxHeight.set(kept.castMaxHeight!);
  castAudioOnly.set(kept.castAudioOnly === true);
  if (
    typeof kept.castFormats === 'object' &&
    kept.castFormats !== null &&
    !Array.isArray(kept.castFormats)
  ) {
    castFormats.set(
      Object.fromEntries(
        Object.entries(kept.castFormats).filter(
          (e): e is [string, string] => typeof e[1] === 'string',
        ),
      ),
    );
  }
  if (
    typeof kept.videoOrders === 'object' &&
    kept.videoOrders !== null &&
    !Array.isArray(kept.videoOrders)
  ) {
    videoOrders.set(
      Object.fromEntries(
        Object.entries(kept.videoOrders).filter(
          (e): e is [string, string] =>
            VIDEO_ORDERS.some(order => order.id === e[1]) && e[1] !== 'added',
        ),
      ),
    );
  }
  if (Array.isArray(kept.reversedPlaylists))
    reversedPlaylists.set(
      kept.reversedPlaylists.filter(
        (id): id is string => typeof id === 'string',
      ),
    );
  if (typeof kept.showHeatmap === 'boolean') showHeatmap.set(kept.showHeatmap);
  pipedServer.set(Relays.normalize(String(kept.pipedServer ?? '')) ?? '');
  invidiousServer.set(
    Relays.normalize(String(kept.invidiousServer ?? '')) ?? '',
  );
  if (typeof kept.relayFallback === 'boolean')
    relayFallback.set(kept.relayFallback);
  if (typeof kept.signInWhenBlocked === 'boolean')
    signInWhenBlocked.set(kept.signInWhenBlocked);
  Account.setSignInWhenBlocked(signInWhenBlocked());
  if (typeof kept.syncFollowToYoutube === 'boolean')
    syncFollowToYoutube.set(kept.syncFollowToYoutube);
  if (typeof kept.syncHistoryToYoutube === 'boolean')
    syncHistoryToYoutube.set(kept.syncHistoryToYoutube);
  if (typeof kept.bellCount === 'boolean') bellCount.set(kept.bellCount);
  if (typeof kept.audioDevice === 'string' && AudioOutput.set(kept.audioDevice))
    audioDevice.set(kept.audioDevice);
  if (
    typeof kept.defaultVolume === 'number' &&
    kept.defaultVolume >= 0 &&
    kept.defaultVolume <= 100
  )
    defaultVolume.set(Math.round(kept.defaultVolume));
  if ((PLAY_ORDERS as readonly string[]).includes(kept.playOrder ?? ''))
    playOrder.set(kept.playOrder as PlayOrder);
  const listMode = SUBTITLE_LIST_MODES.find(
    m => m.id === kept.subtitleListMode,
  );
  if (listMode) subtitleListMode.set(listMode.id);
  if (typeof kept.recordProgress === 'boolean')
    recordProgress.set(kept.recordProgress);
  if (typeof kept.resumePlayback === 'boolean')
    resumePlayback.set(kept.resumePlayback);
  if (typeof kept.autoPlay === 'boolean') autoPlay.set(kept.autoPlay);
  const keptSpeeds = speedList(kept.speeds);
  if (keptSpeeds.length > 0) speeds.set(keptSpeeds);
  if (typeof kept.autoLightsOff === 'boolean')
    autoLightsOff.set(kept.autoLightsOff);
  if (
    typeof kept.lightsOffDim === 'number' &&
    Number.isInteger(kept.lightsOffDim) &&
    kept.lightsOffDim >= 50 &&
    kept.lightsOffDim <= 98
  )
    lightsOffDim.set(kept.lightsOffDim);
  if (typeof kept.pauseOnMinimize === 'boolean')
    pauseOnMinimize.set(kept.pauseOnMinimize);
  if (typeof kept.audioOnlyInBackground === 'boolean')
    audioOnlyInBackground.set(kept.audioOnlyInBackground);
  if (typeof kept.pipOnLeave === 'boolean') pipOnLeave.set(kept.pipOnLeave);
  if (typeof kept.matchFrameRate === 'boolean')
    matchFrameRate.set(kept.matchFrameRate);
  if (typeof kept.mixWithOthers === 'boolean')
    mixWithOthers.set(kept.mixWithOthers);
  if (typeof kept.rememberChannelPlayback === 'boolean')
    rememberChannelPlayback.set(kept.rememberChannelPlayback);
  if (typeof kept.watchLaterAutoRemove === 'boolean')
    watchLaterAutoRemove.set(kept.watchLaterAutoRemove);
  if (typeof kept.deArrowTitles === 'boolean')
    deArrowTitles.set(kept.deArrowTitles);
  if (typeof kept.miniPlayer === 'boolean') miniPlayer.set(kept.miniPlayer);
  if (typeof kept.feedAutoRefresh === 'boolean')
    feedAutoRefresh.set(kept.feedAutoRefresh);
  if (whole(kept.feedRefreshMinutes, 1, 1440))
    feedRefreshMinutes.set(kept.feedRefreshMinutes);
  if (DURATIONS.some(d => d.value === kept.feedLength))
    feedLength.set(kept.feedLength!);
  if (typeof kept.recordHistory === 'boolean')
    recordHistory.set(kept.recordHistory);
  if (typeof kept.searchSuggestions === 'boolean')
    searchSuggestions.set(kept.searchSuggestions);
  if (typeof kept.deArrowThumbnails === 'boolean')
    deArrowThumbnails.set(kept.deArrowThumbnails);
  if (typeof kept.autoFullscreen === 'boolean')
    autoFullscreen.set(kept.autoFullscreen);
  if (typeof kept.exitFullscreenOnEnd === 'boolean')
    exitFullscreenOnEnd.set(kept.exitFullscreenOnEnd);
  if (typeof kept.expandDescription === 'boolean')
    expandDescription.set(kept.expandDescription);
  if (
    typeof kept.controlsHideSeconds === 'number' &&
    HIDE_TIMES.includes(kept.controlsHideSeconds)
  )
    controlsHide.set(kept.controlsHideSeconds);
  if (typeof kept.keyboardShortcuts === 'boolean')
    keyboardControls.set(kept.keyboardShortcuts);
  if (whole(kept.seekSeconds, 1, 30)) seekSeconds.set(kept.seekSeconds);
  if (whole(kept.longSeekSeconds, 1, 120))
    longSeekSeconds.set(kept.longSeekSeconds);
  if (
    typeof kept.shortcutKeys === 'object' &&
    kept.shortcutKeys !== null &&
    !Array.isArray(kept.shortcutKeys)
  )
    loadShortcuts(JSON.stringify(kept.shortcutKeys));
  if (whole(kept.volumeStep, 1, 20)) volumeStep.set(kept.volumeStep);
  if (typeof kept.homeShowRecommended === 'boolean')
    homeFeed.set(kept.homeShowRecommended);
  if (typeof kept.homeAutoRefresh === 'boolean')
    homeAutoRefresh.set(kept.homeAutoRefresh);
  if (typeof kept.homeShowContinue === 'boolean')
    homeContinue.set(kept.homeShowContinue);
  if (typeof kept.homeShowRecent === 'boolean')
    homeRecent.set(kept.homeShowRecent);
  if (typeof kept.focusHideHome === 'boolean')
    focusHome.set(kept.focusHideHome);
  if (typeof kept.showRelated === 'boolean') showRelated.set(kept.showRelated);
  if (typeof kept.focusHideComments === 'boolean')
    showComments.set(!kept.focusHideComments);
  if (typeof kept.closeToTray === 'boolean') closeToTray.set(kept.closeToTray);
  const level = LOG_LEVELS.find(l => l === kept.logLevel);
  if (level) logLevel.set(level);
  if (typeof kept.minimizeToTray === 'boolean')
    minimizeToTray.set(kept.minimizeToTray);
  if (typeof kept.sponsorBlock === 'boolean')
    sponsorBlock.set(kept.sponsorBlock);
  if (typeof kept.sponsorNotice === 'boolean')
    sponsorNotice.set(kept.sponsorNotice);
  if (typeof kept.sponsorCut === 'boolean') sponsorCut.set(kept.sponsorCut);
  if (Array.isArray(kept.sponsorCategories)) {
    sponsorCategories.set(
      kept.sponsorCategories.filter(
        (c): c is string => typeof c === 'string' && SPONSOR_IDS.includes(c),
      ),
    );
  }
  if (typeof kept.returnDislike === 'boolean')
    showDislikes.set(kept.returnDislike);
  if (typeof kept.autoCheckUpdates === 'boolean')
    autoCheckUpdates.set(kept.autoCheckUpdates);
  if (typeof kept.autoUpdateApp === 'boolean')
    autoUpdateApp.set(kept.autoUpdateApp);
  danmaku.set(danmakuOf(kept.danmaku));
  if (typeof kept.speakSubtitles === 'boolean')
    speakSubtitles.set(kept.speakSubtitles);
  if (typeof kept.learningMode === 'boolean')
    learningMode.set(kept.learningMode);
  if (typeof kept.pauseEachLine === 'boolean')
    pauseEachLine.set(kept.pauseEachLine);
  if (typeof kept.systemCaptionsSeen === 'boolean')
    systemCaptionsSeen.set(kept.systemCaptionsSeen);
  if (typeof kept.blurSecondary === 'boolean')
    blurSecondary.set(kept.blurSecondary);
  if (typeof kept.learningLegend === 'boolean')
    learningLegend.set(kept.learningLegend);
  if (typeof kept.audioDescription === 'boolean')
    audioDescription.set(kept.audioDescription);
  const codes = Translate.languages().map(l => l.code);
  // Simplified Chinese was the default before the interface language was
  // followed, so a value saved then follows it too.
  const target =
    'translateLanguageV2' in kept
      ? kept.translateLanguageV2
      : kept.translateLanguage === 'zh-CN'
        ? ''
        : kept.translateLanguage;
  translateLanguage.set(codes.includes(target ?? '') ? target! : '');
  immersiveLanguage.set(
    codes.includes(kept.immersiveLanguage ?? '') ? kept.immersiveLanguage! : '',
  );
  if (Array.isArray(kept.neverTranslate))
    neverTranslate.set(
      kept.neverTranslate.filter(
        (c): c is string => typeof c === 'string' && codes.includes(c),
      ),
    );
  if (typeof kept.translation === 'object' && kept.translation !== null)
    Translate.configure(JSON.stringify(kept.translation));
  translationConfig.set(
    JSON.parse(Translate.config()) as Record<string, unknown>,
  );
  for (const [setting, value] of [
    [subtitlesByService, kept.subtitlesByService],
    [immersiveTranslation, kept.immersiveTranslation],
    [superChatHighlights, kept.superChatHighlights],
    [bilingualTranslation, kept.bilingualTranslation],
    [translationFirst, kept.translationFirst],
    [skipSameLanguage, kept.skipSameLanguage],
    [chineseAsOne, kept.chineseAsOne],
  ] as const) {
    if (typeof value === 'boolean') setting.set(value);
  }
  Network.setSecurity(
    dnsServer(),
    dnsCustomUrl(),
    certificateRoots(),
    postQuantum(),
  );
  if (
    typeof kept.caRestrictCustom === 'string' &&
    kept.caRestrictCustom.length <= 2000
  )
    caRestrictCustom.set(kept.caRestrictCustom);
  if (Network.restrictLevels().includes(kept.caRestrict ?? ''))
    caRestrict.set(kept.caRestrict!);
  restrictedCountries.set(
    Network.setRestrict(caRestrict(), caRestrictCustom()) ?? [],
  );
  if (!Network.setProxy(proxyMode(), proxyAddress()))
    Network.setProxy('system', '');
  Playback.set(hwdec(), scale(), deband(), normalization());
  Playback.setUpscaling(upscaling());
  Playback.setCacheMode(cacheMode());
  Network.setIpVersion(ipVersion());
  applyRelays();
  Filters.setVertical(feedVertical());
  Formats.set(
    strategy(),
    batteryStrategy(),
    !codecsChosen(),
    disabledCodecs(),
    audioQuality(),
    hdr(),
  );
  formatStatus.set(Formats.status());
  Playback.setMore(
    interpolation(),
    videoSync(),
    volumeMax(),
    cacheSeconds(),
    cacheMemoryMb(),
  );
  applyTuning();
  if (!PlayerTuning.adjust(picture(), audioDelayMs()))
    picture.set(PICTURE_KEYS.map(() => 0));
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

/** The settings of the player (Flutter's `PlayerSettings`), which
 * "Restore all player defaults" puts back. */
const PLAYER_KEYS: (keyof Kept)[] = [
  'strategy',
  'batteryStrategy',
  'disabledCodecs',
  'audioQuality',
  'dubbedAudio',
  'audioDevice',
  'videoSync',
  'upscaling',
  'hdr',
  'defaultQuality',
  'playOrder',
  'defaultSpeed',
  'speeds',
  'defaultVolume',
  'volumeMax',
  'subtitleMode',
  'knownLanguages',
  'libassSubtitles',
  'subtitleLanguage',
  'secondarySubtitleLanguageV2',
  'subtitleFont',
  'subtitleScale',
  'subtitleColor',
  'subtitleOpacity',
  'subtitlePosition',
  'subtitleBorder',
  'subtitleBackground',
  'subtitleBold',
  'secondaryScale',
  'pipSubtitles',
  'miniPlayerSubtitles',
  'learningMode',
  'pauseEachLine',
  'blurSecondary',
  'sponsorBlock',
  'returnDislike',
  'deArrowTitles',
  'deArrowThumbnails',
  'sponsorCategories',
  'sponsorNotice',
  'sponsorCut',
  'mpvConf',
  'proxyMode',
  'proxyAddress',
  'dnsServer',
  'dnsCustomUrl',
  'certificateRoots',
  'caRestrict',
  'caRestrictCustom',
  'postQuantum',
  'skipSilence',
  'mixWithOthers',
  'volumeBalance',
  'directRendering',
  'autosync',
  'audioFilter',
  'picture',
  'audioDelayMs',
  'hwdec',
  'scale',
  'deband',
  'interpolation',
  'cacheSeconds',
  'cacheMemoryMb',
  'ipVersion',
  'cacheMode',
  'playbackSourceV2',
  'pipedServer',
  'invidiousServer',
  'relayFallback',
  'signInWhenBlocked',
];

/** Puts every player setting back as it was at first (the cache folder
 * and what the GPU decodes stay). */
export function restorePlayerDefaults(): void {
  const next: Record<string, unknown> = {...keptNow()};
  for (const key of PLAYER_KEYS) next[key] = DEFAULTS[key];
  codecsChosen.set(false);
  disabledCodecs.set([]);
  applyKept(next as Kept);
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
  if (change.autosync !== undefined && whole(change.autosync, 0, 100))
    autosync.set(change.autosync);
  if (change.directRendering !== undefined)
    directRendering.set(change.directRendering);
  if (change.mixWithOthers !== undefined)
    mixWithOthers.set(change.mixWithOthers);
  applyTuning();
  save();
}

/** Moves picture property [index] (as [PICTURE_KEYS]) or the audio
 * delay; a playing video takes it at once. */
export function useAdjustment(change: {
  index?: number;
  value?: number;
  audioDelayMs?: number;
}): void {
  const next = [...picture()];
  if (change.index !== undefined && change.value !== undefined)
    next[change.index] = change.value;
  const delay = change.audioDelayMs ?? audioDelayMs();
  if (!PlayerTuning.adjust(next, delay)) return;
  picture.set(next);
  audioDelayMs.set(delay);
  save();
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

/** The 弹幕 settings kept as [raw], as `DanmakuSettings.fromJson`: out
 * of range numbers are clamped, and the old too small size and too fast
 * crossings give way to today's defaults. */
function danmakuOf(raw: unknown): DanmakuLook {
  const d = DEFAULT_DANMAKU;
  if (typeof raw !== 'object' || raw === null) return {...d};
  const kept = raw as Record<string, unknown>;
  const number = (key: string, fallback: number, min: number, max: number) => {
    const value = kept[key];
    return typeof value === 'number' && Number.isFinite(value)
      ? Math.min(max, Math.max(min, value))
      : fallback;
  };
  const version = typeof kept['version'] === 'number' ? kept['version'] : 0;
  return {
    enabled: typeof kept['enabled'] === 'boolean' ? kept['enabled'] : d.enabled,
    opacity: number('opacity', d.opacity, 0.2, 1),
    size:
      version < 3 && kept['size'] === 44
        ? d.size
        : number('size', d.size, 24, 96),
    seconds:
      version < 2 || (version < 4 && kept['seconds'] === 12)
        ? d.seconds
        : number('seconds', d.seconds, 4, 20),
    area: number('area', d.area, 0.25, 1),
    paid: typeof kept['paid'] === 'boolean' ? kept['paid'] : d.paid,
    comments:
      typeof kept['comments'] === 'boolean' ? kept['comments'] : d.comments,
  };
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

/** Changes the 弹幕 settings; a playing video takes them at once. */
export function useDanmaku(change: Partial<DanmakuLook>): void {
  danmaku.set(danmakuOf({...danmaku(), ...change, version: 4}));
  save();
}

/** Whether [value] is a whole number from [min] to [max]. */
function whole(value: unknown, min: number, max: number): value is number {
  return (
    typeof value === 'number' &&
    Number.isInteger(value) &&
    value >= min &&
    value <= max
  );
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
}

/** Shows list [id] last to first, or as it is (`setReversed`). */
export function useReversed(id: string, reversed: boolean): void {
  reversedPlaylists.set([
    ...reversedPlaylists().filter(other => other !== id),
    ...(reversed ? [id] : []),
  ]);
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
  const rest = sponsorCategories().filter(c => c !== id);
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

export function useLongSeekSeconds(seconds: number): void {
  if (!whole(seconds, 5, 120)) return;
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

export function useVolumeStep(percent: number): void {
  if (!whole(percent, 1, 20)) return;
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
export function useSubtitleLook(change: Partial<SubtitleLook>): void {
  const next = {...subtitleLook(), ...change};
  if (!applyLook(next)) return;
  subtitleLook.set(next);
  save();
}

/** Shows the second subtitle in [tag] from now on ("" for none). */
export function useSecondLanguage(tag: string): void {
  if (tag.length > 16) return;
  secondLanguage.set(tag);
  save();
}

/** Draws the second subtitle at [scale], on a playing video too. */
export function useSecondScale(scale: number): void {
  if (!SubtitleStyle.setSecond(scale)) return;
  secondScale.set(scale);
  save();
}

/** The dub's language: the first subtitle language's, else the
 * interface's (`dubLanguage`); empty for the original sound. */
export function dubLanguage(interfaceLanguage: string): string {
  if (dubbedAudio() === 'original') return '';
  return (
    subtitleLanguage() === 'interface' ? interfaceLanguage : subtitleLanguage()
  ).split('-')[0];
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
  if (!VOLUME_BALANCES.includes(strength)) return;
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
  const same = (a: string[], b: string[]) =>
    a.length === b.length && a.every(c => b.includes(c));
  const chosen = change.disabled
    ? !same(change.disabled, Formats.automatic())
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

/** A speed the player takes: 0.1 to 5, in hundredths. */
export function usableSpeed(value: number): boolean {
  return (
    Number.isFinite(value) &&
    value >= 0.1 &&
    value <= 5 &&
    Math.abs(value * 100 - Math.round(value * 100)) < 1e-6
  );
}

/** [raw] as a speed list: usable speeds, each once, lowest first, at most
 * 30. */
function speedList(raw: unknown): number[] {
  if (!Array.isArray(raw)) return [];
  const usable = raw.filter(
    (v): v is number => typeof v === 'number' && usableSpeed(v),
  );
  return [...new Set(usable)].sort((a, b) => a - b).slice(0, 30);
}

/** Adds [value] to the speed list; false when it is not a usable speed. */
export function addSpeed(value: number): boolean {
  const speed = Math.round(value * 100) / 100;
  if (!usableSpeed(speed)) return false;
  if (!speeds().includes(speed)) speeds.set(speedList([...speeds(), speed]));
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
  speeds.set([...SPEEDS]);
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

/** Lights-off darkness [percent], one of [LIGHTS_OFF_DIMS]. */
export function useLightsOffDim(percent: number): void {
  if (!LIGHTS_OFF_DIMS.includes(percent)) return;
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

export function useSubtitleLanguage(tag: string): void {
  subtitleLanguage.set(tag);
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

/** The settings as they are before any is read. */
const DEFAULTS: Kept = keptNow();
