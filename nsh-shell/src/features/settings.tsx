import {
  computed,
  cleanup,
  openUrl,
  type Signal,
  platform,
  Clipboard,
  effect,
  Image,
  token,
  type JSX,
  type KeyEvent,
  keymap,
  locale,
  reduceMotion,
  Scroll,
  signal,
  Text,
  untracked,
  View,
  type ViewRef,
  windowSize,
} from 'nsh';
import {scrollKeys} from '../app/page-scroll';
import {Application} from 'nsh/desktop';
import {
  AudioOutput,
  type AudioDevice,
  type BlockEntry,
  type BlockGroup,
  BlockLists,
  Downloads,
  LocalFiles,
  Formats,
  type FormatStatus,
  Diagnostics,
  GraphicsCard,
  Network,
  type NetworkCheck,
  Playback,
  Power,
  type RelayList,
  type WindowsVideo,
  Relays,
  Reminder,
  Shortcuts,
  Languages,
  PlayerTuning,
  type Rejected,
  Skins,
  WarmLight,
  Upscale,
  X11Mode,
} from 'lumtub-native';
import {
  EYE_CARE,
  type EyeCare,
  font,
  fontChoices,
  LEGACY_SKIN,
  skin,
  sunLabel,
  useFont,
  useWarm,
  warmChoice,
} from '../app/appearance';
import {
  allowedEntries,
  blockChoices,
  blockedChannels,
  blockedKeywords,
  blockGroups,
  blockListVersion,
  blockStateMedia,
  filterFollowed,
  hideMembers,
  hideShorts,
  hideWatched,
  MIN_LENGTHS,
  minLength,
  updateBlockLists,
  useEntries,
  useFilterFollowed,
  useFilterSwitch,
  useGroup,
  useHideShorts,
  useHideWatched,
  useMinLength,
} from '../app/filters';
import {forgetAll, history} from '../app/history';
import {forgetAllProgress} from '../app/progress';
import {exportBackup, importBackup} from '../app/backup';
import {REPOSITORY} from './support';
import {
  checkComponents,
  componentsSaid,
  componentStatus,
  rollBackYtDlp,
} from '../app/components';
import {appVersion} from '../app/updates';
import {
  cacheUsage,
  clearCache,
  clearLocalData,
  LOCAL_DATA,
  type LocalData,
  resetSettings,
} from '../app/local-data';
import {forgetSearches} from '../app/searches';
import {
  language,
  languageChoice,
  languages,
  tr,
  trMessage,
  trn,
  useLanguage,
} from '../app/l10n';
import {clearNotInterested, notInterested} from '../app/not-interested';
import {
  DEFAULT_SUBTITLE_LOOK,
  FEED_INTERVALS,
  feedAutoRefresh,
  feedRefreshMinutes,
  recordHistory,
  searchSuggestions,
  useFeedRefreshMinutes,
  SUBTITLE_FONTS,
  subtitleLook,
  useSubtitleLook,
  autoFullscreen,
  autoPlay,
  exitFullscreenOnEnd,
  expandDescription,
  CACHE_SIZES,
  CACHE_TIMES,
  cacheMemoryMb,
  cacheSeconds,
  interpolation,
  SYNCS,
  usePlaybackMore,
  videoSync,
  VOLUME_MAXES,
  volumeMax,
  certificateRoots,
  DNS_SERVERS,
  dnsCustomUrl,
  dnsServer,
  postQuantum,
  QUANTUM,
  ROOTS,
  useSecurity,
  AUDIO_QUALITIES,
  audioQuality,
  CODECS,
  DECODERS,
  formatStatus,
  audioDescription,
  DUBBED_AUDIO,
  dubbedAudio,
  speakSubtitles,
  restorePlayerDefaults,
  CACHE_MODES,
  cacheMode,
  IP_VERSIONS,
  ipVersion,
  MIDDLE_CLICKS,
  middleClick,
  SMALL_PLAYER_SWIPES,
  smallPlayerSwipe,
  PROGRESS_LINES,
  progressLine,
  RIGHT_CLICKS,
  rightClick,
  showHeatmap,
  useChoice,
  WHEEL_GESTURES,
  wheelGesture,
  UPSCALINGS,
  upscaling,
  useUpscaling,
  VOLUME_BALANCES,
  volumeBalance,
  useVolumeBalance,
  useDubbedAudio,
  batteryStrategy,
  BATTERY_STRATEGIES,
  HDR_CHOICES,
  hdr,
  hwdec,
  STRATEGIES,
  strategy,
  useFormats,
  controlsHide,
  deband,
  defaultQuality,
  focusHome,
  defaultSpeed,
  defaultVolume,
  HIDE_TIMES,
  homeContinue,
  homeFeed,
  homeRecent,
  incognito,
  keyboardControls,
  NORMALIZATIONS,
  caRestrict,
  caRestrictCustom,
  restrictedCountries,
  useRestrict,
  customAudioFilter,
  mpvConf,
  confCheck,
  autosync,
  DIRECT_RENDERING,
  type DirectRendering,
  directRendering,
  PICTURE_KEYS,
  PICTURE_LIMITS,
  picture,
  audioDelayMs,
  useTuning,
  audioDevice,
  useAudioDevice,
  skipSilence,
  useAdjustment,
  resetAdjustments,
  normalization,
  PLAY_ORDERS,
  type PlayOrder,
  playOrder,
  type ProxyMode,
  proxyAddress,
  proxyMode,
  QUALITY_HEIGHTS,
  recordProgress,
  resumePlayback,
  SCALES,
  scale,
  seekSeconds,
  showComments,
  showDislikes,
  showRelated,
  speeds,
  addSpeed,
  removeSpeed,
  resetSpeeds,
  autoLightsOff,
  lightsOffDim,
  LIGHTS_OFF_DIMS,
  useLightsOffDim,
  pauseOnMinimize,
  audioOnlyInBackground,
  pipOnLeave,
  matchFrameRate,
  mixWithOthers,
  rememberChannelPlayback,
  watchLaterAutoRemove,
  miniPlayer,
  deArrowTitles,
  deArrowThumbnails,
  SPONSOR_CATEGORIES,
  sponsorBlock,
  closeToTray,
  minimizeToTray,
  sponsorCut,
  sponsorNotice,
  sponsorCategories,
  secondLanguage,
  secondScale,
  libassSubtitles,
  subtitleLanguage,
  subtitleOriginal,
  subtitleMode,
  pipSubtitles,
  miniPlayerSubtitles,
  useSmallSubtitles,
  useDefaultQuality,
  useDefaultSpeed,
  useControlsHide,
  useDefaultVolume,
  useKeyboardControls,
  usePlayback,
  usePlayOrder,
  useProxy,
  useRecordProgress,
  useResumePlayback,
  useSeekSeconds,
  useSponsorCategory,
  useSwitch,
  useVolumeStep,
  volumeStep,
  useSecondLanguage,
  longSeekSeconds,
  useLongSeekSeconds,
  useShortcut,
  useShortcutReset,
  useSecondScale,
  useSubtitleLanguage,
  PLAYBACK_SOURCES,
  playbackSource,
  FEED_SOURCES,
  feedSource,
  FEED_LEVELS,
  AI_FILTERS,
  aiFilter,
  autoCheckUpdates,
  autoUpdateApp,
  feedShorts,
  feedVertical,
  homeAutoRefresh,
  pipedServer,
  invidiousServer,
  relayFallback,
  useRelay,
  useRelayFallback,
  signInWhenBlocked,
  syncFollowToYoutube,
  syncHistoryToYoutube,
  bellCount,
  useSignInWhenBlocked,
  LOG_LEVELS,
  type LogLevel,
  logLevel,
} from '../app/preferences';
import {
  expanding,
  dismiss,
  AlertDialog,
  Button,
  compact,
  confirm,
  Icon,
  type IconName,
  minCardWidth,
  Modal,
  OnOff,
  Picker,
  ValueSlider,
  PickMenu,
  type PickerItem,
  Pressable,
  Prompt,
  rowHeight,
  SearchField,
  space,
  STATE_LAYER,
  PageBar,
  Swatch,
  Tap,
  TextInput,
  Tick,
  type,
  VIDEO_LAYOUTS,
  videoLayout,
} from '../ui';
import {EASE_IN_POINTS, EXPAND} from '../app/motion';
import {createRipple} from '../ui/Ripple';
import {
  AddBlocked,
  BlockedChannelList,
  KeywordEditor,
  UnrecommendedList,
} from './filters';
import {
  colorLabel,
  SubtitleColorDialog,
  SubtitleFontPrompt,
} from './subtitle-style';
import {exportFollows, importFollows} from './follow-import';
import {updateBell} from '../app/account';
import {AccountSettings, SignOutRow} from './account-settings';
import {installedFonts, loadInstalledFonts} from '../app/system-fonts';
import {KnownLanguagesRow, modeTitle, SubtitleModeRow} from './subtitle-auto';
import {PlaybackTestRow} from './playback-test';
import {ScrobbleSettings} from './scrobble-settings';
import {decoding, inspect} from '../app/decoding';
import {navigate, playing, type SettingsSub} from '../app/nav';
import type {PlayerFigures} from './player-stats';
import {
  isTablet,
  PHONE_BELOW,
  SETTINGS_WIDE,
  touchFirst,
  windowFrame,
} from '../app/form';
import {tv} from '../app/tv';
import {say} from '../app/say';
import {forgetChannels} from '../app/channel-playback';
import {forgetBrandings} from '../app/dearrow';
import {feedLoading, refreshFeed} from '../app/feed';
import {follows} from '../app/follows';
import {keysOf, recordingKey, shortcutKeys} from '../app/shortcuts';
import {
  CARD_WIDTHS,
  hideMenuBar,
  hideTitleBar,
  railIconsOnly,
  showStatusBar,
  START_PAGES,
  startPage,
  systemTitleBar,
  lowResource,
  MOTIONS,
  motionPreference,
  THUMBNAIL_QUALITIES,
  thumbnailQuality,
  useCardWidth,
  useLookSwitch,
  useLowResource,
  useMotion,
  useRailIconsOnly,
  useThumbnailQuality,
  useStartPage,
  useVideoLayout,
  useTextScale,
  TEXT_SCALES,
  textScale,
  useWatchHidesRail,
  useWindowBar,
  watchHidesRail,
  pureBlack,
  darkWatchPage,
  PAGE_TRANSITIONS,
  pageTransition,
  usePageTransition,
  NAVIGATION_STYLES,
  navigationStyle,
  useNavigationStyle,
} from '../app/looks';
import {APP_ICONS, appIcon, appIconImage, useAppIcon} from '../app/app-icon';
import {
  glassBlur,
  glassClarity,
  glassOn,
  glassState,
  glassWhole,
  useGlass,
} from '../app/glass';
import {learningEntries} from './learning-settings';
import {PacksSection, UpdateCheckRow} from './update-settings';
import {SyncRow} from './learning-sync';
import {translationEntries, translationSummary} from './translation-settings';

/** The Flutter app's settings groups, in its order (lib/ui/pages/settings_sections.dart
 * `SettingsCategory`): what each is called, what it holds, its icon. */
const CATEGORIES: {
  id: string;
  title: string;
  subtitle: string;
  icon: IconName;
}[] = [
  {
    id: 'play',
    title: 'Playback settings',
    subtitle:
      'Speed, autoplay, play order, mini player, fullscreen, lights off',
    icon: 'playCircle',
  },
  {
    id: 'quality',
    title: 'Quality & decoding',
    subtitle:
      'Default quality, video formats, hardware decoding, playback test',
    icon: 'highDefinition',
  },
  {
    id: 'sound',
    title: 'Sound',
    subtitle:
      'Audio quality, output device, volume, normalization, skipping silence',
    icon: 'speakerHigh',
  },
  {
    id: 'picture',
    title: 'Picture',
    subtitle:
      'Scaling, debanding, frame interpolation, video sync, mpv options',
    icon: 'image',
  },
  {
    id: 'subtitles',
    title: 'Subtitles & translation',
    subtitle: 'Subtitle languages and style, translation and AI',
    icon: 'subtitles',
  },
  {
    id: 'learning',
    title: 'Learning',
    subtitle:
      'Learning pack, dictionaries, pausing after each line, blurred translation',
    icon: 'graduationCap',
  },
  {
    id: 'controls',
    title: 'Controls & shortcuts',
    subtitle: 'Player controls, progress bar, keyboard and mouse',
    icon: 'keyboard',
  },
  {
    id: 'network',
    title: 'Network',
    subtitle: 'Proxy, encrypted DNS, certificates, playback source, buffering',
    icon: 'globe',
  },
  {
    id: 'recommend',
    title: 'Home & recommendations',
    subtitle: 'For you, Continue watching, Not interested, focus mode',
    icon: 'compass',
  },
  {
    id: 'filters',
    title: 'Filters & blocking',
    subtitle:
      'Blocked channels, block lists, Shorts, AI videos, keywords, length',
    icon: 'funnel',
  },
  {
    id: 'subscriptions',
    title: 'Subscription settings',
    subtitle: 'Subscription feed refresh and filtering',
    icon: 'stackSimple',
  },
  {
    id: 'enhance',
    title: 'YouTube extras',
    subtitle: 'SponsorBlock, dislikes, DeArrow',
    icon: 'puzzlePiece',
  },
  {
    id: 'privacy',
    title: 'Privacy settings',
    subtitle:
      'Incognito mode, watch history, playback progress, connected servers',
    icon: 'shieldWarning',
  },
  {
    id: 'style',
    title: 'Appearance',
    subtitle: 'Language, theme, skins, fonts, warm light, layout, tray',
    icon: 'cards',
  },
  {
    id: 'storage',
    title: 'Storage & updates',
    subtitle: 'Components, updates, cache, download and data locations, backup',
    icon: 'hardDrive',
  },
  {
    id: 'account',
    title: 'YouTube account',
    subtitle:
      'Browser sign-in, Google sign-in, syncing subscriptions and playlists',
    icon: 'userCircle',
  },
  {
    id: 'about',
    title: 'About',
    subtitle: 'Version, logs, diagnostics, open-source licenses',
    icon: 'info',
  },
];

/** What a bug report needs (`AppController.diagnostics`): the version, the
 * system, the graphics card, the components and the playback settings. */
function diagnostics(): string {
  const formats = Formats.status();
  const tools = componentStatus();
  return [
    `Lumtub ${appVersion()}`,
    `${platform.os} ${platform.version ?? ''}`.trim(),
    `GPU ${formats.adapter ?? 'Unknown'}`,
    `yt-dlp ${tools.ytDlp ?? 'Not installed'}`,
    `Deno ${tools.deno ?? 'Not installed'}`,
    tr(
      'Hardware decoding setting {0} · current {1} · {2}',
      hwdec(),
      formats.order[0] ?? '',
      formats.decoder,
    ),
    tr(
      'Quality cap {0} · Strategy {1} · Disabled codecs {2} · Audio {3}',
      defaultQuality() === 0 ? tr('Auto') : `${defaultQuality()}p`,
      strategy(),
      formats.disabled.length === 0 ? tr('None') : formats.disabled.join(', '),
      audioQuality(),
    ),
    tr(
      'Cache {0} · {1} s · {2} MB',
      cacheMode(),
      cacheSeconds(),
      cacheMemoryMb(),
    ),
    tr('Data folder {0}', LocalFiles.dataRoot()),
  ].join('\n');
}

/** One setting: its name, for the search, and its row. */
export interface Entry {
  title: string;
  /** Other words it is found by. */
  words?: string;
  row: () => JSX.Element;
}

/** 窗口透明 (the Skins page's "Window transparency"): the switch, then
 * while on, how clear, where, and whether to blur. */
/** Whether the window can show what is behind it: a desktop's, or an
 * Android phone's wallpaper, not a TV's (Flutter's `WindowGlass.possible`). */
function glassPossible(): boolean {
  return windowFrame || (platform.os === 'android' && !tv());
}

export function GlassRows() {
  const note = () =>
    !glassOn()
      ? tr(
          'The desktop shows through the frame round the pages, as through Windows 7 glass, in the colors of any skin.',
        )
      : !glassState().shown
        ? tr(
            'This desktop cannot show what is behind a window: it needs a compositor.',
          )
        : glassBlur() && !glassState().blurred
          ? tr(
              'This desktop cannot blur what is behind; the window is only see-through.',
            )
          : tr('The desktop shows through the window.');
  return (
    <View>
      <SwitchRow
        icon="browsers"
        title={tr('See the desktop through the window')}
        subtitle={note()}
        checked={glassOn()}
        onChange={on => useGlass({on})}
      />
      <If when={glassOn()}>
        <SettingRow
          icon="drop"
          title={tr('Transparency')}
          pick={{
            items: Array.from({length: 11}, (_, i) => ({
              value: String(i * 10),
              title: `${i * 10}%`,
            })),
            value: String(Math.round(glassClarity() * 10) * 10),
            onChange: v => useGlass({clarity: Number(v) / 100}),
          }}
        />
        <SettingRow
          icon="frameCorners"
          title={tr('Where it is see-through')}
          pick={{
            items: [
              {value: 'frame', title: tr('Frame only')},
              {value: 'whole', title: tr('Whole window')},
            ],
            value: glassWhole() ? 'whole' : 'frame',
            onChange: v => useGlass({whole: v === 'whole'}),
          }}
        />
        <SwitchRow
          icon="sparkle"
          title={tr('Blur what is behind')}
          subtitle={tr(
            'Frosted like Windows 7; where the desktop cannot blur, the window is only see-through.',
          )}
          checked={glassBlur()}
          onChange={blur => useGlass({blur})}
        />
      </If>
    </View>
  );
}

/** Settings (lib/ui/pages/settings_page.dart): a search box and the groups
 * at the left, the chosen group's settings at the right; in a narrow
 * window the groups alone, a group opening as a page of its own ([own]),
 * over the list kept as it was. [sub] is a page inside a group. */
export function SettingsPage(props: {
  category?: string;
  own?: boolean;
  sub?: SettingsSub;
}) {
  const width = signal(0);
  // The account first (Flutter's `initial`); a TV's focus starts on the
  // first group.
  const chosen = signal(tv() ? 'play' : 'account');
  const query = signal('');
  const wide = () => width() >= SETTINGS_WIDE;
  const searching = () => query().trim().length > 0;

  const matching = () => {
    const q = query().trim().toLowerCase();
    const rows: Entry[] = [];
    for (const c of CATEGORIES) {
      const whole = tr(c.title).toLowerCase().includes(q);
      for (const e of entries(c.id)) {
        if (
          whole ||
          e.title.toLowerCase().includes(q) ||
          (e.words ?? '').toLowerCase().includes(q)
        )
          rows.push(e);
      }
    }
    return rows;
  };

  const choose = (id: string) => {
    if (!wide()) {
      navigate({name: 'settings', category: id, own: true});
      return;
    }
    query.set('');
    chosen.set(id);
  };
  // The menu bar opens a group (About, Storage, Controls & shortcuts).
  effect(() => {
    const category = props.category;
    const inside = !!(props.own || props.sub);
    if (category)
      untracked(() => {
        chosen.set(category);
        if (!inside) query.set('');
      });
  });
  const covered = () => !!(props.own || props.sub);
  const title = (id: string) =>
    tr(CATEGORIES.find(c => c.id === id)?.title ?? '');

  const list = () => (
    <Scroll style={{flex: 1}} contentStyle={{paddingBottom: space.xl}}>
      <If when={!tv()}>
        <View
          style={{
            paddingHorizontal: space.lg,
            paddingTop: space.sm,
            paddingBottom: space.md,
          }}
        >
          <SearchField
            value={query()}
            placeholder={tr('Search settings')}
            onChange={v => query.set(v)}
            onSubmit={() => {}}
            page={true}
          />
        </View>
      </If>
      <If when={!searching() || wide()}>
        <View role="tablist" accessibilityLabel={tr('Settings')}>
          <Each of={CATEGORIES}>
            {c => (
              <>
                <CategoryTile
                  title={tr(c().title)}
                  subtitle={
                    tv() || c().id === 'account' || c().id === 'about'
                      ? ''
                      : tr(c().subtitle)
                  }
                  icon={c().icon}
                  selected={wide() && !searching() && chosen() === c().id}
                  onPress={() => choose(c().id)}
                />
                <If when={c().id === 'account'}>
                  <SignOutRow />
                </If>
              </>
            )}
          </Each>
        </View>
      </If>
      <If when={searching() && !wide()}>
        <Rows entries={matching()} />
      </If>
    </Scroll>
  );

  const scrolled = (rows: Entry[]) => (
    <Scroll
      style={{flex: 1}}
      contentStyle={{paddingVertical: space.sm, paddingBottom: space.xl}}
      {...scrollKeys()}
    >
      <Rows entries={rows} />
    </Scroll>
  );
  const group = (id: string) => scrolled(entries(id));

  return (
    <View style={{flex: 1}} onLayout={e => width.set(e.bounds.size.width)}>
      <View
        style={{
          flex: 1,
          flexDirection: 'column',
          display: covered() ? 'none' : 'flex',
        }}
      >
        <If when={wide()}>
          <View style={{flex: 1, flexDirection: 'row'}}>
            <View style={{flex: tv() ? 3 : 4}}>{list()}</View>
            <View class="bg-border" style={{width: 1}} />
            <View style={{flex: tv() ? 7 : 6}}>
              <If when={searching()}>{scrolled(matching())}</If>
              <If when={!searching()}>{group(chosen())}</If>
            </View>
          </View>
        </If>
        <If when={!wide()}>{list()}</If>
      </View>
      <If when={props.own}>
        <View style={{...PUSHED, display: props.sub ? 'none' : 'flex'}}>
          <PageBar title={title(props.category ?? '')} />
          {group(props.category ?? '')}
        </View>
      </If>
      <If when={props.sub}>
        <View style={PUSHED}>
          <PageBar title={subTitle(props.sub!)} />
          {scrolled(subEntries(props.sub!))}
        </View>
      </If>
    </View>
  );
}

/** A pushed page: down to the screen's edge, clear of the gesture bar. */
const PUSHED = {
  flex: 1,
  flexDirection: 'column',
  paddingBottom: 'env(safe-area-inset-bottom)',
} as const;

function subTitle(sub: SettingsSub): string {
  switch (sub) {
    case 'subtitles':
      return tr('Subtitle settings');
    case 'translation':
      return tr('Translation & AI');
    case 'shortcuts':
      return tr('Customize shortcuts');
    case 'sponsorblock':
      return tr('SponsorBlock');
    case 'speed':
      return tr('Speed settings');
    case 'font':
      return tr('App font');
    case 'picture':
      return tr('Video and A/V sync adjustments');
    case 'blocked':
      return tr('Blocked channels');
    case 'groups':
      return tr('Block controversial religious groups');
    case 'media':
      return tr('Block state propaganda media');
    case 'piped':
      return tr('Piped servers');
    case 'invidious':
      return tr('Invidious instance');
    case 'components':
      return tr('Components & data packs');
    case 'servers':
      return tr('Connected servers');
  }
}

/** The blocked channels and the ones not recommended
 * (`openBlockedChannels`). */
function BlockedPage() {
  return (
    <View>
      <SettingRow
        icon="prohibit"
        title={tr('Blocked channels')}
        subtitle={tr(
          'Blocked channels never show in the home feed, Explore, search, related videos or the subscription feed. The list stays on this computer.',
        )}
      >
        <AddBlocked />
      </SettingRow>
      <If when={blockedChannels().length > 0}>
        <BlockedChannelList />
      </If>
      <SettingRow icon="thumbsDown" title={tr('Channels not recommended')} />
      <UnrecommendedList />
    </View>
  );
}

/** A heading inside a settings page (`_header`). */
function headerEntry(title: string): Entry {
  return {
    title,
    row: () => (
      <Text
        role="header"
        class="text-primary"
        style={{
          fontSize: type.body,
          fontWeight: '600',
          paddingHorizontal: space.lg,
          paddingTop: space.lg,
          paddingBottom: space.xs,
        }}
      >
        {title}
      </Text>
    ),
  };
}

/** A note inside a settings page (`_tip`). */
function tipEntry(text: () => string): Entry {
  return {
    title: '',
    row: () => (
      <View
        style={{
          flexDirection: 'row',
          gap: space.sm,
          paddingHorizontal: space.lg,
          paddingVertical: space.md,
        }}
      >
        <Icon name="info" size={16} tone="muted-foreground" />
        <Text
          class="text-muted-foreground"
          style={{flex: 1, fontSize: type.caption, lineHeight: 18}}
        >
          {text()}
        </Text>
      </View>
    ),
  };
}

/** A row that opens the page [sub] of [category]. */
function OpenRow(props: {
  icon: IconName;
  title: string;
  subtitle?: string;
  category: string;
  sub: SettingsSub;
}) {
  return (
    <SettingRow
      icon={props.icon}
      title={props.title}
      subtitle={props.subtitle}
      onPress={() =>
        navigate({name: 'settings', category: props.category, sub: props.sub})
      }
    />
  );
}

/** A group in the list: its icon, name and what it holds (a `ListTile`). */
function CategoryTile(props: {
  title: string;
  subtitle: string;
  icon: IconName;
  selected: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      look="band"
      role="tab"
      selected={props.selected}
      accessibilityLabel={props.title}
      onPress={props.onPress}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.lg,
        // A Material `ListTile`'s sides: 16 and 24.
        paddingLeft: space.lg,
        paddingRight: space.xl,
        paddingVertical: space.sm,
        minHeight: rowHeight(props.subtitle.length > 0),
      }}
    >
      <Icon name={props.icon} size={24} tone="muted-foreground" />
      <View style={{flex: 1}}>
        <Text
          class="text-foreground"
          style={{
            fontSize: type.title,
            lineHeight: 24,
            fontWeight: '600',
            // Over a second line the name stands 2 points higher.
            marginTop: props.subtitle ? -2 : 0,
            marginBottom: props.subtitle ? 2 : 0,
          }}
        >
          {props.title}
        </Text>
        <If when={props.subtitle.length > 0}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, lineHeight: 16, fontWeight: '600'}}
          >
            {props.subtitle}
          </Text>
        </If>
      </View>
    </Pressable>
  );
}

function Rows(props: {entries: Entry[]}) {
  return (
    <View>
      <If when={props.entries.length === 0}>
        <View style={{padding: space.xl, alignItems: 'center'}}>
          <Text class="text-muted-foreground" style={{fontSize: type.body}}>
            {tr('No matching settings')}
          </Text>
        </View>
      </If>
      <Each of={props.entries}>{e => e().row()}</Each>
    </View>
  );
}

/** A setting's row (lib/widgets/settings_tiles.dart `NormalItem`): its
 * icon, name and current value or help, and its control at the right;
 * with [onPress], the whole row is a button. */
const CODEC_NAMES: Record<string, string> = {
  av1: 'AV1',
  vp9: 'VP9',
  h264: 'H.264',
  vp8: 'VP8',
};

/** The rule the formats follow now (`FormatPolicy.summary`). */
function formatRule(status: FormatStatus): string {
  const strategyName = tr(
    STRATEGIES.find(s => s.id === status.strategy)?.name ?? '',
  );
  const order =
    status.strategy === 'quality'
      ? tr('best resolution and frame rate first')
      : status.order.map(c => CODEC_NAMES[c] ?? c).join(' › ');
  const rule = tr(
    'Current rule: {0}, codec order {1}',
    strategyName,
    order || tr('None'),
  );
  return status.disabled.length === 0
    ? rule
    : rule +
        tr(
          ', disabled: {0}',
          status.disabled.map(c => CODEC_NAMES[c] ?? c).join(', '),
        );
}

/** How this device decodes AV1 and what automatic playback does about it. */
function av1Note(status: FormatStatus): string {
  if (status.disabled.includes('av1')) return tr('AV1 is disabled');
  if (status.av1 > 0)
    return tr(
      'Hardware decoding. Smart auto prefers AV1: the same picture in less data',
    );
  if (hwdec() === 'no' || status.adapter)
    return tr(
      'Software decoding. Smart auto avoids AV1, which costs much power on the CPU',
    );
  return tr(
    'Not verified yet. Smart auto prefers other codecs until an AV1 video has played in hardware',
  );
}

const GRAPHICS_CARDS = [
  {id: 'system', name: 'As Windows decides (default)'},
  {id: 'low-power', name: 'Power saving (integrated graphics)'},
  {id: 'high-performance', name: 'High performance (dedicated graphics)'},
] as const;

/** 显卡: the card used from the next start, with a restart offered. */
function GraphicsCardRow() {
  const chosen = signal(GraphicsCard.preference());
  const pick = async (id: string) => {
    if (id === chosen() || !GraphicsCard.set(id)) return;
    chosen.set(id);
    const answer = await AlertDialog.show({
      title: tr('Graphics card'),
      description: tr(
        'Lumtub uses the new graphics card after a restart. Restart now?',
      ),
      actions: [
        {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
        {id: 'restart', label: tr('Restart now')},
      ],
      closeOnEscape: true,
    });
    if (answer.action === 'restart') Application.restart();
  };
  return (
    <SettingRow
      icon="monitorPlay"
      title={tr('Graphics card')}
      pick={{
        items: GRAPHICS_CARDS.map(g => ({value: g.id, title: tr(g.name)})),
        value: chosen(),
        onChange: v => void pick(v),
      }}
    />
  );
}

/** The 画质增强 tiers this device offers (`UpscaleShaders.offered`). */
function offeredUpscalings() {
  const offered = Upscale.offered();
  return UPSCALINGS.filter(u => offered.includes(u.id));
}

/** X11 compatibility mode (`_X11ModeSwitch`): the window through XWayland,
 * from the next start, with a restart offered. */
function X11ModeRow() {
  const on = signal(X11Mode.enabled());
  const change = async (next: boolean) => {
    if (!X11Mode.set(next)) return;
    on.set(next);
    const answer = await AlertDialog.show({
      title: tr('Takes effect after a restart'),
      description: tr(
        'Lumtub uses the new display mode after it restarts. Restart now?',
      ),
      actions: [
        {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
        {id: 'restart', label: tr('Restart now')},
      ],
      closeOnEscape: true,
    });
    if (answer.action === 'restart') Application.restart();
  };
  return (
    <SwitchRow
      icon="layout"
      title={tr('X11 compatibility mode')}
      subtitle={tr(
        'Draws the window through XWayland so pinning and picture in picture stay on top; may look slightly blurry with display scaling',
      )}
      checked={on()}
      onChange={next => void change(next)}
    />
  );
}

/** What each option shown means and when a change takes effect. */
const MPV_OPTIONS: Record<string, [string, string]> = {
  hwdec: ['Hardware decoding method', 'Next segment'],
  scale: ['Video scaling algorithm', 'Immediately'],
  deband: ['Debanding', 'Immediately'],
  interpolation: ['Frame interpolation', 'Next segment'],
  'vd-lavc-dr': ['Decode directly to video memory', 'Next segment'],
  'video-sync': ['Video sync', 'Immediately'],
  autosync: ['Auto sync', 'Immediately'],
  af: ['Audio filter', 'Immediately'],
  'cache-secs': ['Cache read-ahead time', 'Immediately'],
  'demuxer-max-bytes': ['Cache memory limit', 'Immediately'],
  'volume-max': ['Max volume', 'Immediately'],
  cache: ['Network cache mode', 'Immediately'],
  'audio-device': ['Audio output device', 'Immediately'],
};

/** 高级 libmpv 选项: the options handed to libmpv, and a way back to the
 * player's defaults (`_AdvancedOptions`). */
function AdvancedOptions() {
  const open = signal(false);
  const options = signal(Playback.options());
  const shown = () => options().filter(o => o.custom || o.name in MPV_OPTIONS);
  return (
    <View>
      <SettingRow
        icon="slidersHorizontal"
        title={tr('Advanced libmpv options')}
        subtitle={tr('See the options passed to libmpv, or restore defaults')}
        onPress={() => (
          options.set(Playback.options()),
          (expanding(EXPAND.tile, EASE_IN_POINTS), open.set(!open()))
        )}
      >
        <Icon
          name={open() ? 'caretUp' : 'caretDown'}
          size={16}
          tone="muted-foreground"
        />
      </SettingRow>
      <If when={open()}>
        <View
          style={{
            paddingHorizontal: space.lg,
            paddingBottom: space.md,
            gap: space.sm,
          }}
        >
          <Each of={shown()}>
            {o => {
              const [what, when] = o().custom
                ? ['Custom options', 'Immediately or next video']
                : MPV_OPTIONS[o().name];
              return (
                <View
                  style={{
                    flexDirection: 'row',
                    gap: space.md,
                    alignItems: 'center',
                  }}
                >
                  <View style={{flex: 1, gap: 2}}>
                    <Text
                      class="text-foreground"
                      style={{fontSize: type.caption, fontFamily: 'monospace'}}
                    >
                      {o().name}
                    </Text>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption}}
                    >
                      {tr('{0} · takes effect {1}', tr(what), tr(when))}
                    </Text>
                  </View>
                  <Text
                    class="text-primary select-text"
                    style={{
                      fontSize: type.caption,
                      fontFamily: 'monospace',
                      numberOfLines: 2,
                      maxWidth: 260,
                    }}
                  >
                    {o().value === '' ? tr('(None)') : o().value}
                  </Text>
                </View>
              );
            }}
          </Each>
          <View style={{flexDirection: 'row'}}>
            <Button
              label={tr('Restore all player defaults')}
              icon="arrowCounterClockwise"
              variant="secondary"
              onPress={() => (
                restorePlayerDefaults(),
                options.set(Playback.options())
              )}
            />
          </View>
        </View>
      </If>
    </View>
  );
}

/** What the GPU decodes in hardware, codec by codec, what plays now and
 * how its range is shown, and on Windows the graphics adapters and the
 * Store's extensions (`_DecoderStatus`). */
function DecodingStatus() {
  const open = signal(false);
  const status = formatStatus;
  const windows = platform.os === 'windows';
  const store = signal<WindowsVideo | null>(null);
  const label = (height: number) =>
    status().adapter === null
      ? tr('Not verified yet')
      : height > 0
        ? status().decoder
        : tr('Software decoding verified');
  const now = decoding;
  const codec = () =>
    now() === null
      ? tr('No video played yet')
      : (now()!.codec?.toLowerCase() ?? tr('Not verified yet'));
  const method = () => {
    const hwdec = now()?.hwdec?.trim() ?? '';
    if (now() === null) return tr('Not verified yet');
    return hwdec === '' || hwdec === 'no' || hwdec === 'none'
      ? tr('Software decoding verified')
      : hwdec;
  };
  const caption = (text: string, tone = 'text-foreground') => (
    <Text class={tone} style={{fontSize: type.caption}}>
      {text}
    </Text>
  );
  const pair = (left: string, right: JSX.Element) => (
    <View
      style={{
        flexDirection: 'row',
        justifyContent: 'space-between',
        alignItems: 'center',
        gap: space.md,
      }}
    >
      {caption(left)}
      {right}
    </View>
  );
  const extension = (title: string, state: string, address: string) =>
    pair(
      title,
      state === 'missing' ? (
        <Button
          label={tr('View in Store')}
          variant="ghost"
          size="sm"
          onPress={() => void openUrl(address)}
        />
      ) : state === 'present' ? (
        caption(tr('Installed'), 'text-primary')
      ) : (
        caption(tr('Not verified yet'), 'text-muted-foreground')
      ),
    );
  const toggle = () => {
    formatStatus.set(Formats.status());
    if (!open() && windows && store() === null)
      void Formats.windowsVideo().then(found => store.set(found));
    expanding(EXPAND.tile, EASE_IN_POINTS);
    open.set(!open());
  };
  return (
    <View>
      <SettingRow
        icon="gauge"
        title={tr('Decoding status')}
        subtitle={tr('Current: {0} · {1}', codec(), method())}
        onPress={toggle}
      >
        <Icon
          name={open() ? 'caretUp' : 'caretDown'}
          size={16}
          tone="muted-foreground"
        />
      </SettingRow>
      <If when={open()}>
        <View
          style={{
            paddingHorizontal: space.lg,
            paddingBottom: space.md,
            gap: space.xs,
          }}
        >
          <If when={windows}>
            {pair(
              'GPU',
              caption(
                store()?.gpus.length
                  ? store()!.gpus.join('\n')
                  : (status().adapter ?? tr('Not detected or unreadable')),
                'text-muted-foreground',
              ),
            )}
          </If>
          {pair(
            tr('Current decoding method'),
            <Button
              label={tr('Detect')}
              variant="secondary"
              size="sm"
              disabled={!playing()}
              onPress={() => void inspect()}
            />,
          )}
          {caption(
            tr('Video: {0}\nMethod: {1}', codec(), method()),
            'text-muted-foreground',
          )}
          {caption(tr('Dynamic range'))}
          {caption(
            tr(
              'Video: {0}\nScreen: {1}\nPath: {2}\nShown as: {3}',
              ...rangeLabels(now()),
            ),
            'text-muted-foreground',
          )}
          <Each
            of={
              [
                ['H.264', status().h264],
                ['VP9', status().vp9],
                ['AV1', status().av1],
              ] as const
            }
          >
            {row =>
              pair(
                tr('{0} hardware decoding', row()[0]),
                caption(
                  label(row()[1]),
                  status().adapter !== null && row()[1] > 0
                    ? 'text-primary'
                    : 'text-muted-foreground',
                ),
              )
            }
          </Each>
          <If
            when={windows}
            else={caption(
              tr(
                'The status updates only after a video in that format has played.',
              ),
              'text-muted-foreground',
            )}
          >
            {extension(
              'VP9 Video Extensions',
              store()?.vp9 ?? 'unknown',
              'https://apps.microsoft.com/detail/9n4d0msmp0pt',
            )}
            {extension(
              'AV1 Video Extension',
              store()?.av1 ?? 'unknown',
              'https://apps.microsoft.com/detail/9mvzqvxjbq9v',
            )}
            {caption(
              tr(
                "Status updates only after a matching codec actually plays. Store extensions are Windows Media Foundation components. Lumtub doesn't need them, and they can't give hardware decoding to unsupported graphics cards.",
              ),
              'text-muted-foreground',
            )}
          </If>
        </View>
      </If>
    </View>
  );
}

/** The decoding status's dynamic range lines (lib/dynamic_range.dart):
 * the video, the screen, the way the picture takes and what is seen,
 * from the player's figures [f]. HDR shows as HDR only where the renderer
 * targets PQ or HLG. */
function rangeLabels(
  f: PlayerFigures | null,
): [string, string, string, string] {
  const transfer = f?.transfer ?? '';
  if (!transfer) {
    return [
      tr('Not verified yet'),
      tr('Not reported by the system'),
      tr('Not verified yet'),
      tr('Not confirmed'),
    ];
  }
  const hdr = (gamma: string) => gamma === 'pq' || gamma === 'hlg';
  const kind =
    transfer === 'pq'
      ? 'HDR10 (PQ)'
      : transfer === 'hlg'
        ? 'HLG'
        : tr('Standard range');
  const primaries = f?.primaries ?? '';
  const video = primaries ? `${kind} · ${primaries.toUpperCase()}` : kind;
  const screen = tr('Not reported by the system');
  if (!hdr(transfer)) {
    return [video, screen, tr('Standard range picture'), tr('Standard range')];
  }
  return hdr(f?.target ?? '')
    ? [video, screen, tr('HDR10 layer under the window'), 'HDR']
    : [
        video,
        screen,
        tr('mpv maps HDR to standard range'),
        tr('HDR mapped to standard range'),
      ];
}

/** Piped servers / Invidious instances (lib/ui/pages/relay_servers_page.dart):
 * the fastest server automatically or one, each server's last speed, and
 * the public list downloaded again. */
function RelayServers(props: {kind: 'piped' | 'invidious'; page?: boolean}) {
  const piped = props.kind === 'piped';
  const list = signal<RelayList>(Relays.servers(props.kind));
  const busy = signal('');
  const typed = signal('');
  const run = async (label: string, update: boolean) => {
    if (busy() !== '') return;
    busy.set(label);
    try {
      list.set(await Relays.measure(props.kind, update));
    } finally {
      busy.set('');
    }
  };
  const custom = () =>
    playbackSource() === `${props.kind}Custom`
      ? piped
        ? pipedServer()
        : invidiousServer()
      : '';
  const automatic = () => playbackSource() === `${props.kind}Auto`;
  // The page opens with the servers' speeds asked once.
  effect(() => {
    if (props.page)
      untracked(() => {
        if (!list().servers.some(server => server.tried))
          void run(tr('Testing speed…'), false);
      });
  });
  const typedServer = () => Relays.normalize(typed());
  const updated = () => {
    const at = list().updated;
    if (at == null) return '';
    const day = new Date(at);
    return tr(
      ' · list updated {0}/{1} at {2}',
      day.getMonth() + 1,
      day.getDate(),
      `${String(day.getHours()).padStart(2, '0')}:${String(day.getMinutes()).padStart(2, '0')}`,
    );
  };
  const title = piped ? tr('Piped servers') : tr('Invidious instance');
  const option = (
    selected: boolean,
    label: string,
    onPress: () => void,
    note?: string,
    timing?: JSX.Element,
  ) => (
    <SettingRow
      icon="circle"
      leading={
        <Icon
          name={selected ? 'radioButton' : 'circle'}
          size={20}
          tone={selected ? 'primary' : 'muted-foreground'}
        />
      }
      title={label}
      subtitle={note}
      onPress={onPress}
    >
      {timing}
    </SettingRow>
  );
  return (
    <View>
      <If when={!props.page}>
        <SettingRow
          icon="gauge"
          title={title}
          subtitle={
            custom() !== ''
              ? tr('Current: {0}', custom())
              : piped
                ? tr(
                    'Current: automatically picks the fastest server. You can run a speed test or choose manually; the list updates daily',
                  )
                : tr(
                    'Current: automatically selects the fastest instance. You can run speed tests or choose manually; the list updates daily.',
                  )
          }
          onPress={() =>
            navigate({name: 'settings', category: 'network', sub: props.kind})
          }
        />
      </If>
      <If when={props.page}>
        <View
          style={{
            paddingLeft: space.xl,
            paddingBottom: space.md,
            gap: space.xs,
          }}
        >
          <View
            style={{
              flexDirection: 'row',
              gap: space.sm,
              paddingHorizontal: space.lg,
            }}
          >
            <Button
              label={tr('Speed test')}
              icon="gauge"
              onPress={() => void run(tr('Testing speed…'), false)}
            />
            <Button
              label={tr('Update list')}
              icon="arrowsClockwise"
              onPress={() =>
                void run(tr('Updating list and testing speed…'), true)
              }
            />
          </View>
          {option(
            automatic(),
            tr('Pick the fastest server automatically'),
            () => useRelay(props.kind),
            tr(
              'Retest speed every 3 hours and switch to the next server on failure',
            ),
          )}
          <If
            when={
              custom() !== '' &&
              !list().servers.some(server => server.address === custom())
            }
          >
            {option(
              true,
              custom(),
              () => undefined,
              tr('Manually entered address'),
            )}
          </If>
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.sm,
              paddingHorizontal: space.lg,
            }}
          >
            <TextInput
              value={typed()}
              placeholder={
                piped
                  ? tr('e.g. https://pipedapi.kavin.rocks')
                  : tr('For example https://yewtu.be')
              }
              accessibilityLabel={tr('Enter address manually…')}
              onChange={e => typed.set(e.value)}
              onSubmit={() => useRelay(props.kind, typed()) && typed.set('')}
              style={{width: 280, flexShrink: 1}}
            />
            <Button
              label={tr('Save')}
              onPress={() => useRelay(props.kind, typed()) && typed.set('')}
            />
          </View>
          <If when={typed().trim() !== ''}>
            <Text
              class={
                typedServer() == null
                  ? 'text-destructive'
                  : 'text-muted-foreground'
              }
              style={{fontSize: type.caption, paddingHorizontal: space.lg}}
            >
              {typedServer() == null
                ? piped
                  ? tr('Enter the Piped API address (https://…)')
                  : tr('Enter the Invidious instance address (https://…)')
                : tr('Will use {0}', typedServer() ?? '')}
            </Text>
          </If>
          <Text
            class="text-primary"
            style={{
              fontSize: type.caption,
              paddingTop: space.sm,
              paddingHorizontal: space.lg,
            }}
          >
            {`${busy() || tr('{0} in all, {1} reachable', list().servers.length, list().servers.filter(server => server.ms != null).length)}${updated()}`}
          </Text>
          <Each
            of={list().servers}
            key={(server: RelayServerRow) => server.address}
          >
            {server =>
              option(
                server().address === custom(),
                server().host,
                () => useRelay(props.kind, server().address),
                server().address,
                <Text
                  class={
                    server().ms == null
                      ? server().tried
                        ? 'text-destructive'
                        : 'text-muted-foreground'
                      : 'text-foreground'
                  }
                  style={{fontSize: type.caption}}
                >
                  {server().ms == null
                    ? server().tried
                      ? tr("Couldn't connect")
                      : tr('Not tested')
                    : `${server().ms} ms`}
                </Text>,
              )
            }
          </Each>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, paddingHorizontal: space.lg}}
          >
            {piped
              ? tr(
                  "The list updates daily from the official Piped docs (public-instances) and piped-instances.kavin.rocks. Speed tests only hit each server's /healthcheck; connecting doesn't guarantee playback. YouTube often blocks public servers, in which case Lumtub falls back to connecting to YouTube directly.",
                )
              : tr(
                  'The list is updated daily from api.invidious.io and keeps only https instances with the API enabled. Speed tests have the instance resolve a public short video; an instance counts as connectable only if it resolves. YouTube often blocks public instances, so on failure it automatically switches to direct YouTube connection.',
                )}
          </Text>
        </View>
      </If>
    </View>
  );
}

type RelayServerRow = RelayList['servers'][number];

/** Whether each network's server list is open; 播放来源 opens one. */

/** 播放来源 (`playbackSource`): a named-server choice opens that
 * network's list when no server is named yet. */
function PlaybackSourceRow(props: {
  open: (kind: 'piped' | 'invidious') => void;
}) {
  const name = () =>
    tr(PLAYBACK_SOURCES.find(s => s.id === playbackSource())?.name ?? '');
  const named = () =>
    playbackSource() === 'pipedCustom'
      ? ` ${pipedServer()}`
      : playbackSource() === 'invidiousCustom'
        ? ` ${invidiousServer()}`
        : '';
  const choose = (id: string) => {
    const kind = id.startsWith('piped') ? 'piped' : 'invidious';
    if (id === 'youtube') useChoice(playbackSource, PLAYBACK_SOURCES, id);
    else if (id.endsWith('Auto')) useRelay(kind);
    else if ((kind === 'piped' ? pipedServer() : invidiousServer()) !== '')
      useRelay(kind, kind === 'piped' ? pipedServer() : invidiousServer());
    else props.open(kind);
  };
  return (
    <SettingRow
      icon="hardDrives"
      title={tr('Playback source')}
      subtitle={tr(
        'Current: {0}{1}. Piped and Invidious servers fetch videos from YouTube for you, which avoids rate limits, but they will know which videos you watch. On failure, for livestreams, or when subtitles are on, connect directly to YouTube. When YouTube returns 429, they are tried automatically.',
        name(),
        named(),
      )}
      pick={{
        items: PLAYBACK_SOURCES.map(s => ({value: s.id, title: tr(s.name)})),
        value: playbackSource(),
        onChange: choose,
      }}
    />
  );
}

/** How encrypted DNS [id] is named (`DnsServer.label`). */
function dnsName(id: string, custom: string): string {
  if (id === 'custom') return custom ? tr('Custom: {0}', custom) : tr('Custom');
  return tr(DNS_SERVERS.find(d => d.id === id)?.name ?? 'Off (system DNS)');
}

/** The encrypted DNS server: a preset, or a DoH address typed in; a pick is
 * tried with a lookup (`_testDns`). */
function EncryptedDnsRow() {
  const asking = signal(false);
  const test = async (id: string, custom: string) => {
    const name = dnsName(id, custom);
    say(tr('Testing {0}…', name));
    try {
      const found = await Network.testDns(id, custom);
      say(
        tr(
          '{0} works: www.youtube.com → {1} in {2} ms',
          name,
          found.addresses.join(tr(', ')),
          found.ms,
        ),
      );
    } catch (e) {
      say(
        tr(
          "Can't reach {0} right now ({1}); the system DNS is used meanwhile",
          name,
          trMessage(e),
        ),
      );
    }
  };
  const choose = (id: string, custom = dnsCustomUrl()) => {
    useSecurity({dns: id, custom});
    if (id) void test(id, custom);
  };
  return (
    <>
      <SettingRow
        icon="hardDrives"
        title={tr('Encrypted DNS')}
        subtitle={tr(
          "Current: {0}. On a direct connection, host names are looked up over DNS-over-HTTPS so DNS can't be tampered with; if the server can't be reached, the system DNS is used. Through a proxy the proxy looks names up and this has no effect. Keep it off with Clash's TUN/fake-ip mode",
          dnsName(dnsServer(), dnsCustomUrl()),
        )}
        pick={{
          items: DNS_SERVERS.map(d => ({
            value: d.id || 'off',
            title:
              d.id === 'custom' && dnsServer() !== 'custom'
                ? tr('Custom…')
                : dnsName(d.id, dnsCustomUrl()),
          })),
          value: dnsServer() || 'off',
          onChange: v =>
            v === 'custom' ? asking.set(true) : choose(v === 'off' ? '' : v),
        }}
      />
      <If when={asking()}>
        <Prompt
          title={tr('Custom DoH address')}
          label={tr('e.g. https://dns.example.com/dns-query')}
          confirm={tr('Save')}
          initial={dnsCustomUrl()}
          help={text => {
            const url = Network.dnsAddress(text);
            return url ? tr('Will use {0}', url) : '';
          }}
          error={text =>
            Network.dnsAddress(text)
              ? ''
              : tr('Enter a DoH address starting with https://')
          }
          onDone={text => {
            asking.set(false);
            const url = text === undefined ? null : Network.dnsAddress(text);
            if (url) choose('custom', url);
          }}
        />
      </If>
    </>
  );
}

/** 网络检查 (lib/ui/diagnostics_dialog.dart): each kind of request tried
 * on its own; copied results hide the last part of each address. */
function NetworkCheckRow() {
  const open = signal(false);
  const checking = signal(false);
  const checks = signal<NetworkCheck[]>([]);
  const check = async () => {
    if (checking()) return;
    checking.set(true);
    checks.set([]);
    try {
      checks.set(await Diagnostics.network());
    } finally {
      checking.set(false);
    }
  };
  const state = (c: NetworkCheck) =>
    c.skipped ? '–' : c.ok ? 'OK' : tr('Failed');
  const masked = (text: string) =>
    text.replace(
      /\b\d{1,3}(\.\d{1,3}){3}\b|\b[0-9a-f]{1,4}(:[0-9a-f]{0,4}){4,7}\b/gi,
      ip =>
        ip.includes('.')
          ? ip.replace(/\.\d+$/, '.x')
          : `${ip.split(':').slice(0, 4).join(':')}:…`,
    );
  const report = () =>
    [
      `Lumtub ${appVersion()} · ${platform.os}`,
      '',
      tr('Network'),
      ...checks().map(
        c =>
          `${trMessage(c.name)}: ${state(c)}${c.ms == null ? '' : ` · ${c.ms} ms`}${c.route === '' ? '' : ` · ${trMessage(c.route)}`}${c.detail === '' ? '' : ` · ${masked(trMessage(c.detail))}`}`,
      ),
    ].join('\n');
  return (
    <View>
      <SettingRow
        icon="globe"
        title={tr('Network check')}
        subtitle={tr(
          'Tries the YouTube API, stream extraction, video servers, subtitles and thumbnails one by one, and shows whether each went through the proxy and where it came out',
        )}
        onPress={() => {
          expanding(EXPAND.tile, EASE_IN_POINTS);
          open.set(!open());
          if (open() && checks().length === 0) void check();
        }}
      >
        <Icon
          name={open() ? 'caretUp' : 'caretDown'}
          size={16}
          tone="muted-foreground"
        />
      </SettingRow>
      <If when={open()}>
        <View
          style={{
            paddingHorizontal: space.lg,
            paddingBottom: space.md,
            gap: space.sm,
          }}
        >
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr(
              'Each kind of request is tried on its own. The exit address is asked from Cloudflare; copied results hide its last part.',
            )}
          </Text>
          <View style={{flexDirection: 'row', gap: space.sm}}>
            <Button
              label={checking() ? tr('Checking…') : tr('Check again')}
              disabled={checking()}
              onPress={() => void check()}
            />
            <Button
              label={tr('Copy results')}
              icon="copy"
              disabled={checks().length === 0}
              onPress={() => void Clipboard.writeText(report())}
            />
          </View>
          <Each of={checks()}>
            {c => (
              <View style={{flexDirection: 'row', gap: space.md}}>
                <Icon
                  name={
                    c().skipped
                      ? 'minus'
                      : c().ok
                        ? 'checkCircle'
                        : 'warningCircle'
                  }
                  size={18}
                  tone={
                    c().skipped
                      ? 'muted-foreground'
                      : c().ok
                        ? 'primary'
                        : 'destructive'
                  }
                />
                <View style={{flexShrink: 1}}>
                  <Text class="text-foreground" style={{fontSize: type.body}}>
                    {`${trMessage(c().name)}${c().ms == null ? '' : `  ·  ${c().ms} ms`}`}
                  </Text>
                  <Text
                    class="text-muted-foreground select-text"
                    style={{fontSize: type.caption}}
                  >
                    {[c().route, c().detail]
                      .filter(t => t !== '')
                      .map(trMessage)
                      .join('\n')}
                  </Text>
                </View>
              </View>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

/** 屏蔽争议宗教团体 / 屏蔽国家宣传媒体 (lib/ui/pages/settings_subpages.dart
 * `_openBlockList`): the switch, each list ticked or not, and a list's
 * entries ticked one by one. */
function BlockListRows(props: {media: boolean; page?: boolean}) {
  const shown = signal('');
  const master = () => (props.media ? blockStateMedia() : blockGroups());
  const groups = () => (
    blockChoices(),
    BlockLists.groups(props.media ? 'state-media' : 'religion', language())
  );
  const title = props.media
    ? tr('Block state propaganda media')
    : tr('Block controversial religious groups');
  const onCount = () => groups().filter(g => g.on).length;
  const kinds = [
    ['channel', 'Channel names'],
    ['exact', 'Whole channel name'],
    ['handle', '@handles'],
    ['id', 'Channel ids'],
  ] as const;
  const tip = (text: string) => (
    <Text
      class="text-muted-foreground"
      style={{
        fontSize: type.caption,
        paddingHorizontal: space.lg,
        paddingVertical: space.xs,
      }}
    >
      {text}
    </Text>
  );
  return (
    <View>
      <If when={!props.page}>
        <SettingRow
          icon={props.media ? 'megaphone' : 'prohibit'}
          title={title}
          subtitle={
            !master()
              ? tr('Off')
              : props.media
                ? tr('On, blocking {0} kinds of media', onCount())
                : tr(
                    "On, {0} groups blocked; a search for a channel's exact name still finds it",
                    onCount(),
                  )
          }
          onPress={() =>
            navigate({
              name: 'settings',
              category: 'filters',
              sub: props.media ? 'media' : 'groups',
            })
          }
        />
      </If>
      <If when={props.page}>
        <View style={{paddingLeft: space.xl, paddingBottom: space.md}}>
          <SwitchRow
            icon={props.media ? 'megaphone' : 'prohibit'}
            title={title}
            subtitle={
              props.media
                ? `${tr('Channels and videos of the government propaganda outlets below are hidden from recommendations, Explore, related videos and search')}. ${tr('Only the channel name counts, so videos from other channels that repost or report on them still show. Editorially independent public broadcasters such as the BBC, NHK and PBS are not included. Searching for the exact channel name (case-sensitive) still finds them.')}`
                : `${tr("Channels and videos of the groups below are left out of recommendations, Explore, related videos and search; other channels' reports about them, and searches for their names, are not affected")}. ${tr("Searching for a channel's exact name (letter case included; not one character more or less) still finds that channel and its videos. Followed channels still show in subscriptions.")}`
            }
            checked={master()}
            onChange={on =>
              useFilterSwitch(props.media ? blockStateMedia : blockGroups, on)
            }
          />
          {tip(
            props.media
              ? tr(
                  'The list stays on this computer. Add any channel it misses under Privacy › Blocked channels.',
                )
              : tr(
                  'Tap a group to see its whole list and untick entries one by one. Only channel names, @handles and channel IDs are matched, never titles or descriptions, and the list stays on this computer. To block more, use Home & search › Title keyword filter, or Privacy › Blocked channels.',
                ),
          )}
          <Text
            class="text-primary"
            style={{
              fontSize: type.caption,
              paddingHorizontal: space.lg,
              paddingTop: space.sm,
            }}
          >
            {tr('Groups to block')}
          </Text>
          <Each of={groups()} key={(g: BlockGroup) => g.id}>
            {group => {
              const unticked = () =>
                group().entries.filter(e => allowedEntries().includes(e.key))
                  .length;
              const parts = () =>
                [
                  tr('{0} entries', group().entries.length),
                  ...(unticked() > 0 ? [tr('{0} unticked', unticked())] : []),
                  ...(group().notByDefault
                    ? [tr('Not blocked by default')]
                    : []),
                  group()
                    .entries.slice(0, 4)
                    .map(e => e.forms[0] ?? '')
                    .join(tr(', ')),
                ].join(' · ');
              return (
                <View>
                  <View
                    style={{
                      flexDirection: 'row',
                      alignItems: 'center',
                      opacity: master() ? 1 : 0.5,
                    }}
                  >
                    <Tick
                      checked={group().on}
                      label={group().label}
                      disabled={!master()}
                      onChange={on => useGroup(group().id, on, props.media)}
                    />
                    <View style={{flex: 1}}>
                      <SettingRow
                        icon="caretRight"
                        leading={<View />}
                        title={group().label}
                        subtitle={[
                          ...(group().note ? [tr(group().note ?? '')] : []),
                          parts(),
                        ].join('\n')}
                        onPress={() => (
                          expanding(EXPAND.tile, EASE_IN_POINTS),
                          shown.set(shown() === group().id ? '' : group().id)
                        )}
                      >
                        <Icon
                          name={
                            shown() === group().id ? 'caretUp' : 'caretDown'
                          }
                          size={16}
                          tone="muted-foreground"
                        />
                      </SettingRow>
                    </View>
                  </View>
                  <If when={shown() === group().id}>
                    <View
                      style={{paddingLeft: space.xl, paddingBottom: space.sm}}
                    >
                      <SwitchRow
                        icon="prohibit"
                        title={tr('Block this group')}
                        subtitle={
                          props.media
                            ? tr('Needs "Block state propaganda media" on')
                            : tr(
                                'Needs "Block controversial religious groups" on',
                              )
                        }
                        checked={group().on}
                        onChange={on => useGroup(group().id, on, props.media)}
                      />
                      <View
                        style={{
                          flexDirection: 'row',
                          gap: space.sm,
                          paddingHorizontal: space.lg,
                        }}
                      >
                        <Button
                          label={tr('Tick all')}
                          onPress={() =>
                            useEntries(
                              group().entries.map(e => e.key),
                              true,
                            )
                          }
                        />
                        <Button
                          label={tr('Untick all')}
                          onPress={() =>
                            useEntries(
                              group().entries.map(e => e.key),
                              false,
                            )
                          }
                        />
                      </View>
                      <Each
                        of={kinds.filter(([kind]) =>
                          group().entries.some(e => e.kind === kind),
                        )}
                      >
                        {kind => (
                          <View>
                            <Text
                              class="text-primary"
                              style={{
                                fontSize: type.caption,
                                paddingHorizontal: space.lg,
                                paddingTop: space.sm,
                              }}
                            >
                              {`${tr(kind()[1])} · ${group().entries.filter(e => e.kind === kind()[0]).length}`}
                            </Text>
                            <Each
                              of={group().entries.filter(
                                e => e.kind === kind()[0],
                              )}
                              key={(e: BlockEntry) => e.key}
                            >
                              {entry => (
                                <Tick
                                  checked={
                                    !allowedEntries().includes(entry().key)
                                  }
                                  label={entry().forms[0] ?? ''}
                                  disabled={!(group().on && master())}
                                  onChange={on => useEntries([entry().key], on)}
                                >
                                  <View style={{flexShrink: 1}}>
                                    <Text
                                      class="text-foreground"
                                      style={{fontSize: type.body}}
                                    >
                                      {entry().forms[0] ?? ''}
                                    </Text>
                                    <If when={entry().forms.length > 1}>
                                      <Text
                                        class="text-muted-foreground"
                                        style={{fontSize: type.caption}}
                                      >
                                        {entry().forms.slice(1).join(tr(', '))}
                                      </Text>
                                    </If>
                                  </View>
                                </Tick>
                              )}
                            </Each>
                          </View>
                        )}
                      </Each>
                      {tip(
                        tr(
                          '"Words in titles and channel names" block wherever they appear in a title or channel name; "Channel names" only count the channel name, which must be the name or start with it; @handles and channel ids must match exactly.',
                        ),
                      )}
                    </View>
                  </If>
                </View>
              );
            }}
          </Each>
          {tip(
            tr(
              'A channel is blocked when its name is one of these or starts with one, followed by a space or sign.',
            ),
          )}
          <SettingRow
            icon="arrowSquareOut"
            title={tr('Suggest a channel or report a mistake')}
            subtitle={tr(
              'The lists are public on GitHub, and anyone can add to them. Every entry needs a public source',
            )}
            onPress={() =>
              void openUrl(
                'https://github.com/0x696c757a696f/lumtub/issues/new?template=block_list.yml',
              )
            }
          />
        </View>
      </If>
    </View>
  );
}

/** "Lists of …" for the block lists in use and one waiting (`_blockListsVersion`). */
function blockListsVersion(): string {
  const day = (seconds: number) => {
    const t = new Date(seconds * 1000);
    return `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, '0')}-${String(t.getDate()).padStart(2, '0')}`;
  };
  const {version, waiting} = blockListVersion();
  const current = version > 0 ? day(version) : '?';
  return waiting != null
    ? tr(
        'Lists of {0}; those of {1} are used after a restart',
        current,
        day(waiting),
      )
    : tr('Lists of {0}', current);
}

/** A row whose picker sets [setting] to one of [list] (`pickFromDialog`). */
function ChoiceRow(props: {
  icon: IconName;
  title: string;
  list: readonly {id: string; name: string}[];
  setting: Signal<string>;
  subtitle: (name: string) => string;
  disabled?: boolean;
}) {
  const name = () =>
    tr(props.list.find(item => item.id === props.setting())?.name ?? '');
  return (
    <SettingRow
      icon={props.icon}
      title={props.title}
      subtitle={props.subtitle(name())}
      disabled={props.disabled}
      pick={{
        items: props.list.map(item => ({value: item.id, title: tr(item.name)})),
        value: props.setting(),
        onChange: v => useChoice(props.setting, props.list, v),
      }}
    />
  );
}

/** A list of what does what, one line each (`_showHelpSheet`). */
async function showHelp(
  title: string,
  rows: [string, string][],
): Promise<void> {
  await AlertDialog.show({
    title,
    description: rows.map(([what, does]) => `${what}: ${does}`).join('\n'),
    actions: [{id: 'ok', label: tr('OK'), role: 'cancel'}],
    closeOnEscape: true,
  });
}

/** What each site agreed on (`_showTlsSeen`). */
async function showKeyExchanges(): Promise<void> {
  const seen = Network.keyExchanges();
  await AlertDialog.show({
    title: tr('Key exchange by site'),
    description:
      seen.length === 0
        ? tr('No HTTPS connection yet since Lumtub started')
        : seen
            .map(
              site =>
                `${site.host}: ${site.postQuantum ? tr('{0}, post-quantum', site.group) : tr('{0}, not post-quantum', site.group)}`,
            )
            .join('\n'),
    actions: [{id: 'close', label: tr('Close'), role: 'cancel'}],
    closeOnEscape: true,
  });
}

/** What the mouse does over the video (`playerMouseHelp`). */
function mouseHelp(): [string, string][] {
  const name = (list: readonly {id: string; name: string}[], id: string) =>
    tr(list.find(item => item.id === id)?.name ?? '');
  return [
    [tr('Click the video'), tr('Play or pause')],
    [tr('Scroll wheel over the video'), name(WHEEL_GESTURES, wheelGesture())],
    [tr('Ctrl + wheel'), tr('Slow down or speed up playback')],
    [tr('Right click on the video'), name(RIGHT_CLICKS, rightClick())],
    [tr('Middle click on the video'), name(MIDDLE_CLICKS, middleClick())],
  ];
}

/** What a finger does on the video on a phone or tablet
 * (`playerGestureHelp`). */
function gestureHelp(): [string, string][] {
  const swipe = SMALL_PLAYER_SWIPES.find(s => s.id === smallPlayerSwipe());
  return [
    [tr('Tap the video'), tr('Show or hide the controls')],
    [tr('Double tap the video'), tr('Play or pause')],
    [tr('Hold on the video'), tr('Hold for 2x speed')],
    [
      tr('Swipe left or right'),
      tr('Seek; across the whole picture is up to 3 minutes'),
    ],
    [
      tr('Swipe up or down in fullscreen'),
      tr('Left half brightness, right half volume'),
    ],
    [tr('Swipe up or down outside fullscreen'), tr(swipe?.name ?? '')],
    [
      tr('Pinch with two fingers'),
      tr('Spread: fill the screen; pinch: show the whole picture'),
    ],
  ];
}

/** Every player key and what it does (`playerShortcutHelp`). */
function keyHelp(): [string, string][] {
  return shortcutNames()
    .filter(entry => keysOf(entry.action).length > 0)
    .map(entry => [
      keysOf(entry.action)
        .map(key => keymap.label(key))
        .join(', '),
      entry.title,
    ]);
}

export function SettingRow(props: {
  icon: IconName;
  leading?: JSX.Element;
  title: string;
  subtitle?: string;
  disabled?: boolean;
  onPress?: () => void;
  /** A choice among [items]: the row opens their list and shows the one
   * chosen under its name, as the Flutter app's `PopupItem`. */
  pick?: {
    items: PickerItem[];
    value: string;
    onChange: (value: string) => void;
    label?: string;
  };
  children?: JSX.Element;
}) {
  // A phone's row puts what does not fit beside the name under it.
  const narrow = () => windowSize().width < PHONE_BELOW;
  const subtitle = () =>
    props.subtitle ??
    props.pick?.items.find(item => item.value === props.pick?.value)?.title ??
    '';
  const style = () =>
    ({
      flexDirection: 'row',
      flexWrap: narrow() ? 'wrap' : 'nowrap',
      alignItems: 'center',
      gap: space.lg,
      paddingHorizontal: space.lg,
      paddingVertical: compact() ? space.xs : space.sm,
      minHeight: rowHeight(subtitle().length > 0),
      opacity: props.disabled ? 0.38 : 1,
    }) as const;
  const body = () => (
    <>
      {props.leading ?? <Icon name={props.icon} size={24} tone="foreground" />}
      <View style={{flex: 1, gap: 2, minWidth: narrow() ? 120 : undefined}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.title, fontWeight: '600'}}
        >
          {props.title}
        </Text>
        <If when={subtitle().length > 0}>
          <Text
            class="text-muted-foreground select-text"
            style={{fontSize: type.body}}
          >
            {subtitle()}
          </Text>
        </If>
      </View>
      {props.children}
    </>
  );
  const ripple = createRipple();
  const look = `${STATE_LAYER} focus-visible:ring-2 focus-visible:ring-ring`;
  return (
    <If
      when={props.pick}
      else={
        <If when={props.onPress} else={<View style={style()}>{body()}</View>}>
          {onPress => (
            <Pressable
              look="band"
              accessibilityLabel={props.title}
              disabled={props.disabled}
              onPress={onPress()}
              style={style()}
            >
              {body()}
            </Pressable>
          )}
        </If>
      }
    >
      {pick => (
        <PickMenu
          label={pick().label ?? props.title}
          searchLabel={tr('Search')}
          items={pick().items}
          value={pick().value}
          disabled={props.disabled}
          onChange={pick().onChange}
        >
          <View
            class={ripple.classes(look)}
            onPressDown={ripple.down}
            onPressUp={ripple.up}
            onLayout={ripple.measure}
            style={style()}
          >
            {ripple.layer(() => look)}
            {body()}
          </View>
        </PickMenu>
      )}
    </If>
  );
}

export function SwitchRow(props: {
  icon: IconName;
  title: string;
  subtitle?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <SettingRow icon={props.icon} title={props.title} subtitle={props.subtitle}>
      <OnOff
        label={props.title}
        checked={props.checked}
        disabled={props.disabled}
        onChange={props.onChange}
      />
    </SettingRow>
  );
}

const qualityLabel = (h: number) =>
  h === 0 ? tr('Auto (up to screen resolution)') : `${h}P`;

/** The scaling kinds' names (`_scaleModes`). */
const scaleNames = (): Record<string, string> => ({
  spline36: tr('Spline36 (default)'),
  bilinear: tr('Bilinear (lightest)'),
  lanczos: tr('Lanczos (sharper)'),
  ewa_lanczossharp: tr('EWA Lanczos Sharp (sharpest, heavy GPU load)'),
});
/** The normalization presets' names (`audioFilterPresets`). */
const normalizationNames = (): string[] => [
  tr('Close'),
  tr('Preset dynaudnorm (dynamic normalization)'),
  tr('Preset loudnorm (loudness normalization)'),
];
/** The play orders' names (`PlayOrder`). */
const playOrderNames = (): Record<PlayOrder, string> => ({
  pause: tr('Pause when finished'),
  listOrder: tr('Play in order'),
  singleCycle: tr('Loop one'),
  listCycle: tr('Loop list'),
  autoPlayRelated: tr('Autoplay next'),
});
/** A shortest length's name (`_durations`). */
const minLengthName = (minutes: number) =>
  minutes === 0
    ? tr('Any')
    : minutes === 1
      ? tr('1 minute')
      : tr(`${minutes} minutes`);
/** The controls' display times' names (`_hideTimes`). */
const hideTimeName = (seconds: number) =>
  ({
    0: tr('Never hide'),
    2: tr('2 seconds'),
    3: tr('3 seconds (default)'),
    5: tr('5 seconds'),
    10: tr('10 seconds'),
    30: tr('30 seconds (for screen readers)'),
  })[seconds] ?? String(seconds);
/** The seek durations offered, 1 to 30 seconds. */
const SEEKS = Array.from({length: 30}, (_, i) => i + 1);
const LONG_SEEKS = [5, 10, 15, 20, 30, 45, 60, 90, 120];
/** The volume steps offered, 1 to 20 %. */
const VOLUME_STEPS = Array.from({length: 20}, (_, i) => i + 1);
/** The startup volumes offered, in steps of 5 as the Flutter app's slider. */
const VOLUMES = Array.from({length: 21}, (_, i) => i * 5);
/** Steps a style picker offers: from [from] to [to] by [step]. */
function steps(from: number, to: number, step: number): number[] {
  const out: number[] = [];
  for (let i = 0; from + i * step <= to + 1e-9; i++)
    out.push(Math.round((from + i * step) * 100) / 100);
  return out;
}
/** The dialogs of the font and colour rows are open. */
const fontAsked = signal(false);
const colorAsked = signal(false);
/** Marks the font typed in among the fonts offered. */
const OTHER_FONT = '\u0000other';

/** The first subtitle's style (lib/ui/pages/settings_subpages.dart
 * `openSubtitleSettings`): it applies to a playing video at once. */
export function subtitleStyleEntries(): Entry[] {
  const look = subtitleLook;
  loadInstalledFonts();
  const known = () =>
    SUBTITLE_FONTS.some(f => f.id === look().font) ||
    installedFonts().includes(look().font);
  const fontName = (id: string) => {
    const known = SUBTITLE_FONTS.find(f => f.id === id);
    return known?.name ? tr(known.name) : id || tr('Default');
  };
  return [
    {
      title: tr('Font'),
      words: tr('First subtitle style'),
      row: () => (
        <>
          <SettingRow
            icon="textAUnderline"
            title={tr('Font')}
            subtitle={fontName(look().font)}
            pick={{
              label: `${tr('First subtitle style')} · ${tr('Font')}`,
              items: [
                ...SUBTITLE_FONTS.map(f => ({
                  value: f.id || 'default',
                  title: fontName(f.id),
                })),
                {
                  value: OTHER_FONT,
                  title: known()
                    ? tr('Other font…')
                    : tr('Other font: {0}', look().font),
                },
                // "Installed system fonts" (desktops).
                ...installedFonts()
                  .filter(name => !SUBTITLE_FONTS.some(f => f.id === name))
                  .map(name => ({value: name, title: name})),
              ],
              value: known() ? look().font || 'default' : OTHER_FONT,
              onChange: v =>
                v === OTHER_FONT
                  ? fontAsked.set(true)
                  : useSubtitleLook({font: v === 'default' ? '' : v}),
            }}
          />
          <If when={fontAsked()}>
            <SubtitleFontPrompt
              initial={known() ? '' : look().font}
              onDone={font => {
                fontAsked.set(false);
                if (font !== undefined) useSubtitleLook({font});
              }}
            />
          </If>
        </>
      ),
    },
    {
      title: tr('Size'),
      words: tr('First subtitle style'),
      row: () => (
        <SettingRow
          icon="textAa"
          title={tr('Size')}
          subtitle={`${new Intl.NumberFormat(locale(), {minimumFractionDigits: 1, maximumFractionDigits: 1}).format(look().scale)}×`}
          pick={{
            label: tr('Subtitle size'),
            items: steps(0.5, 3, 0.1).map(v => ({
              value: v.toFixed(1),
              title: `${v.toFixed(1)}×`,
            })),
            value: look().scale.toFixed(1),
            onChange: v => useSubtitleLook({scale: Number(v)}),
          }}
        />
      ),
    },
    {
      title: tr('Color'),
      words: tr('First subtitle style'),
      row: () => (
        <>
          <SettingRow
            icon="palette"
            title={tr('Color')}
            subtitle={colorLabel(look().color)}
            onPress={() => colorAsked.set(true)}
          >
            <Swatch
              rgb={look().color}
              label={colorLabel(look().color)}
              size={20}
            />
          </SettingRow>
          <If when={colorAsked()}>
            <SubtitleColorDialog
              color={look().color}
              onDone={color => {
                colorAsked.set(false);
                if (color !== undefined && color !== look().color)
                  useSubtitleLook({color});
              }}
            />
          </If>
        </>
      ),
    },
    {
      title: tr('Opacity'),
      words: tr('First subtitle style'),
      row: () => (
        <SettingRow
          icon="drop"
          title={tr('Opacity')}
          subtitle={`${Math.round(look().opacity * 100)}%`}
          pick={{
            label: `${tr('First subtitle style')} · ${tr('Opacity')}`,
            items: steps(0.1, 1, 0.1).map(v => ({
              value: v.toFixed(1),
              title: `${Math.round(v * 100)}%`,
            })),
            value: look().opacity.toFixed(1),
            onChange: v => useSubtitleLook({opacity: Number(v)}),
          }}
        />
      ),
    },
    {
      title: tr('Subtitle position'),
      row: () => (
        <SettingRow
          icon="alignBottom"
          title={tr('Subtitle position')}
          subtitle={tr(
            'Current: {0}% (100 is the bottom of the frame)',
            look().position,
          )}
          pick={{
            items: steps(0, 100, 5).map(v => ({
              value: String(v),
              title: `${v}%`,
            })),
            value: String(look().position),
            onChange: v => useSubtitleLook({position: Number(v)}),
          }}
        />
      ),
    },
    {
      title: tr('Outline thickness'),
      row: () => (
        <SettingRow
          icon="rectangleDashed"
          title={tr('Outline thickness')}
          subtitle={tr('Current: {0}', look().border.toFixed(1))}
          pick={{
            items: steps(0, 8, 0.5).map(v => ({
              value: v.toFixed(1),
              title: v.toFixed(1),
            })),
            value: look().border.toFixed(1),
            onChange: v => useSubtitleLook({border: Number(v)}),
          }}
        />
      ),
    },
    {
      title: tr('Background box'),
      row: () => (
        <SwitchRow
          icon="rectangle"
          title={tr('Background box')}
          subtitle={tr(
            'Add a semi-transparent black background behind subtitles instead of an outline',
          )}
          checked={look().background}
          onChange={on => useSubtitleLook({background: on})}
        />
      ),
    },
    {
      title: tr('Bold'),
      words: tr('First subtitle style'),
      row: () => (
        <SwitchRow
          icon="textB"
          title={tr('Bold')}
          checked={look().bold}
          onChange={on => useSubtitleLook({bold: on})}
        />
      ),
    },
    {
      title: tr('Restore default style'),
      row: () => (
        <SettingRow
          icon="arrowCounterClockwise"
          title={tr('Restore default style')}
        >
          <Button
            label={tr('Restore default style')}
            onPress={() => useSubtitleLook({...DEFAULT_SUBTITLE_LOOK})}
          />
        </SettingRow>
      ),
    },
    {
      title: tr('Size'),
      words: tr('Second subtitle style'),
      row: () => (
        <SettingRow
          icon="textAa"
          title={`${tr('Second subtitle style')} · ${tr('Size')}`}
          subtitle={tr(
            "While mpv draws subtitles, the second subtitle takes the first one's font and color; its size can be set.",
          )}
          pick={{
            items: steps(0.5, 3, 0.1).map(v => ({
              value: v.toFixed(1),
              title: `${v.toFixed(1)}×`,
            })),
            value: secondScale().toFixed(1),
            onChange: v => useSecondScale(Number(v)),
          }}
        />
      ),
    },
  ];
}

/** A loudest volume as the Flutter app names it (`_volumeMaxes`). */
const volumeLabel = (percent: number) =>
  percent === 100 ? tr('100% (no boost)') : `${percent}%`;
/** How many videos may download at a time (`maxConcurrentLimit`). */
const CONCURRENT = [1, 2, 3, 4, 5];
/** What the last import of a follow list came to. */
const imported = signal('');
/** Where the last export of the follow list went. */
const exported = signal('');

/** An automatic feed refresh's interval by name (`_feedIntervals`). */
function feedIntervalName(minutes: number): string {
  const names: Record<number, string> = {
    5: '5 minutes',
    10: '10 minutes',
    30: '30 minutes',
    60: '1 hour',
    180: '3 hours',
  };
  return tr(names[minutes] ?? '10 minutes');
}

/** The downloads at a time, read from the shared list when the row shows. */
const concurrent = signal(0);

/** The proxy choices (lib/network_proxy.dart `ProxyMode`). */
const proxyModes = (): {value: ProxyMode; title: string}[] => [
  {value: 'system', title: tr('Follow system (recommended)')},
  {value: 'none', title: tr('No proxy')},
  {value: 'manual', title: tr('Enter manually')},
];

/** The rows of group [id] this build has. */
/** What the rows that open the subtitle and translation pages say now. */
function subtitleSummary(): string {
  const tag = subtitleLanguage();
  const name = subtitleOriginal()
    ? tr("Video's own language")
    : tag === 'interface'
      ? tr('Interface language ({0})', languageName(language()))
      : languageName(tag);
  return `${modeTitle(subtitleMode())} · ${name} · ${subtitleLook().scale.toFixed(1)}×`;
}

const languageName = (tag: string) =>
  Languages.names(language(), [tag])[0] || tag;

/** The rows of a page inside a group. */
function subEntries(sub: SettingsSub): Entry[] {
  switch (sub) {
    case 'shortcuts':
      return shortcutEntries();
    case 'translation':
      return translationEntries();
    case 'sponsorblock':
      return sponsorEntries();
    case 'subtitles':
      return subtitleEntries();
    case 'speed':
      return [{title: '', row: () => <SpeedPage />}];
    case 'font':
      return [{title: '', row: () => <FontPage />}];
    case 'picture':
      return [{title: '', row: () => <AdjustmentRows />}];
    case 'blocked':
      return [{title: '', row: () => <BlockedPage />}];
    case 'groups':
      return [{title: '', row: () => <BlockListRows media={false} page />}];
    case 'media':
      return [{title: '', row: () => <BlockListRows media={true} page />}];
    case 'piped':
      return [{title: '', row: () => <RelayServers kind="piped" page />}];
    case 'invidious':
      return [{title: '', row: () => <RelayServers kind="invidious" page />}];
    case 'components':
      return [{title: '', row: () => <ComponentsRow page />}];
    case 'servers':
      return [{title: '', row: () => <ConnectedServers page />}];
  }
}

/** "Subtitle settings" (`openSubtitleSettings`). */
function subtitleEntries(): Entry[] {
  // The first style's four rows, the general ones, then the second's size.
  const style = subtitleStyleEntries();
  return [
    {
      title: tr('Turn on subtitles automatically'),
      row: () => <SubtitleModeRow />,
    },
    ...(subtitleMode() === 'foreign'
      ? [
          {
            title: tr('Languages I understand'),
            row: () => <KnownLanguagesRow />,
          },
        ]
      : []),
    {
      title: tr('First subtitle language'),
      words: tr('Subtitle language'),
      row: () => <SubtitleLanguageRow />,
    },
    {
      title: tr('Second subtitle language'),
      words: tr('Subtitle language'),
      row: () => <SecondLanguageRow />,
    },
    tipEntry(() =>
      subtitleMode() === 'off'
        ? tr(
            'Turn on “Turn on subtitles automatically” first, so the second subtitle can show by itself.',
          )
        : tr(
            'The first subtitle is shown in the first subtitle language, translated by YouTube when the video has none in it. The second subtitle appears above it; "Video\'s own language" is the subtitle in the language spoken in the video. It is hidden when it matches the first.',
          ),
    ),
    headerEntry(tr('First subtitle style')),
    ...style.slice(0, 4),
    headerEntry(tr('Second subtitle style')),
    ...style.slice(-1),
    headerEntry(tr('General')),
    {
      title: tr('Subtitles rendered by mpv (libass)'),
      row: () => (
        <SwitchRow
          icon="stack"
          title={tr('Subtitles rendered by mpv (libass)')}
          subtitle={tr(
            'Supports styled subtitles; when off, the UI draws them, using fewer resources',
          )}
          checked={libassSubtitles()}
          onChange={on => useSwitch(libassSubtitles, on)}
        />
      ),
    },
    {
      title: tr('Subtitles in picture in picture'),
      row: () => (
        <SwitchRow
          icon="pictureInpicture"
          title={tr('Subtitles in picture in picture')}
          checked={pipSubtitles()}
          onChange={on => useSmallSubtitles({pip: on})}
        />
      ),
    },
    {
      title: tr('Subtitles in the mini player'),
      row: () => (
        <SwitchRow
          icon="closedCaptioning"
          title={tr('Subtitles in the mini player')}
          checked={miniPlayerSubtitles()}
          onChange={on => useSmallSubtitles({mini: on})}
        />
      ),
    },
    ...style.slice(4, -1),
    tipEntry(() =>
      tr(
        'Subtitles are fetched by yt-dlp; auto-generated subtitles are used when no manual ones exist. Language and enable settings take effect from the next video; styles apply immediately.',
      ),
    ),
  ];
}

/** "Customize shortcuts" (`showShortcutSettings`). */
function shortcutEntries(): Entry[] {
  return [
    {
      title: tr('Reset all'),
      row: () => (
        <SettingRow
          icon="keyboard"
          title={tr('Customize shortcuts')}
          subtitle={tr('0-9 and the media keys stay as they are.')}
        >
          <Button label={tr('Reset all')} onPress={() => useShortcutReset()} />
        </SettingRow>
      ),
    },
    ...shortcutNames().map(entry => ({
      title: entry.title,
      row: () => <ShortcutRow action={entry.action} title={entry.title} />,
    })),
  ];
}

/** "SponsorBlock" (`openSponsorBlock`). */
function sponsorEntries(): Entry[] {
  const off = () => !sponsorBlock();
  return [
    {
      title: tr('Enable SponsorBlock'),
      row: () => (
        <SwitchRow
          icon="airplaneTakeoff"
          title={tr('Enable SponsorBlock')}
          subtitle={tr(
            'Automatically skip sponsors, self-promotion and other segments',
          )}
          checked={sponsorBlock()}
          onChange={on => useSwitch(sponsorBlock, on)}
        />
      ),
    },
    {
      title: tr('Show a notice when skipping'),
      row: () => (
        <SwitchRow
          icon="bell"
          title={tr('Show a notice when skipping')}
          disabled={off()}
          checked={sponsorNotice()}
          onChange={on => useSwitch(sponsorNotice, on)}
        />
      ),
    },
    {
      title: tr('Cut them out of downloads'),
      row: () => (
        <SwitchRow
          icon="scissors"
          title={tr('Cut them out of downloads')}
          subtitle={tr(
            'Downloaded videos leave these segments out, cut at keyframes without encoding again',
          )}
          disabled={off()}
          checked={sponsorCut()}
          onChange={on => useSwitch(sponsorCut, on)}
        />
      ),
    },
    headerEntry(tr('Segment types to skip')),
    ...SPONSOR_CATEGORIES.map(category => ({
      title: tr(category.name),
      row: () => (
        <View style={{paddingHorizontal: space.sm}}>
          <Tick
            trailing
            label={tr(category.name)}
            disabled={off()}
            checked={sponsorCategories().includes(category.id)}
            onChange={on => useSponsorCategory(category.id, on)}
          >
            <Icon name="scissors" size={24} tone="foreground" />
            <View style={{flex: 1, gap: 2}}>
              <Text
                class="text-foreground"
                style={{fontSize: type.title, fontWeight: '600'}}
              >
                {tr(category.name)}
              </Text>
              <Text class="text-muted-foreground" style={{fontSize: type.body}}>
                {tr(category.detail)}
              </Text>
            </View>
          </Tick>
        </View>
      ),
    })),
    tipEntry(() =>
      tr(
        'Segment data comes from the SponsorBlock community (sponsor.ajay.app). Lookups send only the first 4 characters of the video ID hash, never your account or watch history.',
      ),
    ),
  ];
}

function entries(id: string): Entry[] {
  switch (id) {
    case 'account':
      return [
        {
          title: tr('YouTube account'),
          words: tr(
            'Browser sign-in, Google sign-in, syncing subscriptions and playlists',
          ),
          row: () => <AccountSettings />,
        },
        {
          title: tr('Subscribe when following'),
          words: tr('Subscribe when following'),
          row: () => (
            <SwitchRow
              icon="stack"
              title={tr('Also subscribe on YouTube when you follow a channel')}
              subtitle={tr(
                'When signed in, following and unfollowing also subscribes or unsubscribes on your YouTube account',
              )}
              checked={syncFollowToYoutube()}
              onChange={on => useSwitch(syncFollowToYoutube, on)}
            />
          ),
        },
        {
          title: tr('Sync watch history to YouTube'),
          words: tr('Sync watch history to YouTube'),
          row: () => (
            <SwitchRow
              icon="clockCounterClockwise"
              title={tr('Sync watch history to YouTube')}
              subtitle={tr(
                'With the browser sign-in, videos watched in Lumtub are also added to your YouTube watch history, which YouTube uses for recommendations. Off by default; nothing is synced in incognito mode or when local history is off',
              )}
              checked={syncHistoryToYoutube()}
              onChange={on => useSwitch(syncHistoryToYoutube, on)}
            />
          ),
        },
        {
          title: tr('Show the number of new notifications'),
          words: tr('Show the number of new notifications'),
          row: () => (
            <SwitchRow
              icon="bell"
              title={tr('Show the number of new notifications')}
              subtitle={tr(
                'With the browser sign-in, the bell shows how many YouTube notifications are new, asked every 15 minutes. Off, nothing is asked and no number shows; the bell still opens the list',
              )}
              checked={bellCount()}
              onChange={on => {
                useSwitch(bellCount, on);
                updateBell();
              }}
            />
          ),
        },
        {
          title: tr('Scrobble songs to ListenBrainz'),
          words: tr('Listening history, scrobbling, music'),
          row: () => <ScrobbleSettings />,
        },
      ];
    case 'play':
      return [
        {
          title: tr('Speed settings'),
          words: tr('Playback speed'),
          row: () => (
            <OpenRow
              icon="gauge"
              title={tr('Speed settings')}
              subtitle={tr(
                'Default {0}x, {1} presets available',
                Number(defaultSpeed().toFixed(2)),
                speeds().length,
              )}
              category="play"
              sub="speed"
            />
          ),
        },
        {
          title: tr('Autoplay'),
          row: () => (
            <SwitchRow
              icon="playFill"
              title={tr('Autoplay')}
              subtitle={tr('Start playing as soon as a video opens')}
              checked={autoPlay()}
              onChange={on => useSwitch(autoPlay, on)}
            />
          ),
        },
        {
          title: tr('Playback order'),
          words: tr('Autoplay next, loop'),
          row: () => (
            <SettingRow
              icon="repeat"
              title={tr('Playback order')}
              pick={{
                items: PLAY_ORDERS.map(o => ({
                  value: o,
                  title: playOrderNames()[o],
                })),
                value: playOrder(),
                onChange: v => usePlayOrder(v as PlayOrder),
              }}
            />
          ),
        },
        {
          title: tr('Resume from last position'),
          words: tr('Resume progress'),
          row: () => (
            <SwitchRow
              icon="clockCounterClockwise"
              title={tr('Resume from last position')}
              subtitle={
                recordProgress()
                  ? tr(
                      'Jump to where you left off when reopening an unfinished video',
                    )
                  : tr('Needs Save playback position in Privacy settings')
              }
              checked={resumePlayback()}
              onChange={useResumePlayback}
            />
          ),
        },
        {
          title: tr('In-app mini player'),
          words: tr('mini player leave watch page floating'),
          row: () => (
            <SwitchRow
              icon="pictureInpicture"
              title={tr('In-app mini player')}
              subtitle={tr(
                'Keep the video playing in the mini player when leaving the watch page; off stops playback',
              )}
              checked={miniPlayer()}
              onChange={on => useSwitch(miniPlayer, on)}
            />
          ),
        },
        {
          title: tr('Remove from Watch later when finished'),
          words: tr('watch later auto remove'),
          row: () => (
            <SwitchRow
              icon="clock"
              title={tr('Remove from Watch later when finished')}
              subtitle={tr(
                'Videos in Watch later leave the list once played to the end',
              )}
              checked={watchLaterAutoRemove()}
              onChange={on => useSwitch(watchLaterAutoRemove, on)}
            />
          ),
        },
        {
          title: tr('Remember speed and volume per channel'),
          words: tr('channel speed volume'),
          row: () => (
            <SwitchRow
              icon="slidersHorizontal"
              title={tr('Remember speed and volume per channel')}
              subtitle={tr(
                "The speed and volume you set on a channel's videos are used again the next time that channel plays",
              )}
              checked={rememberChannelPlayback()}
              onChange={on => {
                if (!on) forgetChannels();
                useSwitch(rememberChannelPlayback, on);
              }}
            />
          ),
        },
        {
          title: tr('Auto fullscreen'),
          row: () => (
            <SwitchRow
              icon="cornersOut"
              title={tr('Auto fullscreen')}
              subtitle={tr('Go fullscreen when a video starts playing')}
              checked={autoFullscreen()}
              onChange={on => useSwitch(autoFullscreen, on)}
            />
          ),
        },
        {
          title: tr('Exit fullscreen automatically'),
          row: () => (
            <SwitchRow
              icon="cornersIn"
              title={tr('Exit fullscreen automatically')}
              subtitle={tr(
                'Exit fullscreen when a video ends and nothing is next',
              )}
              checked={exitFullscreenOnEnd()}
              onChange={on => useSwitch(exitFullscreenOnEnd, on)}
            />
          ),
        },
        {
          title: tr('Lights off while playing'),
          words: tr('Cinema mode'),
          row: () => (
            <SwitchRow
              icon="lightbulb"
              title={tr('Lights off while playing')}
              subtitle={tr(
                'Dims everything but the video while it plays, back when paused',
              )}
              checked={autoLightsOff()}
              onChange={on => useSwitch(autoLightsOff, on)}
            />
          ),
        },
        {
          title: tr('Lights-off darkness'),
          words: tr('Cinema mode'),
          row: () => (
            <SettingRow
              icon="moon"
              title={tr('Lights-off darkness')}
              subtitle={tr(
                'Everything but the video goes {0}% dark',
                lightsOffDim(),
              )}
              pick={{
                items: LIGHTS_OFF_DIMS.map(d => ({
                  value: String(d),
                  title: `${d}%`,
                })),
                value: String(lightsOffDim()),
                onChange: v => useLightsOffDim(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Pause when minimized'),
          words: tr('Background playback'),
          row: () => (
            <SwitchRow
              icon="minus"
              title={tr('Pause when minimized / play when restored')}
              checked={pauseOnMinimize()}
              onChange={on => useSwitch(pauseOnMinimize, on)}
            />
          ),
        },
        // Phones and tablets play only the sound in the background anyway,
        // unless the video goes on in picture in picture (Flutter's
        // settings_sections.dart).
        ...(touchFirst && !tv()
          ? [
              {
                title: tr('Picture in picture when leaving the app'),
                words: tr('Background playback'),
                row: () => (
                  <SwitchRow
                    icon="pictureInpicture"
                    title={tr('Picture in picture when leaving the app')}
                    subtitle={tr(
                      'Keeps the playing video in a small window when you switch to another app; when off, its sound plays on in the background',
                    )}
                    checked={pipOnLeave()}
                    onChange={on => useSwitch(pipOnLeave, on)}
                  />
                ),
              },
            ]
          : []),
        ...(!touchFirst
          ? [
              {
                title: tr('Audio only when minimized'),
                words: tr('Background playback'),
                row: () => (
                  <SwitchRow
                    icon="headphones"
                    title={tr('Audio only when minimized')}
                    subtitle={
                      pauseOnMinimize()
                        ? tr('Not needed while Pause when minimized is on')
                        : tr(
                            'Decode no picture while the window is minimized or in the tray; restored with the window',
                          )
                    }
                    checked={audioOnlyInBackground()}
                    disabled={pauseOnMinimize()}
                    onChange={on => useSwitch(audioOnlyInBackground, on)}
                  />
                ),
              },
            ]
          : []),
        {
          title: tr('Show related videos on the video page'),
          row: () => (
            <SwitchRow
              icon="filmReel"
              title={tr('Show related videos on the video page')}
              subtitle={tr(
                'Found by title search; when off, autoplay plays only the queue',
              )}
              checked={showRelated()}
              onChange={on => useSwitch(showRelated, on)}
            />
          ),
        },
        {
          title: tr('Expand video description by default'),
          row: () => (
            <SwitchRow
              icon="textAlignLeft"
              title={tr('Expand video description by default')}
              checked={expandDescription()}
              onChange={on => useSwitch(expandDescription, on)}
            />
          ),
        },
      ];
    case 'sound':
      return [
        {
          title: tr('Default audio quality'),
          words: tr('audio bitrate data saver'),
          row: () => (
            <SettingRow
              icon="musicNotes"
              title={tr('Default audio quality')}
              subtitle={tr(
                'Current: {0}',
                tr(
                  AUDIO_QUALITIES.find(a => a.id === audioQuality())?.name ??
                    'Highest',
                ),
              )}
              pick={{
                items: AUDIO_QUALITIES.map(a => ({
                  value: a.id,
                  title: tr(a.name),
                })),
                value: audioQuality(),
                onChange: v => useFormats({audio: v}),
              }}
            />
          ),
        },
        {
          title: tr('Dubbed audio'),
          row: () => (
            <SettingRow
              icon="musicNotes"
              title={tr('Dubbed audio')}
              subtitle={tr(
                'Current: {0}',
                tr(DUBBED_AUDIO.find(d => d.id === dubbedAudio())!.name),
              )}
              pick={{
                items: DUBBED_AUDIO.map(d => ({
                  value: d.id,
                  title: tr(d.name),
                })),
                value: dubbedAudio(),
                onChange: useDubbedAudio,
              }}
            />
          ),
        },
        {
          title: tr('Audio output device'),
          words: tr('Sound card headphones speakers'),
          row: () => <AudioDeviceRow />,
        },
        {
          title: tr('Player volume'),
          row: () => (
            <SettingRow
              icon="speakerHigh"
              title={tr('Player volume')}
              subtitle={tr('Startup volume: {0}%', defaultVolume())}
              pick={{
                items: VOLUMES.map(v => ({value: String(v), title: `${v}%`})),
                value: String(defaultVolume()),
                onChange: v => useDefaultVolume(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Max volume'),
          words: tr('Volume boost'),
          row: () => (
            <SettingRow
              icon="speakerHigh"
              title={tr('Max volume')}
              subtitle={tr(
                'Current: {0}. Above 100% boosts quiet videos',
                volumeLabel(volumeMax()),
              )}
              pick={{
                items: VOLUME_MAXES.map(v => ({
                  value: String(v),
                  title: volumeLabel(v),
                })),
                value: String(volumeMax()),
                onChange: v => usePlaybackMore({volumeMax: Number(v)}),
              }}
            />
          ),
        },
        {
          title: tr('Volume normalization'),
          words: `${tr('loudnorm dynaudnorm af loudness')} ${tr('Custom audio filter')}`,
          row: () => <NormalizationRow />,
        },
        {
          title: tr('Volume balance'),
          words: tr(
            'Evens out loudness between videos and within one; 0% turns it off',
          ),
          row: () => (
            <SettingRow
              icon="waveform"
              title={tr('Volume balance')}
              subtitle={`${volumeBalance() === 0 ? tr('Off') : `${volumeBalance()}%`} · ${tr('Evens out loudness between videos and within one; 0% turns it off')}`}
              pick={{
                items: VOLUME_BALANCES.map(v => ({
                  value: String(v),
                  title: v === 0 ? tr('Off') : `${v}%`,
                })),
                value: String(volumeBalance()),
                onChange: v => useVolumeBalance(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Skip silence'),
          words: tr('Silence skip silent pauses faster'),
          row: () => (
            <SwitchRow
              icon="fastForward"
              title={tr('Skip silence')}
              subtitle={tr(
                'Plays silent stretches of a video faster. Not used for livestreams; the speed menu may show 4X while it skips',
              )}
              checked={skipSilence()}
              onChange={on => useSwitch(skipSilence, on)}
            />
          ),
        },
        ...(platform.os === 'ios'
          ? [
              {
                title: tr('Mix with other apps'),
                words: tr('mix audio other apps music'),
                row: () => (
                  <SwitchRow
                    icon="equalizer"
                    title={tr('Mix with other apps')}
                    subtitle={tr(
                      "Other apps' sound keeps playing with the video. iOS then leaves Lumtub off the Lock Screen and the Dynamic Island",
                    )}
                    checked={mixWithOthers()}
                    onChange={on => useTuning({mixWithOthers: on})}
                  />
                ),
              },
            ]
          : []),
      ];
    case 'picture':
      return [
        {
          title: tr('Video scaling algorithm'),
          words: tr('scale upscaling'),
          row: () => (
            <SettingRow
              icon="imagesSquare"
              title={tr('Video scaling algorithm')}
              subtitle={tr('Current: {0}', scaleNames()[scale()] ?? scale())}
              pick={{
                items: SCALES.map(k => ({value: k, title: scaleNames()[k]})),
                value: scale(),
                onChange: v => usePlayback({scale: v}),
              }}
            />
          ),
        },
        ...(offeredUpscalings().length > 1
          ? [
              {
                title: tr('Picture enhancement'),
                words: tr(
                  'upscaling super resolution shaders Anime4K FSRCNNX RAVU',
                ),
                row: () => {
                  const offered = offeredUpscalings();
                  const now = () =>
                    offered.find(u => u.id === upscaling()) ?? offered[0];
                  return (
                    <SettingRow
                      icon="sparkle"
                      title={tr('Picture enhancement')}
                      subtitle={tr(
                        '{0}: {1}. Only when the picture is drawn larger than it is; left out with Low resource use first, and on battery with Smart auto',
                        tr(now().name),
                        tr(now().detail),
                      )}
                      pick={{
                        items: offered.map(u => ({
                          value: u.id,
                          title: tr(u.name),
                        })),
                        value: now().id,
                        onChange: useUpscaling,
                      }}
                    />
                  );
                },
              },
            ]
          : []),
        {
          title: tr('Debanding'),
          words: 'deband',
          row: () => (
            <SwitchRow
              icon="gradient"
              title={tr('Debanding')}
              subtitle={tr(
                'Reduces banding in gradients; slightly increases GPU load',
              )}
              checked={deband()}
              onChange={on => usePlayback({deband: on})}
            />
          ),
        },
        {
          title: tr('Frame interpolation'),
          words: 'interpolation',
          row: () => (
            <SwitchRow
              icon="spiral"
              title={tr('Frame interpolation')}
              subtitle={tr(
                'Makes motion smoother but increases GPU load. Takes effect on the next video. It needs video sync to the display, so with video sync set to audio it uses display-resample.',
              )}
              checked={interpolation()}
              onChange={on => usePlaybackMore({interpolation: on})}
            />
          ),
        },
        {
          title: tr('Video sync'),
          words: 'video-sync display-resample',
          row: () => (
            <SettingRow
              icon="timer"
              title={tr('Video sync')}
              subtitle={tr(
                "Current: {0}, {1} (this is mpv's --video-sync)",
                videoSync(),
                tr(SYNCS.find(v => v.id === videoSync())?.name ?? ''),
              )}
              pick={{
                items: SYNCS.map(v => ({value: v.id, title: tr(v.name)})),
                value: videoSync(),
                onChange: v => usePlaybackMore({sync: v}),
              }}
            />
          ),
        },
        {
          title: tr('Auto sync'),
          words: 'autosync',
          row: () => (
            <SettingRow
              icon="arrowsCounterClockwise"
              title={tr('Auto sync')}
              subtitle={tr(
                "Current: {0} (this is mpv's --autosync; 0 is off)",
                autosync() === 0 ? tr('Close') : autosync(),
              )}
              pick={{
                items: steps(0, 30, 1).map(v => ({
                  value: String(v),
                  title: v === 0 ? tr('Close') : String(v),
                })),
                value: String(autosync()),
                onChange: v => useTuning({autosync: Number(v)}),
              }}
            />
          ),
        },
        {
          title: tr('Video and A/V sync adjustments'),
          words: tr(
            'brightness contrast saturation gamma hue audio delay audio-delay',
          ),
          row: () => (
            <OpenRow
              icon="slidersHorizontal"
              title={tr('Video and A/V sync adjustments')}
              subtitle={
                picture().some(v => v !== 0) || audioDelayMs() !== 0
                  ? tr('Adjusted')
                  : tr(
                      'Brightness, contrast, saturation, gamma, hue, audio delay',
                    )
              }
              category="picture"
              sub="picture"
            />
          ),
        },
        {
          title: tr('Custom mpv options'),
          words: tr('Custom mpv.conf options'),
          row: () => <MpvConfRow />,
        },
        {
          title: tr('Advanced libmpv options'),
          words: tr('Restore default settings'),
          row: () => <AdvancedOptions />,
        },
      ];
    case 'enhance':
      return [
        {
          title: tr('SponsorBlock'),
          words: tr('SponsorBlock skip sponsor ads'),
          row: () => (
            <OpenRow
              icon="airplaneTakeoff"
              title={tr('SponsorBlock')}
              subtitle={
                sponsorBlock()
                  ? tr(
                      'On · Skipping {0} segment types, click to configure',
                      sponsorCategories().length,
                    )
                  : tr('Off')
              }
              category="enhance"
              sub="sponsorblock"
            />
          ),
        },
        {
          title: tr('Show dislikes'),
          words: tr('Return YouTube Dislike dislikes'),
          row: () => (
            <SwitchRow
              icon="thumbsDown"
              title={tr('Show dislikes')}
              subtitle={tr(
                "Return YouTube Dislike's estimated dislikes, shown on the watch page; when on, the id of the video you watch is sent to its server",
              )}
              checked={showDislikes()}
              onChange={on => useSwitch(showDislikes, on)}
            />
          ),
        },
        {
          title: tr('DeArrow titles'),
          words: tr('DeArrow clickbait titles thumbnails'),
          row: () => (
            <SwitchRow
              icon="textT"
              title={tr('DeArrow titles')}
              subtitle={tr(
                "Replace clickbait titles with ones DeArrow's users submitted. Like SponsorBlock, only the first digits of a hash of the video id are sent, so the server cannot tell what you watch",
              )}
              checked={deArrowTitles()}
              onChange={on => (forgetBrandings(), useSwitch(deArrowTitles, on))}
            />
          ),
        },
        {
          title: tr('DeArrow thumbnails'),
          words: tr('DeArrow cover thumbnail'),
          row: () => (
            <SwitchRow
              icon="image"
              title={tr('DeArrow thumbnails')}
              subtitle={tr(
                "Replace exaggerated thumbnails with a frame DeArrow's users picked. Its server renders the frame, so when on, the ids of videos with a replacement are sent to it",
              )}
              checked={deArrowThumbnails()}
              onChange={on => (
                forgetBrandings(),
                useSwitch(deArrowThumbnails, on)
              )}
            />
          ),
        },
      ];
    case 'privacy':
      return [
        {
          title: tr('Incognito mode'),
          words: tr('incognito private no history'),
          row: () => (
            <SwitchRow
              icon="eyeSlash"
              title={tr('Incognito mode')}
              subtitle={tr(
                "Watch history, searches and progress aren't recorded and For you doesn't learn; it ends when Lumtub closes. Shortcut Ctrl+Shift+N",
              )}
              checked={incognito()}
              onChange={on => incognito.set(on)}
            />
          ),
        },
        {
          title: tr('Save watch history'),
          row: () => (
            <SwitchRow
              icon="clockCounterClockwise"
              title={tr('Save watch history')}
              subtitle={tr(
                "When off, newly watched videos won't appear in History or Home, and search terms aren't saved",
              )}
              checked={recordHistory()}
              onChange={on => useSwitch(recordHistory, on)}
            />
          ),
        },
        {
          title: tr('Watch statistics'),
          words: tr('Watch time'),
          row: () => (
            <SettingRow
              icon="chartLineUp"
              title={tr('Watch statistics')}
              subtitle={tr(
                'How long you watched each day and your most watched channels, kept on this computer only',
              )}
              onPress={() => navigate({name: 'watchStats'})}
            />
          ),
        },
        {
          title: tr('Save playback position'),
          row: () => (
            <SwitchRow
              icon="hourglassMedium"
              title={tr('Save playback position')}
              subtitle={tr(
                'Used for resuming playback and progress bars on cards',
              )}
              checked={recordProgress()}
              onChange={useRecordProgress}
            />
          ),
        },
        {
          title: tr('Clear watch history'),
          row: () => (
            <SettingRow
              icon="trashSimple"
              title={tr('Clear watch history')}
              subtitle={tr('{0} entries', history().length)}
            >
              <Button
                label={tr('Clear')}
                onPress={() =>
                  void confirmClear(
                    tr('Clear watch history?'),
                    tr(
                      'Only deletes records on this device. Your YouTube account is not affected.',
                    ),
                    forgetAll,
                  )
                }
              />
            </SettingRow>
          ),
        },
        {
          title: tr('Clear search history'),
          row: () => (
            <SettingRow
              icon="listMagnifyingGlass"
              title={tr('Clear search history')}
              subtitle={tr('Recent searches shown below the search box')}
            >
              <Button
                label={tr('Clear')}
                onPress={() =>
                  void confirmClear(
                    tr('Clear search history?'),
                    tr('Only deletes search terms saved on this device.'),
                    forgetSearches,
                  )
                }
              />
            </SettingRow>
          ),
        },
        {
          title: tr('Clear playback progress'),
          row: () => (
            <SettingRow
              icon="arrowCounterClockwise"
              title={tr('Clear playback progress')}
              subtitle={tr('Start all videos from the beginning')}
            >
              <Button
                label={tr('Clear')}
                onPress={() =>
                  void confirmClear(
                    tr('Clear playback progress?'),
                    tr(
                      '"Continue watching" and the progress bars on cards will also be cleared.',
                    ),
                    forgetAllProgress,
                  )
                }
              />
            </SettingRow>
          ),
        },
        {
          title: tr('Connected servers'),
          words: tr(
            'privacy servers network connections telemetry third party',
          ),
          row: () => <ConnectedServers />,
        },
        {
          title: tr('Clear local data'),
          words: tr('clear delete data privacy reset uninstall'),
          row: () => <ClearLocalDataRow />,
        },
      ];
    case 'recommend':
      return [
        {
          title: tr('Show For you on Home'),
          row: () => (
            <SwitchRow
              icon="sparkle"
              title={tr('Show "For you" on Home')}
              subtitle={tr(
                'Calculated on this device from your watch history, favorites and follows. Nothing is uploaded',
              )}
              checked={homeFeed()}
              onChange={on => useSwitch(homeFeed, on)}
            />
          ),
        },
        {
          title: tr('Source of For you'),
          words: tr('youtube recommendations local only mix'),
          row: () => (
            <ChoiceRow
              icon="funnelSimple"
              title={tr('Source of For you')}
              list={FEED_SOURCES}
              setting={feedSource}
              disabled={!homeFeed()}
              subtitle={name =>
                tr(
                  "Now: {0}. YouTube's picks come from your signed-in YouTube account; signed out, For you is always picked on this device",
                  name,
                )
              }
            />
          ),
        },
        {
          title: tr('Auto-refresh For you'),
          words: tr('startup refresh'),
          row: () => (
            <SwitchRow
              icon="arrowClockwise"
              title={tr('Auto-refresh "For you"')}
              subtitle={tr(
                'Gathers it again at launch and once the list is over 30 minutes old; when off, the last list stays until you press Refresh',
              )}
              checked={homeAutoRefresh()}
              disabled={!homeFeed()}
              onChange={on => useSwitch(homeAutoRefresh, on)}
            />
          ),
        },
        {
          title: tr('Shorts in For You'),
          words: tr("shorts fewer don't recommend"),
          row: () => (
            <ChoiceRow
              icon="deviceMobile"
              title={tr('Shorts in For You')}
              list={FEED_LEVELS}
              setting={feedShorts}
              disabled={hideShorts()}
              subtitle={name =>
                hideShorts()
                  ? tr('All Shorts are hidden')
                  : tr(
                      'Now: {0}. Shorts use YouTube Shorts metadata or short duration. They are separate from ordinary vertical videos and affect For You on Home and Explore only',
                      name,
                    )
              }
            />
          ),
        },
        {
          title: tr('Vertical videos in For You'),
          words: tr("vertical fewer don't recommend"),
          row: () => (
            <ChoiceRow
              icon="deviceMobileSpeaker"
              title={tr('Vertical videos in For You')}
              list={FEED_LEVELS}
              setting={feedVertical}
              subtitle={name =>
                tr(
                  "Now: {0}. Told by a frame taller than wide, or by the bars at the sides of the thumbnail. Separate from Shorts. Fewer applies to For You; Don't recommend also removes them from every Explore list",
                  name,
                )
              }
            />
          ),
        },
        {
          title: tr('Show Continue watching on Home'),
          row: () => (
            <SwitchRow
              icon="playCircle"
              title={tr('Show "Continue watching" on Home')}
              subtitle={tr('Unfinished videos')}
              checked={homeContinue()}
              onChange={on => useSwitch(homeContinue, on)}
            />
          ),
        },
        {
          title: tr('Show Recently watched on Home'),
          row: () => (
            <SwitchRow
              icon="clockCountdown"
              title={tr('Show "Recently watched" on Home')}
              checked={homeRecent()}
              onChange={on => useSwitch(homeRecent, on)}
            />
          ),
        },
        {
          title: tr('Clear Not interested'),
          row: () => (
            <SettingRow
              icon="thumbsDown"
              title={tr('Clear "Not interested" list')}
              subtitle={trn(
                notInterested().videos.length,
                '{0} video',
                '{0} videos',
              )}
              onPress={async () => {
                const answer = await AlertDialog.show({
                  title: tr('Clear "Not interested" list?'),
                  description: tr(
                    'Marked videos and channels will show up in recommendations again.',
                  ),
                  actions: [
                    {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
                    {id: 'clear', label: tr('Clear'), role: 'destructive'},
                  ],
                  closeOnEscape: true,
                });
                if (answer.action === 'clear') clearNotInterested();
              }}
            />
          ),
        },
        {
          title: tr('Focus mode: hide the home page'),
          words: tr('Focus mode'),
          row: () => (
            <SwitchRow
              icon="personSimpleTaiChi"
              title={tr('Focus mode: hide the home page')}
              subtitle={tr('The home page shows no videos, only search')}
              checked={focusHome()}
              onChange={on => useSwitch(focusHome, on)}
            />
          ),
        },
        {
          title: tr('Focus mode: hide related videos'),
          words: tr('Focus mode'),
          row: () => (
            <SwitchRow
              icon="filmReel"
              title={tr('Focus mode: hide related videos')}
              checked={!showRelated()}
              onChange={on => useSwitch(showRelated, !on)}
            />
          ),
        },
        {
          title: tr('Focus mode: hide comments'),
          words: tr('Focus mode'),
          row: () => (
            <SwitchRow
              icon="chatCircleSlash"
              title={tr('Focus mode: hide comments')}
              subtitle={tr('The watch page neither shows nor loads comments')}
              checked={!showComments()}
              onChange={on => useSwitch(showComments, !on)}
            />
          ),
        },
      ];
    case 'controls':
      return [
        {
          title: tr('Playback controls display time'),
          words: tr('Controls hide'),
          row: () => (
            <SettingRow
              icon="handTap"
              title={tr('Playback controls display time')}
              subtitle={
                controlsHide() === 0
                  ? tr('Never hide')
                  : tr(
                      'Hide after {0} without mouse movement',
                      hideTimeName(controlsHide()),
                    )
              }
              pick={{
                items: HIDE_TIMES.map(t => ({
                  value: String(t),
                  title: hideTimeName(t),
                })),
                value: String(controlsHide()),
                onChange: v => useControlsHide(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Most replayed curve'),
          words: tr('heatmap progress bar most replayed'),
          row: () => (
            <SwitchRow
              icon="chartBar"
              title={tr(
                'Show the "Most replayed" curve above the progress bar',
              )}
              subtitle={tr(
                'Only popular videos have it; shows which parts are replayed most',
              )}
              checked={showHeatmap()}
              onChange={on => useSwitch(showHeatmap, on)}
            />
          ),
        },
        {
          title: tr('Thin progress line'),
          words: tr('progress bar mini hidden'),
          row: () => (
            <ChoiceRow
              icon="lineSegment"
              title={tr('Thin progress line')}
              list={PROGRESS_LINES}
              setting={progressLine}
              subtitle={name =>
                tr(
                  'Now: {0}; a thin line at the bottom of the picture while the controls are hidden',
                  name,
                )
              }
            />
          ),
        },
        {
          title: tr('Enable keyboard controls'),
          words: tr('Keyboard shortcuts'),
          row: () => (
            <SwitchRow
              icon="keyboard"
              title={tr('Enable keyboard controls')}
              subtitle={tr(
                'Space to pause, arrow keys to seek and change volume, F for full screen and more',
              )}
              checked={keyboardControls()}
              onChange={useKeyboardControls}
            />
          ),
        },
        {
          title: tr('Seek duration'),
          words: tr('Arrow keys'),
          row: () => (
            <SettingRow
              icon="fastForward"
              title={tr('Seek duration')}
              subtitle={tr('{0}: {1} s', '← →', seekSeconds())}
              pick={{
                items: SEEKS.map(n => ({
                  value: String(n),
                  title: tr('{0} s', n),
                })),
                value: String(seekSeconds()),
                onChange: v => useSeekSeconds(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Long seek duration'),
          row: () => (
            <SettingRow
              icon="caretDoubleRight"
              title={tr('Long seek duration')}
              subtitle={tr(
                '{0}: {1} s',
                [...keysOf('longSeekBack'), ...keysOf('longSeekForward')]
                  .map(k => keymap.label(k))
                  .join(' '),
                longSeekSeconds(),
              )}
              pick={{
                items: LONG_SEEKS.map(n => ({
                  value: String(n),
                  title: tr('{0} s', n),
                })),
                value: String(longSeekSeconds()),
                onChange: v => useLongSeekSeconds(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Volume step'),
          row: () => (
            <SettingRow
              icon="speakerLow"
              title={tr('Volume step')}
              subtitle={tr('Current: {0}', `↑ ↓ ${volumeStep()}%`)}
              pick={{
                items: VOLUME_STEPS.map(n => ({
                  value: String(n),
                  title: `${n}%`,
                })),
                value: String(volumeStep()),
                onChange: v => useVolumeStep(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Scroll wheel over the video'),
          words: tr('mouse wheel volume brightness'),
          row: () => (
            <ChoiceRow
              icon="arrowsDownUp"
              title={tr('Scroll wheel over the video')}
              list={WHEEL_GESTURES}
              setting={wheelGesture}
              subtitle={name =>
                tr('Now: {0}. Ctrl + wheel always changes the speed', name)
              }
            />
          ),
        },
        // A phone or tablet: its finger's gestures, and what an up or
        // down swipe does outside fullscreen.
        ...(tv()
          ? []
          : touchFirst
            ? [
                {
                  title: tr('Touch gestures on the video'),
                  words: '手势 gesture swipe pinch hold double tap',
                  row: () => (
                    <SettingRow
                      icon="handTap"
                      title={tr('Touch gestures on the video')}
                      subtitle={tr(
                        'What each tap, swipe and pinch does, in and outside fullscreen',
                      )}
                      onPress={() =>
                        void showHelp(
                          tr('Touch gestures on the video'),
                          gestureHelp(),
                        )
                      }
                    />
                  ),
                },
                {
                  title: tr('Swipe up or down outside fullscreen'),
                  words: '手势 竖滑 gesture swipe brightness volume fullscreen',
                  row: () => (
                    <ChoiceRow
                      icon="arrowsDownUp"
                      title={tr('Swipe up or down outside fullscreen')}
                      list={SMALL_PLAYER_SWIPES}
                      setting={smallPlayerSwipe}
                      subtitle={name =>
                        tr(
                          'Now: {0}. On phones, when the video is not fullscreen; in fullscreen it always changes brightness and volume',
                          name,
                        )
                      }
                    />
                  ),
                },
              ]
            : [
                {
                  title: tr('Mouse and touch on the video'),
                  words:
                    '手势 鼠标 mouse click double click wheel touch gesture',
                  row: () => (
                    <SettingRow
                      icon="handTap"
                      title={tr('Mouse and touch on the video')}
                      subtitle={tr(
                        'What clicks, the scroll wheel and a touch screen do on the video',
                      )}
                      onPress={() =>
                        void showHelp(
                          tr('Mouse and touch on the video'),
                          mouseHelp(),
                        )
                      }
                    />
                  ),
                },
              ]),
        {
          title: tr('Customize shortcuts'),
          words: tr('Keyboard shortcuts'),
          row: () => (
            <OpenRow
              icon="keyboard"
              title={tr('Customize shortcuts')}
              subtitle={tr(
                'Choose the keys for seeking, volume, fullscreen and more',
              )}
              category="controls"
              sub="shortcuts"
            />
          ),
        },
        {
          title: tr('Right click on the video'),
          words: `${tr('mouse back')} ${tr('Fill the window')}`,
          row: () => (
            <ChoiceRow
              icon="handTap"
              title={tr('Right click on the video')}
              list={RIGHT_CLICKS}
              setting={rightClick}
              subtitle={name => name}
            />
          ),
        },
        {
          title: tr('Middle click on the video'),
          words: `${tr('Play or pause')} ${tr('Mute or unmute')} ${tr('Picture in picture')}`,
          row: () => (
            <ChoiceRow
              icon="handTap"
              title={tr('Middle click on the video')}
              list={MIDDLE_CLICKS}
              setting={middleClick}
              subtitle={name => name}
            />
          ),
        },
        {
          title: tr('Keyboard shortcuts help'),
          row: () => (
            <SettingRow
              icon="question"
              title={tr('Keyboard shortcuts help')}
              subtitle={tr('View all player shortcuts')}
              onPress={() => void showHelp(tr('Keyboard shortcuts'), keyHelp())}
            />
          ),
        },
      ];
    case 'filters':
      return [
        {
          title: tr('Blocked channels'),
          words: tr('blocklist not recommended'),
          row: () => (
            <OpenRow
              icon="prohibit"
              title={tr('Blocked channels')}
              subtitle={tr(
                'Blocked channels never show in the home feed, Explore, search, related videos or the subscription feed. The list stays on this computer.',
              )}
              category="filters"
              sub="blocked"
            />
          ),
        },
        {
          title: tr('Hide Shorts'),
          words: tr('shorts hide'),
          row: () => (
            <SwitchRow
              icon="deviceMobile"
              title={tr('Hide all Shorts')}
              subtitle={tr('No Shorts in search, channels, Home or Explore')}
              checked={hideShorts()}
              onChange={useHideShorts}
            />
          ),
        },
        {
          title: tr('Hide AI-generated videos'),
          words: tr('AI artificial intelligence generated synthetic hide'),
          row: () => (
            <ChoiceRow
              icon="robot"
              title={tr('Hide AI-generated videos')}
              list={AI_FILTERS}
              setting={aiFilter}
              subtitle={name =>
                tr(
                  'Now: {0}. Applies to Home, search, Explore, related videos and channels; subscribed channels are not affected. Each video is checked once with YouTube for its AI label. The AI channel lists come from KillSlop (killslop.app, CC BY-SA 4.0) and AiSList (CC BY-NC 4.0) and are downloaded daily',
                  name,
                )
              }
            />
          ),
        },
        {
          title: tr('Block controversial religious groups'),
          words: tr(
            'Falun Gong Almighty God Shincheonji Unification cult heresy 法轮功 全能神 新天地 统一教',
          ),
          row: () => <BlockListRows media={false} />,
        },
        {
          title: tr('Block state propaganda media'),
          words: tr('CGTN CCTV RT government propaganda state media'),
          row: () => <BlockListRows media={true} />,
        },
        {
          title: tr('Update block lists automatically'),
          row: () => (
            <SwitchRow
              icon="arrowsClockwise"
              title={tr('Update block lists automatically')}
              subtitle={blockListsVersion()}
              checked={updateBlockLists()}
              onChange={on => useFilterSwitch(updateBlockLists, on)}
            />
          ),
        },
        {
          title: tr('Title keyword filter'),
          words: tr('Block keywords'),
          row: () => (
            <View>
              <SettingRow
                icon="funnelSimple"
                title={tr('Title keyword filter')}
                subtitle={
                  blockedKeywords().length === 0
                    ? undefined
                    : tr('{0} keywords', blockedKeywords().length)
                }
              />
              <KeywordEditor />
            </View>
          ),
        },
        {
          title: tr('Minimum video length'),
          words: tr('Duration filter'),
          row: () => (
            <SettingRow
              icon="timer"
              title={tr('Minimum video length')}
              subtitle={tr(
                'Current: {0}. Shorter videos are hidden',
                minLengthName(minLength()),
              )}
              pick={{
                items: MIN_LENGTHS.map(m => ({
                  value: String(m),
                  title: minLengthName(m),
                })),
                value: String(minLength()),
                onChange: v => useMinLength(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Hide watched videos'),
          row: () => (
            <SwitchRow
              icon="eyeSlash"
              title={tr('Hide watched videos')}
              subtitle={tr('Based on playback progress on this device')}
              checked={hideWatched()}
              onChange={useHideWatched}
            />
          ),
        },
        {
          title: tr('Hide members-only videos'),
          words: tr('members only membership'),
          row: () => (
            <SwitchRow
              icon="eyeSlash"
              title={tr('Hide members-only videos')}
              subtitle={tr(
                'Videos only channel members can watch are left out of lists',
              )}
              checked={hideMembers()}
              onChange={on => useFilterSwitch(hideMembers, on)}
            />
          ),
        },
      ];
    case 'subscriptions':
      return [
        {
          title: tr('Refresh automatically when opening Subscriptions'),
          row: () => (
            <SwitchRow
              icon="arrowsCounterClockwise"
              title={tr('Refresh automatically when opening Subscriptions')}
              subtitle={tr('When off, updates only when you tap refresh')}
              checked={feedAutoRefresh()}
              onChange={on => useSwitch(feedAutoRefresh, on)}
            />
          ),
        },
        {
          title: tr('Auto-refresh interval'),
          row: () => (
            <SettingRow
              icon="clockClockwise"
              title={tr('Auto-refresh interval')}
              subtitle={tr(
                "Current: {0}. Revisiting within this interval won't reload",
                feedIntervalName(feedRefreshMinutes()),
              )}
              disabled={!feedAutoRefresh()}
              pick={{
                items: FEED_INTERVALS.map(n => ({
                  value: String(n),
                  title: feedIntervalName(n),
                })),
                value: String(feedRefreshMinutes()),
                onChange: v => useFeedRefreshMinutes(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Apply filters to subscription feed too'),
          row: () => (
            <SwitchRow
              icon="funnel"
              title={tr('Apply filters to subscription feed too')}
              subtitle={tr(
                'Keywords, Shorts, duration and watched videos; blocked channels are always hidden',
              )}
              checked={filterFollowed()}
              onChange={useFilterFollowed}
            />
          ),
        },
        {
          title: tr('Refresh subscription feed now'),
          row: () => (
            <SettingRow
              icon="arrowsClockwise"
              title={tr('Refresh subscription feed now')}
              subtitle={tr('Following {0} channels', follows().length)}
            >
              <Button
                label={tr('Refresh')}
                disabled={feedLoading()}
                onPress={() => void refreshFeed()}
              />
            </SettingRow>
          ),
        },
        {
          title: tr('Import from file'),
          row: () => (
            <SettingRow
              icon="downloadSimple"
              title={tr('Import from file')}
              subtitle={
                imported() ||
                tr(
                  'Import subscriptions from a NewPipe, FreeTube or Google Takeout file; nothing is uploaded',
                )
              }
            >
              <Button
                label={tr('Import')}
                onPress={() =>
                  void importFollows().then(said => {
                    if (said) imported.set(said);
                  })
                }
              />
            </SettingRow>
          ),
        },
        {
          title: tr('Export subscriptions'),
          words: tr('Backup'),
          row: () => (
            <SettingRow
              icon="fileArrowUp"
              title={tr('Export subscriptions')}
              subtitle={
                exported() ||
                tr(
                  'Saves your followed channels as a NewPipe file, which NewPipe, FreeTube and Lumtub can import. Exporting settings also includes them',
                )
              }
            >
              <Button
                label={tr('Export')}
                onPress={() =>
                  void exportFollows().then(said => exported.set(said))
                }
              />
            </SettingRow>
          ),
        },
      ];
    case 'storage':
      return [
        {
          title: tr('Check for component updates automatically'),
          row: () => (
            <SwitchRow
              icon="arrowLineDown"
              title={tr('Check for component updates automatically')}
              subtitle={tr('Check libmpv, yt-dlp and Deno once a day')}
              checked={autoCheckUpdates()}
              onChange={on => useSwitch(autoCheckUpdates, on)}
            />
          ),
        },
        {
          title: tr('Update Lumtub automatically'),
          row: () => (
            <SwitchRow
              icon="monitorArrowUp"
              title={tr('Update Lumtub automatically')}
              subtitle={tr(
                'Downloads new versions in the background and installs them when Lumtub closes',
              )}
              checked={autoUpdateApp()}
              onChange={on => useSwitch(autoUpdateApp, on)}
            />
          ),
        },
        {
          title: tr('Components & data packs'),
          words: tr(
            'libmpv yt-dlp Deno check for updates roll back data packs models shaders',
          ),
          row: () => <ComponentsRow />,
        },
        {
          title: tr('Cache location'),
          words: tr('Cache folder'),
          row: () => (
            <SettingRow
              icon="folder"
              title={tr('Cache location')}
              subtitle={LocalFiles.cacheRoot()}
              onPress={() => void LocalFiles.revealCache()}
            />
          ),
        },
        {
          title: tr('Clear cache'),
          words: tr('Cache usage'),
          row: () => <ClearCacheRow />,
        },
        {
          title: tr('Download location'),
          words: tr('downloads save location folder'),
          row: () => (
            <SettingRow
              icon="arrowCircleDown"
              title={tr('Download location')}
              subtitle={tr('Saved in: {0}', Downloads.list().directory)}
              onPress={() => void Downloads.reveal(null)}
            />
          ),
        },
        {
          title: tr('Simultaneous downloads'),
          words: tr('downloads at the same time parallel concurrent'),
          row: () => <ConcurrentRow />,
        },
        {
          title: tr('Data location'),
          row: () => (
            <SettingRow
              icon="archive"
              title={tr('Data location')}
              subtitle={tr(
                '{0}\nSettings, watch history, favorites and downloaded components are stored here and kept when you uninstall.',
                LocalFiles.dataRoot(),
              )}
              // Android and iOS have no file manager to hand the folder to.
              onPress={
                touchFirst ? undefined : () => void LocalFiles.revealData()
              }
            />
          ),
        },
        {
          title: tr('Export settings'),
          words: tr('Backup'),
          row: () => <BackupRow />,
        },
        {
          title: tr('Sync across devices'),
          words: tr(
            'Subscriptions, favorites, playlists, settings, vocabulary book, other devices, Google Drive, WebDAV, OneDrive, Dropbox',
          ),
          row: () => <SyncRow />,
        },
        {
          title: tr('Reset all settings'),
          row: () => (
            <SettingRow
              icon="clockCounterClockwise"
              title={tr('Reset all settings')}
              subtitle={tr(
                'Restores defaults; watch history, favorites, playlists and account are not affected',
              )}
              onPress={() => void confirmReset()}
            />
          ),
        },
      ];
    case 'about':
      return [
        {
          title: tr('Current version'),
          words: tr('Current version update'),
          row: () => {
            const version = appVersion();
            return (
              <SettingRow
                icon="gitCommit"
                title={tr('Current version')}
                subtitle={version}
              >
                <Button
                  label={tr('Copy')}
                  onPress={() => void Clipboard.writeText(version)}
                />
              </SettingRow>
            );
          },
        },
        {
          title: tr('Check for updates'),
          words: tr('Release page new version auto update'),
          row: () => <UpdateCheckRow />,
        },
        {
          title: tr('Support development'),
          words: tr('sponsor donate support'),
          row: () => (
            <SettingRow
              icon="heart"
              title={tr('Support development')}
              subtitle={tr('Sponsor Lumtub on GitHub Sponsors or with crypto')}
              onPress={() => navigate({name: 'support'})}
            />
          ),
        },
        {
          title: tr('Star it on GitHub'),
          words: 'GitHub star',
          row: () => (
            <SettingRow
              icon="star"
              title={tr('Star it on GitHub')}
              subtitle={tr('Helps more people find Lumtub')}
              onPress={() => void openUrl(REPOSITORY)}
            />
          ),
        },
        {
          title: tr('Support reminder'),
          words: tr('sponsor donate support reminder'),
          row: () => {
            const on = signal(Reminder.enabled());
            return (
              <SwitchRow
                icon="bell"
                title={tr('Support reminder')}
                subtitle={tr(
                  'Now and then, at most once every two months, ask whether to support Lumtub',
                )}
                checked={on()}
                onChange={value => {
                  Reminder.setEnabled(value);
                  on.set(value);
                }}
              />
            );
          },
        },
        {
          title: tr('Source code'),
          words: 'GitHub source',
          row: () => (
            <SettingRow
              icon="code"
              title={tr('Source code')}
              subtitle={REPOSITORY.replace('https://', '')}
              onPress={() => void openUrl(REPOSITORY)}
            />
          ),
        },
        {
          title: tr('Feedback'),
          words: 'issue bug',
          row: () => (
            <SettingRow
              icon="chatCenteredText"
              title={tr('Feedback')}
              subtitle={tr(
                'File an issue on GitHub with the diagnostics and error log attached',
              )}
              onPress={() => void openUrl(`${REPOSITORY}/issues/new/choose`)}
            />
          ),
        },
        {
          title: tr('Error log'),
          words: tr('Log'),
          row: () => (
            <SettingRow
              icon="bug"
              title={tr('Error log')}
              subtitle={tr(
                'Stored only on this device. Sign-in credentials and stream URLs are never saved',
              )}
              onPress={() => navigate({name: 'logs'})}
            />
          ),
        },
        {
          title: tr('Log level'),
          words: tr('log level debug verbose'),
          row: () => {
            const levels: [LogLevel, string][] = [
              ['off', tr('Off: nothing is recorded')],
              ['error', tr('Errors: only problems Lumtub could not get past')],
              ['warn', tr('Warnings: also problems Lumtub worked around')],
              ['info', tr('Info: also what Lumtub did (default)')],
              ['debug', tr('Debug: also every step and timing')],
            ];
            return (
              <SettingRow
                icon="slidersHorizontal"
                title={tr('Log level')}
                subtitle={tr(
                  'Now: {0}. Set it to Debug for a while to track a problem down; it records more detail',
                  levels.find(([l]) => l === logLevel())?.[1] ?? '',
                )}
                pick={{
                  items: levels.map(([value, title]) => ({value, title})),
                  value: logLevel(),
                  onChange: v => {
                    const level = LOG_LEVELS.find(l => l === v);
                    if (level) logLevel.set(level);
                  },
                }}
              />
            );
          },
        },
        {
          title: tr('Copy diagnostics'),
          words: tr('feedback issues'),
          row: () => (
            <SettingRow
              icon="copy"
              title={tr('Copy diagnostics')}
              subtitle={tr(
                'Version, system, graphics card, components and playback settings',
              )}
              onPress={() => void Clipboard.writeText(diagnostics())}
            />
          ),
        },
        {
          title: tr('Open source licenses'),
          words: 'mpv media_kit yt-dlp license',
          row: () => (
            <SettingRow
              icon="gavel"
              title={tr('Open source licenses')}
              subtitle={tr(
                'AGPLv3; playback is built on mpv, media_kit and yt-dlp',
              )}
              onPress={() => void openUrl(`${REPOSITORY}/blob/main/NOTICE`)}
            />
          ),
        },
      ];
    case 'quality':
      return [
        {
          title: tr('Default quality'),
          words: tr('Quality resolution'),
          row: () => (
            <SettingRow
              icon="sealCheck"
              title={tr('Default quality')}
              subtitle={tr('Current: {0}', qualityLabel(defaultQuality()))}
              pick={{
                items: QUALITY_HEIGHTS.map(h => ({
                  value: String(h),
                  title: qualityLabel(h),
                })),
                value: String(defaultQuality()),
                onChange: v => useDefaultQuality(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Playback strategy'),
          words: tr(
            'video format codec H.264 VP9 AV1 smart auto quality first low resource',
          ),
          row: () => {
            const now = () =>
              STRATEGIES.find(s => s.id === strategy()) ?? STRATEGIES[0];
            return (
              <SettingRow
                icon="filmStrip"
                title={tr('Playback strategy')}
                subtitle={tr('{0}: {1}', tr(now().name), tr(now().detail))}
                pick={{
                  items: STRATEGIES.map(s => ({
                    value: s.id,
                    title: tr(s.name),
                  })),
                  value: strategy(),
                  onChange: v => useFormats({strategy: v}),
                }}
              />
            );
          },
        },
        ...(untracked(formatStatus).hasBattery
          ? [
              {
                title: tr('Playback strategy on battery'),
                words: tr(
                  'battery power saving laptop unplugged playback strategy',
                ),
                row: () => {
                  const now = () =>
                    BATTERY_STRATEGIES.find(b => b.id === batteryStrategy()) ??
                    BATTERY_STRATEGIES[0];
                  return (
                    <SettingRow
                      icon="lightning"
                      title={tr('Playback strategy on battery')}
                      subtitle={tr(
                        '{0}. Also with battery saver on; the picture follows at once, streams from the next video',
                        tr(now().name),
                      )}
                      pick={{
                        items: BATTERY_STRATEGIES.map(b => ({
                          value: b.id,
                          title: tr(b.name),
                        })),
                        value: batteryStrategy(),
                        onChange: v => useFormats({battery: v}),
                      }}
                    />
                  );
                },
              },
            ]
          : []),
        ...CODECS.map((codec, i) => ({
          title: tr('Disable {0}', codec.name),
          words: tr('video format disable video codecs'),
          row: () => (
            <SwitchRow
              icon="prohibit"
              title={tr('Disable {0}', codec.name)}
              subtitle={
                i === 0
                  ? tr('Once disabled, no playback strategy picks that codec.')
                  : undefined
              }
              checked={formatStatus().disabled.includes(codec.id)}
              onChange={on =>
                useFormats({
                  disabled: on
                    ? [...formatStatus().disabled, codec.id]
                    : formatStatus().disabled.filter(c => c !== codec.id),
                })
              }
            />
          ),
        })),
        {
          title: tr('Current rule'),
          words: tr('Video format'),
          row: () => (
            <SettingRow
              icon="checkSquare"
              title={tr('Current rule')}
              subtitle={formatRule(formatStatus())}
            />
          ),
        },
        {
          title: tr('AV1 on this device'),
          words: tr('AV1 hardware decoding'),
          row: () => (
            <SettingRow
              icon="cpu"
              title={tr('AV1 on this device')}
              subtitle={av1Note(formatStatus())}
            />
          ),
        },
        {
          title: tr('HDR videos'),
          words: tr('HDR tone mapping standard range SDR'),
          row: () => {
            const now = () =>
              HDR_CHOICES.find(h => h.id === hdr()) ?? HDR_CHOICES[0];
            return (
              <SettingRow
                icon="sun"
                title={tr('HDR videos')}
                subtitle={tr('{0}: {1}', tr(now().name), tr(now().detail))}
                pick={{
                  items: HDR_CHOICES.map(h => ({
                    value: h.id,
                    title: tr(h.name),
                  })),
                  value: hdr(),
                  onChange: v => useFormats({hdr: v}),
                }}
              />
            );
          },
        },
        {
          title: tr('Enable hardware decoding'),
          words: tr('Hardware decoding hwdec'),
          row: () => (
            <SwitchRow
              icon="cpu"
              title={tr('Enable hardware decoding')}
              subtitle={tr(
                'Plays video with lower power use. Turn off if playback freezes.',
              )}
              checked={hwdec() !== 'no'}
              onChange={on => usePlayback({hwdec: on ? 'auto-safe' : 'no'})}
            />
          ),
        },
        {
          title: tr('Hardware decoding mode'),
          words:
            'hwdec D3D11VA D3D12VA DXVA2 NVDEC Vulkan AMF QSV VA-API VideoToolbox',
          row: () => {
            // Only this graphics card's decoders; the chosen one stays shown.
            const offered = [...Playback.decoders(), hwdec()];
            return (
              <SettingRow
                icon="circuitry"
                title={tr('Hardware decoding mode')}
                subtitle={
                  hwdec() === 'no'
                    ? tr('Hardware decoding off')
                    : tr(
                        "Current: {0} (this is mpv's --hwdec, tried in order)",
                        hwdec(),
                      )
                }
                pick={{
                  items: DECODERS.filter(
                    d => d.id !== 'no' && offered.includes(d.id),
                  ).map(d => ({
                    value: d.id,
                    title: tr(d.name),
                  })),
                  value: hwdec() === 'no' ? 'auto-safe' : hwdec(),
                  onChange: v => usePlayback({hwdec: v}),
                }}
              />
            );
          },
        },
        {
          title: tr('Decode directly to video memory'),
          words: 'vd-lavc-dr direct rendering',
          row: () => (
            <SettingRow
              icon="cpu"
              title={tr('Decode directly to video memory (vd-lavc-dr)')}
              subtitle={directLabel(directRendering())}
              pick={{
                items: DIRECT_RENDERING.map(d => ({
                  value: d,
                  title: directLabel(d),
                })),
                value: directRendering(),
                onChange: v =>
                  useTuning({directRendering: v as DirectRendering}),
              }}
            />
          ),
        },
        {
          title: tr('Decoding status'),
          words: tr('GPU current decoding mode VP9 AV1 video extensions'),
          row: () => <DecodingStatus />,
        },
        ...(platform.os === 'android'
          ? [
              {
                title: tr('Match the frame rate'),
                words: tr('refresh rate fps TV'),
                row: () => (
                  <SwitchRow
                    icon="monitorPlay"
                    title={tr('Match the frame rate')}
                    subtitle={tr(
                      'While a video plays, the screen switches to a refresh rate that fits it, so motion is even; TVs may go dark for a moment',
                    )}
                    checked={matchFrameRate()}
                    onChange={on => useSwitch(matchFrameRate, on)}
                  />
                ),
              },
              ...(tv()
                ? []
                : [
                    {
                      title: tr('Keep playing in the background'),
                      words: 'battery',
                      row: () => (
                        <SettingRow
                          icon="lightning"
                          title={tr('Keep playing in the background')}
                          subtitle={tr(
                            'Some phones close apps playing in the background to save battery. Let Lumtub run without battery limits so playback is not cut off.',
                          )}
                          onPress={() => void Power.askUnrestricted()}
                        />
                      ),
                    },
                  ]),
            ]
          : []),
        {
          title: tr('Playback test'),
          words: tr('benchmark performance CPU hardware decoding diagnostics'),
          row: () => <PlaybackTestRow />,
        },
        ...(platform.os === 'windows'
          ? [
              {
                title: tr('Graphics card'),
                words: tr(
                  'GPU integrated dedicated battery power saving laptop',
                ),
                row: () => <GraphicsCardRow />,
              },
            ]
          : []),
      ];
    case 'subtitles':
      return [
        {
          title: tr('Subtitle settings'),
          words: tr(
            'Turn on subtitles automatically, subtitle language, subtitle size',
          ),
          row: () => (
            <OpenRow
              icon="subtitles"
              title={tr('Subtitle settings')}
              subtitle={subtitleSummary()}
              category="subtitles"
              sub="subtitles"
            />
          ),
        },
        {
          title: tr('Read subtitles aloud'),
          words: tr('screen reader accessibility blind'),
          row: () => (
            <SwitchRow
              icon="speakerHigh"
              title={tr('Read subtitles aloud')}
              subtitle={tr(
                'A running screen reader says each new subtitle line; subtitles drawn on the video are pictures it cannot read',
              )}
              checked={speakSubtitles()}
              onChange={on => useSwitch(speakSubtitles, on)}
            />
          ),
        },
        {
          title: tr('Audio description'),
          words: tr('screen reader accessibility blind'),
          row: () => (
            <SwitchRow
              icon="ear"
              title={tr('Audio description')}
              subtitle={tr(
                'Play the described sound track when a video has one, which tells what happens on screen',
              )}
              checked={audioDescription()}
              onChange={on => useSwitch(audioDescription, on)}
            />
          ),
        },
        {
          title: tr('Translation & AI'),
          words:
            '翻译目标语言 沉浸式翻译 双语对照 译文 翻译服务 AI 总结 接口 模型 语音识别 Whisper Groq 没有字幕 DeepL 微软 LibreTranslate AI OpenAI DeepSeek Claude Gemini 通义千问 Ollama prompt 提示词 API 密钥',
          row: () => (
            <OpenRow
              icon="translate"
              title={tr('Translation & AI')}
              subtitle={translationSummary()}
              category="subtitles"
              sub="translation"
            />
          ),
        },
      ];
    case 'learning':
      return learningEntries();
    case 'network':
      return [
        {
          title: tr('Network proxy'),
          words: tr('proxy Clash v2rayN system proxy http-proxy'),
          row: () => <ProxyRow />,
        },
        {
          title: tr('Encrypted DNS'),
          words: tr(
            'DNS DoH DNS-over-HTTPS Cloudflare Google Quad9 encrypted poisoning',
          ),
          row: () => <EncryptedDnsRow />,
        },
        {
          title: tr('Certificate authorities'),
          words: tr(
            'certificate CA root TLS HTTPS Mozilla Google Chrome Firefox',
          ),
          row: () => (
            <SettingRow
              icon="sealCheck"
              title={tr('Certificate authorities')}
              subtitle={tr(
                "Now: {0}. With Mozilla or Google, only the certificate authorities on that list are trusted, not root certificates added to the system; certificates must be publicly logged (Certificate Transparency), and YouTube and Google are reached only through Google's own keys, so a forged certificate is refused. Where a company network, antivirus or proxy tool inspects HTTPS on purpose, choose System. yt-dlp, videos and live streams follow it too; Piped and Invidious servers do not",
                tr(
                  ROOTS.find(r => r.id === certificateRoots())?.name ??
                    'System',
                ),
              )}
              pick={{
                items: ROOTS.map(r => ({value: r.id, title: tr(r.name)})),
                value: certificateRoots(),
                onChange: v => useSecurity({roots: v}),
              }}
            />
          ),
        },
        {
          title: tr('Restricted CA trust'),
          words: tr(
            'restricted CA trust jurisdiction country certificate authority China MITM',
          ),
          row: () => <RestrictRow />,
        },
        {
          title: tr('Post-quantum encryption'),
          words: tr(
            'post-quantum quantum ML-KEM Kyber X25519MLKEM768 TLS 1.3 key exchange',
          ),
          row: () => (
            <SettingRow
              icon="lockSimple"
              title={tr('Post-quantum encryption')}
              subtitle={[
                tr(
                  "Now: {0}. Lumtub's HTTPS connections (YouTube's pages and data, yt-dlp, videos and live streams, encrypted DNS, updates) offer the X25519MLKEM768 key exchange first, which a future quantum computer can't break; servers without it use a classic exchange. Require refuses servers without it and TLS 1.2. Piped and Invidious servers are not covered",
                  tr(
                    QUANTUM.find(q => q.id === postQuantum())?.name ??
                      'Prefer (default)',
                  ),
                ),
                postQuantum() === 'require'
                  ? tr(
                      "With Require, videos don't play and updates aren't found: YouTube's video servers and GitHub don't offer post-quantum encryption yet",
                    )
                  : '',
              ]
                .filter(t => t)
                .join('\n')}
              pick={{
                items: QUANTUM.map(q => ({value: q.id, title: tr(q.name)})),
                value: postQuantum(),
                onChange: v => useSecurity({quantum: v}),
              }}
            />
          ),
        },
        {
          title: tr('IPv4 only'),
          words: tr('IPv4 IPv6 force-ipv4 slow start network'),
          row: () => (
            <ChoiceRow
              icon="globe"
              title={tr('IPv4 only')}
              list={IP_VERSIONS}
              setting={ipVersion}
              subtitle={name =>
                tr(
                  "Now: {0}. Whether yt-dlp connects over IPv4 only. Automatic checks at start whether IPv6 reaches YouTube and keeps to IPv4 when it doesn't, so a network with IPv6 addresses that don't work doesn't slow every video down; behind a proxy the proxy decides",
                  name,
                )
              }
            />
          ),
        },
        {
          title: tr('Ask again with my account when blocked'),
          words: tr('bot not a bot blocked sign in cookies account'),
          row: () => (
            <SwitchRow
              icon="key"
              title={tr('Ask again with my account when blocked')}
              subtitle={tr(
                "When YouTube takes this network for a bot, the video you open or download is asked for once more with the browser sign-in's account, and for the next 30 minutes videos are asked for with the account right away (at most 20 times an hour). YouTube then knows the account watched it, and an account used often from a shared address may be flagged too",
              )}
              checked={signInWhenBlocked()}
              onChange={useSignInWhenBlocked}
            />
          ),
        },
        {
          title: tr('Key exchange by site'),
          words: tr('post-quantum TLS key exchange X25519MLKEM768 sites hosts'),
          row: () => (
            <SettingRow
              icon="key"
              title={tr('Key exchange by site')}
              subtitle={tr(
                'What each site agreed on the last time Lumtub connected to it',
              )}
              onPress={() => void showKeyExchanges()}
            />
          ),
        },
        {
          title: tr('Playback source'),
          words: tr('Piped Invidious server rate limit instance instance 429'),
          row: () => (
            <PlaybackSourceRow
              open={kind =>
                navigate({name: 'settings', category: 'network', sub: kind})
              }
            />
          ),
        },
        {
          title: tr('Fall back to Piped or Invidious when YouTube refuses'),
          words: tr('Piped Invidious fallback privacy bot check 429'),
          row: () => (
            <SwitchRow
              icon="hardDrives"
              title={tr('Fall back to Piped or Invidious when YouTube refuses')}
              subtitle={tr(
                'When YouTube answers with a bot check, a rate limit or a refusal, play the video from a public Piped or Invidious server instead. That server learns which video you watch. When off, the error is shown instead',
              )}
              checked={relayFallback()}
              onChange={useRelayFallback}
            />
          ),
        },
        {
          title: tr('Piped servers'),
          words: tr('Piped server speed test list update instance'),
          row: () => <RelayServers kind="piped" />,
        },
        {
          title: tr('Invidious instance'),
          words: tr('Invidious instance speed test list update instance'),
          row: () => <RelayServers kind="invidious" />,
        },
        {
          title: tr('Buffering mode'),
          words: tr('Network cache'),
          row: () => (
            <ChoiceRow
              icon="database"
              title={tr('Buffering mode')}
              list={CACHE_MODES}
              setting={cacheMode}
              subtitle={name =>
                tr('Current: {0}. Memory only, nothing written to disk', name)
              }
            />
          ),
        },
        {
          title: tr('Buffer size'),
          words: tr('Memory limit'),
          row: () => (
            <SettingRow
              icon="database"
              title={tr('Buffer size')}
              subtitle={tr(
                'Current: {0} MB, memory limit for read-ahead',
                cacheMemoryMb(),
              )}
              pick={{
                items: CACHE_SIZES.map(m => ({
                  value: String(m),
                  title: `${m} MB`,
                })),
                value: String(cacheMemoryMb()),
                onChange: v => usePlaybackMore({cacheMemoryMb: Number(v)}),
              }}
            />
          ),
        },
        {
          title: tr('Buffer duration'),
          words: tr('Read-ahead time'),
          row: () => (
            <SettingRow
              icon="timer"
              title={tr('Buffer duration')}
              subtitle={tr(
                'Current: {0} seconds, the maximum video to read ahead',
                cacheSeconds(),
              )}
              pick={{
                items: CACHE_TIMES.map(t => ({
                  value: String(t),
                  title: `${t}${tr(' s')}`,
                })),
                value: String(cacheSeconds()),
                onChange: v => usePlaybackMore({cacheSeconds: Number(v)}),
              }}
            />
          ),
        },
        {
          title: tr('Network check'),
          words: tr('diagnostics network test proxy exit address connection'),
          row: () => <NetworkCheckRow />,
        },
      ];
    case 'style':
      return [
        {
          title: tr('Language'),
          words: 'Language 语言 English 简体中文',
          row: () => (
            <SettingRow
              icon="translate"
              title={tr('Language')}
              pick={{
                items: [
                  {value: 'system', title: tr('Follow system')},
                  ...languages().map(l => ({value: l.tag, title: l.name})),
                ],
                value: languageChoice(),
                onChange: tag => void useLanguage(tag),
              }}
            />
          ),
        },
        {
          title: tr('Skins'),
          row: () => (
            <SettingRow
              icon="paintBrush"
              title={tr('Skins')}
              subtitle={tr(
                'Current: {0}',
                skin() === LEGACY_SKIN
                  ? tr('Legacy')
                  : Skins.name(skin(), language()),
              )}
              onPress={() => navigate({name: 'skins'})}
            >
              <View
                class="bg-primary"
                style={{width: 24, height: 24, borderRadius: 12}}
              />
            </SettingRow>
          ),
        },
        ...(glassPossible()
          ? [
              {
                title: tr('Window transparency'),
                words: tr(
                  'transparent translucent glass aero acrylic mica blur frosted desktop wallpaper see-through',
                ),
                row: () => (
                  <SwitchRow
                    icon="browsers"
                    title={
                      platform.os === 'android'
                        ? tr('See the wallpaper through the app')
                        : tr('See the desktop through the window')
                    }
                    subtitle={tr(
                      'Glass like Windows 7 under any skin; how clear, where and blur are on the Skins page',
                    )}
                    checked={glassOn()}
                    onChange={on => useGlass({on})}
                  />
                ),
              },
            ]
          : []),
        ...(windowFrame
          ? [
              {
                title: tr('Use the system title bar'),
                words: tr('window frame title bar menu bar'),
                row: () => (
                  <SwitchRow
                    icon="browsers"
                    title={tr('Use the system title bar')}
                    subtitle={tr(
                      'Keep the usual window frame instead of the title bar and menu bar a skin draws',
                    )}
                    checked={systemTitleBar()}
                    onChange={on => useWindowBar('system', on)}
                  />
                ),
              },
            ]
          : []),
        ...(!windowFrame || systemTitleBar() || token('menubar-height') === 0
          ? []
          : [
              {
                title: tr('Hide the title bar'),
                words: tr('window frame title bar menu bar'),
                row: () => (
                  <SwitchRow
                    icon="rows"
                    title={tr('Hide the title bar')}
                    subtitle={tr(
                      'The window buttons move into the menu bar. Turns off “{0}”',
                      tr('Hide the menu bar'),
                    )}
                    checked={hideTitleBar()}
                    onChange={on => useWindowBar('title', on)}
                  />
                ),
              },
              {
                title: tr('Hide the menu bar'),
                words: tr('window frame title bar menu bar'),
                row: () => (
                  <SwitchRow
                    icon="rows"
                    title={tr('Hide the menu bar')}
                    subtitle={tr(
                      'More room for pages and videos. Alt or the menu button in the title bar shows it for a moment; keyboard shortcuts still work. Turns off “{0}”',
                      tr('Hide the title bar'),
                    )}
                    checked={hideMenuBar()}
                    onChange={on => useWindowBar('menu', on)}
                  />
                ),
              },
            ]),
        ...(platform.os !== 'ios'
          ? [
              {
                title: tr('App icon'),
                words: tr('logo launcher dock taskbar tray icon'),
                row: () => (
                  <SettingRow
                    icon="image"
                    leading={
                      <Image
                        src={appIconImage()}
                        style={{width: 24, height: 24, borderRadius: 5}}
                      />
                    }
                    title={tr('App icon')}
                    subtitle={tr(
                      'Current: {0}',
                      tr(APP_ICONS.find(i => i.id === appIcon())!.name),
                    )}
                    pick={{
                      items: APP_ICONS.map(i => ({
                        value: i.id,
                        title: tr(i.name),
                      })),
                      value: appIcon(),
                      onChange: useAppIcon,
                    }}
                  />
                ),
              },
            ]
          : []),
        {
          title: tr('Warm light'),
          words: tr(
            'eye care warm blue light night mode night light color temperature',
          ),
          row: () => <WarmRows />,
        },
        {
          title: tr('Low resource mode'),
          words: tr('battery performance low end memory smooth'),
          row: () => (
            <SwitchRow
              icon="gauge"
              title={tr('Low resource mode')}
              subtitle={tr(
                'No animations, the smallest thumbnails, nothing loaded while the pointer rests on a video, and a smaller image cache. For older computers or to save laptop battery',
              )}
              checked={lowResource()}
              onChange={useLowResource}
            />
          ),
        },
        {
          title: tr('Video list style'),
          words: tr('list grid text only layout'),
          row: () => (
            <SettingRow
              icon="listDashes"
              title={tr('Video list style')}
              pick={{
                items: VIDEO_LAYOUTS.map(l => ({
                  value: l.id,
                  title: tr(l.name),
                })),
                value: videoLayout(),
                onChange: useVideoLayout,
              }}
            />
          ),
        },
        {
          title: tr('Pure black theme'),
          words: 'AMOLED',
          row: () => (
            <SwitchRow
              icon="moon"
              title={tr('Pure black theme')}
              subtitle={tr('Pure black background in dark mode')}
              checked={pureBlack()}
              onChange={on => useLookSwitch(pureBlack, on)}
            />
          ),
        },
        {
          title: tr('Compact mode'),
          words: tr('spacing density'),
          row: () => (
            <SwitchRow
              icon="rows"
              title={tr('Compact mode')}
              subtitle={tr(
                'Tighter lists, menus and settings rows, so more fits on screen',
              )}
              checked={compact()}
              onChange={on => useLookSwitch(compact, on)}
            />
          ),
        },
        {
          title: tr('App font'),
          words: tr('Font size text size'),
          row: () => <FontRow />,
        },
        {
          title: tr('Page transitions'),
          row: () => (
            <SettingRow
              icon="spiral"
              title={tr('Page transitions')}
              subtitle={tr(
                'Current: {0}',
                tr(
                  PAGE_TRANSITIONS.find(t => t.id === pageTransition())?.name ??
                    '',
                ),
              )}
              pick={{
                items: PAGE_TRANSITIONS.map(t => ({
                  value: t.id,
                  title: tr(t.name),
                })),
                value: pageTransition(),
                onChange: usePageTransition,
              }}
            />
          ),
        },
        {
          title: tr('Reduce animations'),
          words: tr('animation motion reduce motion accessibility'),
          row: () => (
            <SettingRow
              icon="videoCameraSlash"
              title={tr('Reduce animations')}
              subtitle={
                lowResource()
                  ? tr('Set by Low resource mode')
                  : tr(
                      'Current: {0}{1}. With fewer animations, page changes, expanding sections and hover effects finish at once',
                      tr(
                        MOTIONS.find(m => m.id === motionPreference())?.name ??
                          '',
                      ),
                      motionPreference() === 'system'
                        ? reduceMotion()
                          ? tr(' (animations are off in the system)')
                          : tr(' (animations are on in the system)')
                        : '',
                    )
              }
              disabled={lowResource()}
              pick={{
                items: MOTIONS.map(m => ({value: m.id, title: tr(m.name)})),
                value: motionPreference(),
                onChange: useMotion,
              }}
            />
          ),
        },
        {
          title: tr('Navigation bar style'),
          words: tr('sidebar bottom bar'),
          row: () => (
            <SettingRow
              icon="sidebar"
              title={tr('Navigation bar style')}
              pick={{
                items: NAVIGATION_STYLES.map(n => ({
                  value: n.id,
                  title: tr(n.name),
                })),
                value: navigationStyle(),
                onChange: useNavigationStyle,
              }}
            />
          ),
        },
        ...(!touchFirst || isTablet()
          ? [
              {
                title: tr('Hide the side rail while watching'),
                words: tr('sidebar bottom bar'),
                row: () => (
                  <SwitchRow
                    icon="sidebar"
                    title={tr('Hide the side rail while watching')}
                    subtitle={tr(
                      'The video gets its room, as on YouTube; theater mode always hides it',
                    )}
                    checked={watchHidesRail()}
                    onChange={useWatchHidesRail}
                  />
                ),
              },
            ]
          : []),
        ...(!touchFirst || isTablet() || tv()
          ? [
              {
                title: tr('Side rail icons only'),
                words: tr('sidebar bottom bar'),
                row: () => (
                  <SwitchRow
                    icon="sidebar"
                    title={tr('Side rail icons only')}
                    subtitle={tr(
                      'Hides the page names so the rail is narrower; pointing at an icon shows its name',
                    )}
                    checked={railIconsOnly()}
                    onChange={useRailIconsOnly}
                  />
                ),
              },
            ]
          : []),
        {
          title: tr('Default start page'),
          row: () => (
            <SettingRow
              icon="house"
              title={tr('Default start page')}
              pick={{
                items: START_PAGES.map(p => ({value: p.id, title: tr(p.name)})),
                value: startPage(),
                onChange: useStartPage,
              }}
            />
          ),
        },
        {
          title: tr('Minimum video card width'),
          words: tr('column width columns'),
          row: () => (
            <SettingRow
              icon="gridFour"
              title={tr('Minimum video card width')}
              subtitle={tr(
                'Current: {0} px. Smaller fits more videos per row',
                minCardWidth(),
              )}
              pick={{
                items: CARD_WIDTHS.map(w => ({
                  value: String(w),
                  title: `${w}${tr(' px')}`,
                })),
                value: String(minCardWidth()),
                onChange: v => useCardWidth(Number(v)),
              }}
            />
          ),
        },
        {
          title: tr('Thumbnail quality'),
          words: tr('Thumbnail'),
          row: () => (
            <SettingRow
              icon="image"
              title={tr('Thumbnail quality')}
              subtitle={
                lowResource()
                  ? tr('Set by Low resource mode')
                  : tr(
                      'Current: {0}',
                      tr(
                        THUMBNAIL_QUALITIES.find(
                          q => q.id === thumbnailQuality(),
                        )?.name ?? '',
                      ),
                    )
              }
              disabled={lowResource()}
              pick={{
                items: THUMBNAIL_QUALITIES.map(q => ({
                  value: q.id,
                  title: tr(q.name),
                })),
                value: thumbnailQuality(),
                onChange: useThumbnailQuality,
              }}
            />
          ),
        },
        {
          title: tr('Use dark theme on the video page'),
          row: () => (
            <SwitchRow
              icon="circleHalf"
              title={tr('Use dark theme on the video page')}
              checked={darkWatchPage()}
              onChange={on => useLookSwitch(darkWatchPage, on)}
            />
          ),
        },
        ...(!touchFirst
          ? [
              {
                title: tr('Show bottom status bar'),
                row: () => (
                  <SwitchRow
                    icon="lineSegment"
                    title={tr('Show bottom status bar')}
                    subtitle={tr(
                      'libmpv version and status at the bottom of the window',
                    )}
                    checked={showStatusBar()}
                    onChange={on => useWindowBar('status', on)}
                  />
                ),
              },
            ]
          : []),
        ...(windowFrame
          ? [
              {
                title: tr('Minimize to tray on close'),
                words: tr('tray background playback'),
                row: () => (
                  <SwitchRow
                    icon="layout"
                    title={tr('Minimize to tray on close')}
                    subtitle={tr(
                      'The close button hides the window to the tray icon and playback continues; exit from the tray menu',
                    )}
                    checked={closeToTray()}
                    onChange={on => useSwitch(closeToTray, on)}
                  />
                ),
              },
            ]
          : []),
        ...(windowFrame
          ? [
              {
                title: tr('Minimize to tray'),
                words: tr('tray background playback'),
                row: () => (
                  <SwitchRow
                    icon="minus"
                    title={tr('Minimize to tray')}
                    subtitle={tr(
                      'Minimizing hides the window to the tray icon and takes it off the taskbar; click the icon to bring it back',
                    )}
                    checked={minimizeToTray()}
                    onChange={on => useSwitch(minimizeToTray, on)}
                  />
                ),
              },
            ]
          : []),
        ...(X11Mode.offered()
          ? [
              {
                title: tr('X11 compatibility mode'),
                words: tr('Wayland on top picture in picture'),
                row: () => <X11ModeRow />,
              },
            ]
          : []),
      ];
    default:
      return [];
  }
}

/** Asks [title] with [description], then runs [clear] on Clear. */
/** Which servers Lumtub connects to and what each learns, opened in place
 * (`openPrivacyConnections`). */
function ConnectedServers(props: {page?: boolean}) {
  const notInUse = tr('Not in use');
  const relay = () =>
    PLAYBACK_SOURCES.find(p => p.id === playbackSource() && p.id !== 'youtube');
  const dns = () => DNS_SERVERS.find(d => d.id === dnsServer() && d.id !== '');
  const heading = (text: string) => (
    <Text
      role="header"
      class="text-muted-foreground"
      style={{
        fontSize: type.caption,
        fontWeight: '600',
        paddingHorizontal: space.lg,
        paddingTop: space.md,
      }}
    >
      {text}
    </Text>
  );
  const fixed = (
    icon: IconName,
    title: string,
    hosts: string,
    detail: string,
    state: string,
  ) => (
    <SettingRow icon={icon} title={title} subtitle={`${hosts}\n${detail}`}>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {state}
      </Text>
    </SettingRow>
  );
  return (
    <View>
      <If when={!props.page}>
        <SettingRow
          icon="network"
          title={tr('Connected servers')}
          subtitle={tr(
            'Which servers Lumtub connects to and what each learns; whatever can be turned off can be turned off here',
          )}
          onPress={() =>
            navigate({name: 'settings', category: 'privacy', sub: 'servers'})
          }
        />
      </If>
      <If when={props.page}>
        <View style={{paddingLeft: space.xl, paddingBottom: space.md}}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, paddingHorizontal: space.lg}}
          >
            {tr(
              'Lumtub has no analytics, telemetry or crash reporting, and never uploads watch history, cookies or account data. These are all the servers it connects to; with a proxy on, all go through it.',
            )}
          </Text>
          {heading(tr('Required'))}
          {fixed(
            'monitorPlay',
            'YouTube',
            'www.youtube.com · *.googlevideo.com · i.ytimg.com · jnn-pa.googleapis.com',
            tr(
              'Search, lists, playback and thumbnails. YouTube sees your IP and what you watch, as in a browser',
            ),
            tr('Required'),
          )}
          {heading(tr('Can be turned off'))}
          <SwitchRow
            icon="listMagnifyingGlass"
            title={tr('YouTube search suggestions')}
            subtitle={`suggestqueries-clients6.youtube.com\n${tr('While you type in the search box, the text so far is sent to YouTube for suggestions')}`}
            checked={searchSuggestions()}
            onChange={on => useSwitch(searchSuggestions, on)}
          />
          <SwitchRow
            icon="fastForward"
            title={tr('SponsorBlock')}
            subtitle={`sponsor.ajay.app\n${tr("Sponsor segments are looked up by a prefix of the video ID's hash, so the server doesn't learn which video")}`}
            checked={sponsorBlock()}
            onChange={on => useSwitch(sponsorBlock, on)}
          />
          <SwitchRow
            icon="textT"
            title="DeArrow"
            subtitle={`sponsor.ajay.app · dearrow-thumb.ajay.app\n${tr("Replaces clickbait with community titles and thumbnails; titles are looked up by a prefix of the video ID's hash, replacement thumbnails are downloaded by video ID")}`}
            checked={deArrowTitles() || deArrowThumbnails()}
            onChange={on => {
              deArrowTitles.set(on);
              useSwitch(deArrowThumbnails, on);
            }}
          />
          <SwitchRow
            icon="thumbsDown"
            title="Return YouTube Dislike"
            subtitle={`returnyoutubedislikeapi.com\n${tr('Shows estimated dislikes on the watch page; sends it the ID of the video you watch')}`}
            checked={showDislikes()}
            onChange={on => useSwitch(showDislikes, on)}
          />
          {fixed(
            'graph',
            tr('Piped / Invidious'),
            relay() ? tr(relay()?.name ?? '') : notInUse,
            tr(
              'Fetch videos from YouTube for you; they learn which video you watch. Also tried briefly when YouTube answers 429',
            ),
            relay() ? tr('In use') : tr('Fallback only'),
          )}
          {fixed(
            'hardDrives',
            tr('Encrypted DNS'),
            dns()?.name ?? notInUse,
            tr(
              'Looks up host names on a direct connection; the DNS server learns which sites you visit, not what you do there',
            ),
            dns() ? tr('In use') : tr('Close'),
          )}
        </View>
      </If>
    </View>
  );
}

/** Clear local data (`_ClearDataDialog`): what to remove, the kinds that
 * leave no settings to redo chosen to start with. */
function ClearLocalDataRow() {
  const open = signal(false);
  const chosen = signal<LocalData[]>([]);
  const said = signal('');
  const show = () => {
    chosen.set(['history', 'progress', 'recommendations', 'cache']);
    open.set(true);
  };
  const clear = async () => {
    const kinds = chosen();
    open.set(false);
    said.set(await clearLocalData(kinds));
  };
  return (
    <>
      <SettingRow
        icon="broom"
        title={tr('Clear local data')}
        subtitle={
          said() ||
          tr(
            'Choose what to remove from this computer; favorites, playlists and followed channels are kept',
          )
        }
        onPress={show}
      />
      <Modal
        open={open()}
        title={tr('Clear local data')}
        onClose={() => open.set(false)}
        actions={
          <>
            <Button
              label={tr('Cancel')}
              variant="ghost"
              onPress={() => dismiss(() => open.set(false))}
            />
            <Button
              label={tr('Clear')}
              disabled={chosen().length === 0}
              onPress={() => void clear()}
            />
          </>
        }
      >
        <View>
          <Each
            of={LOCAL_DATA}
            key={(kind: (typeof LOCAL_DATA)[number]) => kind.id}
          >
            {kind => (
              <Tick
                checked={chosen().includes(kind().id)}
                label={tr(kind().name)}
                onChange={on =>
                  chosen.set(
                    on
                      ? [...chosen(), kind().id]
                      : chosen().filter(k => k !== kind().id),
                  )
                }
              >
                <Text
                  class="text-popover-foreground"
                  style={{fontSize: type.body}}
                >
                  {tr(kind().name)}
                </Text>
              </Tick>
            )}
          </Each>
        </View>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr(
            "Only data on this computer is removed; your YouTube account isn't affected. Favorites, playlists and followed channels are kept.",
          )}
        </Text>
      </Modal>
    </>
  );
}

/** yt-dlp and Deno in use, opened in place (`openComponents`). */
function ComponentsRow(props: {page?: boolean}) {
  const status = () => componentStatus();
  return (
    <View>
      <If when={!props.page}>
        <SettingRow
          icon="puzzlePiece"
          title={tr('Components & data packs')}
          subtitle={`yt-dlp ${status().ytDlp ?? tr('Not installed')}`}
          onPress={() =>
            navigate({name: 'settings', category: 'storage', sub: 'components'})
          }
        />
      </If>
      <If when={props.page}>
        <View style={{paddingLeft: space.xl, paddingBottom: space.md}}>
          <SettingRow
            icon="terminal"
            title="yt-dlp"
            subtitle={status().ytDlp ?? tr('Not installed')}
          >
            <If when={status().canRollBack}>
              <Button
                label={tr('Roll back to previous version')}
                variant="ghost"
                onPress={rollBackYtDlp}
              />
            </If>
          </SettingRow>
          <SettingRow
            icon="code"
            title="Deno"
            subtitle={status().deno ?? tr('Not installed')}
          />
          <SettingRow
            icon="arrowLineDown"
            title={
              status().checking
                ? tr('Checking for updates…')
                : tr('Check for updates now')
            }
            subtitle={
              componentsSaid() ||
              tr(
                'Downloads only from the official GitHub Release and verifies SHA-256. Takes effect after restart',
              )
            }
            disabled={status().checking}
            onPress={() => void checkComponents(true)}
          />
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, paddingHorizontal: space.lg}}
          >
            {tr(
              "New libmpv falls back to the built-in version automatically if it fails. If videos won't play after a yt-dlp update, you can roll back to the previous version.",
            )}
          </Text>
          <PacksSection />
        </View>
      </If>
    </View>
  );
}

/** Clear cache, with what the cache holds now. */
function ClearCacheRow() {
  const usage = signal('');
  const said = signal('');
  const measure = () => void cacheUsage().then(u => usage.set(u));
  measure();
  return (
    <SettingRow
      icon="broom"
      title={tr('Clear cache')}
      subtitle={
        said() ||
        tr(
          'Using {0}. Only thumbnails and temporary files created by Lumtub are cleared',
          usage(),
        )
      }
    >
      <Button
        label={tr('Clear')}
        onPress={() =>
          void clearCache().then(s => {
            said.set(s);
            measure();
          })
        }
      />
    </SettingRow>
  );
}

/** Export settings and Import settings, with what the last one did. */
function BackupRow() {
  const said = signal('');
  return (
    <>
      <SettingRow
        icon="fileArrowUp"
        title={tr('Export settings')}
        subtitle={
          said() ||
          tr(
            'Saves one backup file with your settings, subscriptions, favorites, Watch later, playlists and everything you learnt (vocabulary book with its pictures and sounds, reviews, known words, AI explanations), without accounts, watch history or local paths',
          )
        }
      >
        <Button
          label={tr('Export')}
          onPress={() => void exportBackup().then(s => said.set(s))}
        />
      </SettingRow>
      <SettingRow
        icon="downloadSimple"
        title={tr('Import settings')}
        subtitle={tr(
          'Restore from a backup file; it is merged with what is here, so nothing on this device is lost',
        )}
      >
        <Button
          label={tr('Import')}
          onPress={() => void importBackup().then(s => s && said.set(s))}
        />
      </SettingRow>
    </>
  );
}

async function confirmReset(): Promise<void> {
  const answer = await AlertDialog.show({
    title: tr('Reset all settings?'),
    description: tr(
      'Playback, appearance and privacy settings will all be reset to defaults.',
    ),
    actions: [
      {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
      {id: 'reset', label: tr('Reset'), role: 'destructive'},
    ],
    closeOnEscape: true,
  });
  if (answer.action === 'reset') await resetSettings();
}

async function confirmClear(
  title: string,
  description: string,
  clear: () => void,
): Promise<void> {
  const answer = await AlertDialog.show({
    title,
    description,
    actions: [
      {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
      {id: 'clear', label: tr('Clear'), role: 'destructive'},
    ],
    closeOnEscape: true,
  });
  if (answer.action === 'clear') clear();
}

/** How many videos download at a time, kept in the download list the
 * Flutter app shares. */
function ConcurrentRow() {
  concurrent.set(Downloads.list().concurrent);
  const label = (n: number) => (n === 2 ? tr('{0} (default)', n) : String(n));
  const choose = (value: string) => {
    if (Downloads.setConcurrent(Number(value))) concurrent.set(Number(value));
  };
  return (
    <SettingRow
      icon="stack"
      title={tr('Simultaneous downloads')}
      subtitle={tr(
        'Up to {0} videos download at a time; live recordings are not counted',
        concurrent(),
      )}
      pick={{
        items: CONCURRENT.map(n => ({value: String(n), title: label(n)})),
        value: String(concurrent()),
        onChange: choose,
      }}
    />
  );
}

/** The language subtitles turn on in: the interface language's, or one
 * of the languages the interface has, named in the interface language. */
function SubtitleLanguageRow() {
  const items = () => {
    const tags = languages().map(l => l.tag);
    const names = Languages.names(language(), tags);
    const own = names[tags.indexOf(language())] || language();
    return [
      {value: 'original', title: tr("Video's own language")},
      {value: 'interface', title: tr('Interface language ({0})', own)},
      ...tags.map((tag, i) => ({value: tag, title: names[i] || tag})),
    ];
  };
  const value = () => (subtitleOriginal() ? 'original' : subtitleLanguage());
  const shown = () => items().find(i => i.value === value())?.title ?? value();
  return (
    <SettingRow
      icon="subtitles"
      title={tr('First subtitle language')}
      subtitle={tr('Current: {0}', shown())}
      pick={{
        items: items(),
        value: value(),
        onChange: useSubtitleLanguage,
      }}
    />
  );
}

/** The actions whose keys can be changed here, as the Flutter app names
 * them (lib/ui/player_shortcuts.dart `shortcutActionLabel`): those this
 * build does. */
/** Every action, in the Flutter app's order, with where it works. */
const ACTIONS = Shortcuts.keys('');

export function shortcutNames(): {
  action: string;
  title: string;
  page: boolean;
}[] {
  const names: Record<string, string> = {
    playPause: tr('Play or pause'),
    seekBack: tr('Back {0} s', seekSeconds()),
    seekForward: tr('Forward {0} s', seekSeconds()),
    longSeekBack: tr('Back {0} s', longSeekSeconds()),
    longSeekForward: tr('Forward {0} s', longSeekSeconds()),
    volumeUp: tr('Volume up {0}%', volumeStep()),
    volumeDown: tr('Volume down {0}%', volumeStep()),
    mute: tr('Mute'),
    slower: tr('Slow down playback'),
    faster: tr('Speed up playback'),
    fullscreen: tr('Fullscreen'),
    exitFullscreen: tr('Exit fullscreen'),
    previous: tr('Previous video'),
    next: tr('Next video'),
    frameBack: tr('Previous frame'),
    frameForward: tr('Next frame'),
    start: tr('Start'),
    end: tr('End'),
    lineBack: tr('Previous line'),
    lineNext: tr('Next line'),
    lineReplay: tr('Replay this line'),
    lineLoop: tr('Loop this line on or off'),
    shadow: tr('Record yourself saying this line'),
    linePause: tr('Pause after each line on or off'),
    revealTranslation: tr('Show or hide the translation'),
    copySubtitle: tr('Copy the current subtitle'),
    saveNote: tr('Save a note at this moment'),
    theater: tr('Theater mode'),
    fillWindow: tr('Fill the window'),
    lightsOff: tr('Lights off'),
    screenshot: tr('Screenshot'),
    stats: tr('Show or hide playback stats'),
    captions: tr('Subtitles on or off'),
    captionsBigger: tr('Larger subtitles'),
    captionsSmaller: tr('Smaller subtitles'),
    miniPlayer: tr('Mini player'),
    danmaku: tr('Bullet chat on or off'),
    chapterBack: tr('Previous chapter'),
    chapterNext: tr('Next chapter'),
    search: tr('Search'),
    incognito: tr('Incognito mode'),
    back: tr('Go back'),
    top: tr('Scroll to the top'),
    bottom: tr('Scroll to the bottom'),
    pageDown: tr('Scroll down a page'),
    pageUp: tr('Scroll up a page'),
    help: tr('Keyboard shortcuts'),
  };
  return ACTIONS.map(a => ({
    action: a.action,
    title: names[a.action] ?? a.action,
    page: a.page,
  }));
}

/** One action's keys: each can be removed, a key pressed is added, and
 * the defaults come back with Reset (lib/ui/shortcut_settings.dart). */
function ShortcutRow(props: {action: string; title: string}) {
  const listening = signal(false);
  const note = signal('');
  let catcher: ViewRef | undefined;
  const keys = () => keysOf(props.action);
  const owner = (key: string) =>
    shortcutKeys().find(
      a =>
        a.action !== props.action &&
        a.keys.includes(key) &&
        a.page === shortcutKeys().find(b => b.action === props.action)?.page,
    );
  const take = (e: KeyEvent) => {
    const key = Shortcuts.pressed(
      e.key,
      e.code,
      e.modifiers.control,
      e.modifiers.alt,
      e.modifiers.shift,
      e.modifiers.platform,
    );
    if (!key) {
      if (
        !['Shift', 'Control', 'Alt', 'Meta', 'AltGraph', 'CapsLock'].includes(
          e.key,
        )
      )
        note.set(
          tr('0-9 and the media keys stay as they are; press another key.'),
        );
      return;
    }
    const from = owner(key);
    const name = from
      ? (shortcutNames().find(n => n.action === from.action)?.title ??
        from.action)
      : '';
    listening.set(false);
    recordingKey.set(false);
    if (!keys().includes(key)) useShortcut(props.action, [...keys(), key]);
    note.set(
      from ? tr('{0} was taken from "{1}"', keymap.label(key), name) : '',
    );
  };
  const listen = () => {
    note.set('');
    listening.set(true);
    recordingKey.set(true);
    queueMicrotask(() => catcher?.focus());
  };
  const stop = () => {
    listening.set(false);
    recordingKey.set(false);
  };
  cleanup(stop);
  return (
    <View>
      <SettingRow
        icon="keyboard"
        title={props.title}
        subtitle={note() || undefined}
      >
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
            flexWrap: 'wrap',
            justifyContent: 'flex-end',
            maxWidth: 420,
          }}
        >
          <Each of={keys()} key={(k: string) => k}>
            {key => (
              <View
                class="bg-muted rounded-(--radius)"
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  paddingLeft: space.sm,
                  height: 28,
                }}
              >
                <Text class="text-foreground" style={{fontSize: type.caption}}>
                  {keymap.label(key())}
                </Text>
                <Button
                  label={`${tr('Remove')} ${keymap.label(key())}`}
                  icon="x"
                  iconOnly
                  variant="ghost"
                  size="sm"
                  onPress={() =>
                    useShortcut(
                      props.action,
                      keys().filter(k => k !== key()),
                    )
                  }
                />
              </View>
            )}
          </Each>
          <If
            when={listening()}
            else={
              <Button
                label={tr('Add a key')}
                accessibilityLabel={`${tr('Add a key')}: ${props.title}`}
                size="sm"
                onPress={listen}
              />
            }
          >
            <View
              ref={node => (catcher = node)}
              focusable
              captureKeys="all"
              role="button"
              accessibilityLabel={`${tr('Press a key')}: ${props.title}`}
              class="border border-ring rounded-(--radius)"
              style={{
                height: 28,
                paddingHorizontal: space.sm,
                justifyContent: 'center',
              }}
              onKeyDown={take}
              onBlur={stop}
              onPress={() => catcher?.focus()}
            >
              <Text class="text-foreground" style={{fontSize: type.caption}}>
                {tr('Press a key')}
              </Text>
            </View>
            <Button
              label={tr('Cancel')}
              size="sm"
              variant="ghost"
              onPress={stop}
            />
          </If>
          <Button
            label={tr('Reset')}
            accessibilityLabel={`${tr('Reset')}: ${props.title}`}
            size="sm"
            variant="ghost"
            onPress={() => (note.set(''), useShortcutReset(props.action))}
          />
        </View>
      </SettingRow>
    </View>
  );
}

/** The speeds' row, which opens their list and the default one
 * (lib/ui/pages/settings_subpages.dart `openPlaySpeed`): a speed's button
 * asks to make it the default or delete it. The player's speed menu offers
 * this list. */
function SpeedPage() {
  const adding = signal(false);
  /** The speed whose choices are asked, 0 for none. */
  const chosen = signal(0);
  const trimmed = (speed: number) => Number(speed.toFixed(2));
  const label = (speed: number) => `${trimmed(speed)}x`;
  const tip = (text: string) => (
    <Text class="text-muted-foreground" style={{fontSize: type.body}}>
      {text}
    </Text>
  );
  const add = (text?: string) => {
    adding.set(false);
    const value = text?.trim();
    if (value && !addSpeed(Number(value)))
      say(tr('Speed must be between 0.1 and 5'));
  };
  const removable = () => speeds().length > 1 && chosen() !== defaultSpeed();
  return (
    <>
      <View style={{gap: space.md, paddingHorizontal: space.lg}}>
        <View style={{alignItems: 'flex-end'}}>
          <Button
            label={tr('Reset')}
            variant="ghost"
            onPress={async () => {
              const sure = await confirm(
                tr('Reset speed?'),
                tr(
                  'Restores the default speed list and sets the default speed back to 1x.',
                ),
                tr('Reset'),
                false,
              );
              if (sure) resetSpeeds();
            }}
          />
        </View>
        {tip(
          tr(
            'Tap the buttons below to set the default (preferred) speed or delete it',
          ),
        )}
        <View>
          <Text class="text-foreground" style={{fontSize: type.title}}>
            {tr('Default speed')}
          </Text>
          {tip(label(defaultSpeed()))}
        </View>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Text
            class="text-foreground"
            style={{flex: 1, fontSize: type.title, fontWeight: '600'}}
          >
            {tr('Speed list')}
          </Text>
          <Button
            label={tr('Add')}
            variant="ghost"
            onPress={() => adding.set(true)}
          />
        </View>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <Each of={speeds()} key={(s: number) => String(s)}>
            {speed => (
              <Button
                label={label(speed())}
                variant={speed() === defaultSpeed() ? 'primary' : 'secondary'}
                onPress={() => chosen.set(speed())}
              />
            )}
          </Each>
        </View>
        {tip(tr("The speed menu in the player's bottom bar uses this list."))}
      </View>
      <Modal
        open={chosen() !== 0}
        title={label(chosen())}
        onClose={() => chosen.set(0)}
        width={360}
      >
        <Tap
          label={tr('Set as default speed')}
          onPress={() => (useDefaultSpeed(chosen()), chosen.set(0))}
        >
          <Text class="text-popover-foreground" style={{fontSize: type.title}}>
            {tr('Set as default speed')}
          </Text>
        </Tap>
        <Tap
          label={tr('Delete this item')}
          disabled={!removable()}
          onPress={() => (removeSpeed(chosen()), chosen.set(0))}
        >
          <Text class="text-popover-foreground" style={{fontSize: type.title}}>
            {tr('Delete this item')}
          </Text>
        </Tap>
      </Modal>
      <If when={adding()}>
        <Prompt
          title={tr('Add speed')}
          label={tr('Custom speed')}
          confirm={tr('Confirm')}
          help={() => tr('Between 0.1 and 5')}
          onDone={add}
        />
      </If>
    </>
  );
}

/** The second subtitle's language (lib/ui/pages/settings_subpages.dart
 * `openSubtitleSettings`): never, the interface's, the language spoken,
 * or one of the interface's languages. */
function SecondLanguageRow() {
  const items = () => {
    const tags = languages().map(l => l.tag);
    const names = Languages.names(language(), tags);
    const own = names[tags.indexOf(language())] || language();
    return [
      {value: 'never', title: tr('Never')},
      {value: 'interface', title: tr('Interface language ({0})', own)},
      {
        value: 'original',
        title: tr("Video's own language (uploaded or auto-generated)"),
      },
      ...tags.map((tag, i) => ({value: tag, title: names[i] || tag})),
    ];
  };
  const value = () => secondLanguage() || 'never';
  const shown = () => items().find(i => i.value === value())?.title ?? value();
  return (
    <SettingRow
      icon="closedCaptioning"
      title={tr('Second subtitle language')}
      subtitle={tr('Current: {0}', shown())}
      pick={{
        items: items(),
        value: value(),
        onChange: v => useSecondLanguage(v === 'never' ? '' : v),
      }}
    />
  );
}

/** The proxy: follow the system, none, or an address typed in, checked
 * by the Rust side before it is used (lib/network_proxy.dart). */
function ProxyRow() {
  // Read once: a later change of the setting must not make the row anew.
  const typed = signal(untracked(proxyAddress));
  const editing = signal(untracked(() => proxyMode() === 'manual'));
  const refused = signal(false);
  const choose = (mode: string) => {
    if (mode === 'manual') {
      editing.set(true);
      return;
    }
    editing.set(false);
    refused.set(false);
    useProxy(mode as ProxyMode);
  };
  const save = () => refused.set(!useProxy('manual', typed()));
  const now = () =>
    proxyMode() === 'manual'
      ? proxyAddress()
      : (proxyModes().find(m => m.value === proxyMode())?.title ?? '');
  return (
    <View>
      <SettingRow
        icon="lockKey"
        title={tr('Network proxy')}
        subtitle={tr('Current: {0}', now())}
        pick={{
          items: proxyModes(),
          value: editing() ? 'manual' : proxyMode(),
          onChange: choose,
        }}
      />
      <If when={editing()}>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.sm,
            paddingLeft: 64,
            paddingRight: space.lg,
            paddingBottom: space.sm,
          }}
        >
          <TextInput
            value={typed()}
            placeholder={tr('e.g. 127.0.0.1:7890 or socks5://127.0.0.1:7891')}
            accessibilityLabel={tr('Proxy address')}
            maxLength={300}
            onChange={e => typed.set(e.value)}
            onSubmit={save}
            style={{flex: 1}}
          />
          <Button label={tr('Save')} onPress={save} />
        </View>
        <If when={refused()}>
          <Text
            role="alert"
            class="text-destructive"
            style={{
              fontSize: type.caption,
              paddingLeft: 64,
              paddingBottom: space.sm,
            }}
          >
            {tr(
              'Enter host:port, optionally prefixed with http:// or socks5://',
            )}
          </Text>
        </If>
      </If>
    </View>
  );
}

/** How [choice] of `--vd-lavc-dr` is named (`directRendering`). */
const directLabel = (choice: DirectRendering) =>
  choice === 'auto' ? tr('auto (default)') : choice;

/** Marks a custom choice in a picker of presets. */
const CUSTOM = '\u0000custom';

/** Volume normalization: a preset, or the person's own audio filter. */
function NormalizationRow() {
  const editing = signal(false);
  const typed = signal(customAudioFilter());
  const refused = signal(false);
  const current = () => {
    if (customAudioFilter()) return tr('Custom: {0}', customAudioFilter());
    return (
      normalizationNames()[
        NORMALIZATIONS.indexOf(
          normalization() as (typeof NORMALIZATIONS)[number],
        )
      ] ?? ''
    );
  };
  const choose = (value: string) => {
    refused.set(false);
    if (value === CUSTOM) {
      typed.set(customAudioFilter());
      editing.set(true);
      return;
    }
    editing.set(false);
    usePlayback({normalization: value});
  };
  const save = () => {
    if (!PlayerTuning.filterUsable(typed())) {
      refused.set(true);
      return;
    }
    useTuning({customAudioFilter: typed()});
    editing.set(false);
  };
  const items = () => [
    ...NORMALIZATIONS.map((f, i) => ({
      value: f,
      title: normalizationNames()[i],
    })),
    {
      value: CUSTOM,
      title: customAudioFilter()
        ? tr('Custom: {0}', customAudioFilter())
        : tr('Custom'),
    },
  ];
  return (
    <View>
      <SettingRow
        icon="equalizer"
        title={tr('Volume normalization')}
        subtitle={tr('Current: {0}', current())}
        pick={{
          items: items(),
          value: editing() || customAudioFilter() ? CUSTOM : normalization(),
          onChange: choose,
        }}
      />
      <If when={editing()}>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.sm,
            paddingLeft: 64,
            paddingRight: space.lg,
            paddingBottom: space.sm,
          }}
        >
          <TextInput
            code
            value={typed()}
            placeholder={tr('e.g. loudnorm=I=-14:LRA=7:TP=-2')}
            accessibilityLabel={tr('Custom audio filter')}
            maxLength={4000}
            onChange={e => typed.set(e.value)}
            onSubmit={save}
            style={{flex: 1}}
          />
          <Button label={tr('Save')} onPress={save} />
        </View>
        <If when={refused()}>
          <Text
            role="alert"
            class="text-destructive"
            style={{
              fontSize: type.caption,
              paddingLeft: 64,
              paddingBottom: space.sm,
            }}
          >
            {tr('Invalid option value')}
          </Text>
        </If>
      </If>
    </View>
  );
}

/** The picture properties' names, as [PICTURE_KEYS]. */
const pictureNames = (): string[] => [
  tr('Brightness'),
  tr('Contrast'),
  tr('Saturation'),
  tr('Gamma'),
  tr('Hue'),
];
/** The audio delays offered, in milliseconds. */
const AUDIO_DELAYS = steps(-1000, 1000, 50);

/** Brightness, contrast, saturation, gamma, hue and the audio delay; a
 * playing video takes each at once. */
function AdjustmentRows() {
  const adjusted = () => picture().some(v => v !== 0) || audioDelayMs() !== 0;
  return (
    <View>
      <SettingRow
        icon="slidersHorizontal"
        title={tr('Video and A/V sync adjustments')}
        subtitle={
          adjusted()
            ? tr('Adjusted')
            : tr('Brightness, contrast, saturation, gamma, hue, audio delay')
        }
      >
        <Button
          label={tr('Reset')}
          disabled={!adjusted()}
          onPress={resetAdjustments}
        />
      </SettingRow>
      <Each of={[...PICTURE_KEYS]} key={(k: string) => k}>
        {(key, index) => (
          <View style={{paddingLeft: 40}}>
            <SettingRow
              icon="sun"
              title={pictureNames()[index()]}
              subtitle={String(picture()[index()])}
              pick={{
                items: steps(
                  -PICTURE_LIMITS[index()],
                  PICTURE_LIMITS[index()],
                  5,
                ).map(v => ({
                  value: String(v),
                  title: v > 0 ? `+${v}` : String(v),
                })),
                value: String(picture()[index()]),
                onChange: v =>
                  useAdjustment({index: index(), value: Number(v)}),
              }}
            />
          </View>
        )}
      </Each>
      <View style={{paddingLeft: 40}}>
        <SettingRow
          icon="waveform"
          title={tr('Audio delay')}
          subtitle={`${audioDelayMs()} ms`}
          pick={{
            items: (AUDIO_DELAYS.includes(audioDelayMs())
              ? AUDIO_DELAYS
              : [...AUDIO_DELAYS, audioDelayMs()].sort((a, b) => a - b)
            ).map(v => ({
              value: String(v),
              title: `${v > 0 ? '+' : ''}${v} ms`,
            })),
            value: String(audioDelayMs()),
            onChange: v => useAdjustment({audioDelayMs: Number(v)}),
          }}
        />
      </View>
    </View>
  );
}

/** Why a custom line was left out, as the Flutter app says it. */
const problemText = (problem: string): string =>
  ({
    profile: tr("Profiles aren't supported"),
    name: tr('Invalid option name'),
    blocked: tr("Lumtub doesn't allow setting this option"),
  })[problem] ?? tr('Invalid option value');

/** The person's own libmpv options in mpv.conf form, with the lines that
 * could not be used and why. */
function MpvConfRow() {
  const editing = signal(false);
  const typed = signal(mpvConf());
  const summary = () => {
    const check = confCheck();
    if (check.options === 0 && check.rejected.length === 0)
      return tr('Use mpv.conf format, e.g. demuxer-readahead-secs=20');
    return tr(
      '{0} options set{1}',
      check.options,
      check.rejected.length === 0
        ? ''
        : tr(", {0} lines couldn't be used", check.rejected.length),
    );
  };
  const save = () => {
    useTuning({mpvConf: typed()});
    editing.set(false);
  };
  return (
    <View>
      <SettingRow
        icon="code"
        title={tr('Custom mpv options')}
        subtitle={summary()}
      >
        <Button
          label={editing() ? tr('Save') : tr('Edit')}
          onPress={() => {
            if (editing()) save();
            else {
              typed.set(mpvConf());
              editing.set(true);
            }
          }}
        />
      </SettingRow>
      <If when={editing()}>
        <View
          style={{
            paddingLeft: 64,
            paddingRight: space.lg,
            paddingBottom: space.sm,
          }}
        >
          <TextInput
            code
            value={typed()}
            multiline
            placeholder="demuxer-readahead-secs=20"
            accessibilityLabel={tr('Custom mpv options')}
            maxLength={200000}
            onChange={e => typed.set(e.value)}
            style={{height: 160, padding: space.sm}}
          />
        </View>
      </If>
      <Each of={confCheck().rejected} key={(r: Rejected) => r.line}>
        {rejected => (
          <Text
            class="text-destructive"
            style={{
              fontSize: type.caption,
              paddingLeft: 64,
              paddingRight: space.lg,
              paddingBottom: space.xs,
            }}
          >
            {`${rejected().line}: ${problemText(rejected().problem)}`}
          </Text>
        )}
      </Each>
    </View>
  );
}

/** The levels of 限制 CA 信任范围 with their names (`CaRestrict`). */
const restrictLevels = (): {value: string; title: string}[] => [
  {value: 'off', title: tr('Off (default)')},
  {value: 'core', title: tr('Core: {0} countries and regions', 25)},
  {value: 'extended', title: tr('Extended: {0} countries and regions', 63)},
  {value: 'all', title: tr('Extended and under review: {0}', 71)},
  {value: 'custom', title: tr('My own list')},
];

/** 限制 CA 信任范围: a level, or the person's own list of countries. */
function RestrictRow() {
  const editing = signal(false);
  const typed = signal('');
  const now = () => {
    const name =
      restrictLevels().find(l => l.value === caRestrict())?.title ?? '';
    return restrictedCountries().length === 0
      ? name
      : `${name} (${restrictedCountries().join(' ')})`;
  };
  const choose = (level: string) => {
    if (level !== 'custom') {
      editing.set(false);
      useRestrict(level);
      return;
    }
    typed.set(
      caRestrictCustom() ||
        'CN HK MO KP MM VN AF KZ TM TJ UZ RU BY AZ IR SA AE SY EG LY SD ER GQ CU VE',
    );
    editing.set(true);
  };
  const save = () => {
    useRestrict('custom', typed());
    editing.set(false);
  };
  return (
    <View>
      <SettingRow
        icon="shield"
        title={tr('Restricted CA trust')}
        subtitle={tr(
          "Now: {0}. Refuses any site whose verified certificate chain holds a certificate authority of these jurisdictions, cross-signed ones included, for example a state that could order a forged certificate. Grouped by censorship and known HTTPS interception, not by any authority's own record; sites certified there will not open. Applies to every list, System too",
          now(),
        )}
        pick={{
          items: restrictLevels(),
          value: editing() ? 'custom' : caRestrict(),
          onChange: choose,
        }}
      />
      <If when={editing()}>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.sm,
            paddingLeft: 64,
            paddingRight: space.lg,
            paddingBottom: space.sm,
          }}
        >
          <TextInput
            value={typed()}
            placeholder={tr('Country codes, such as CN HK RU')}
            accessibilityLabel={tr('My own list')}
            maxLength={2000}
            onChange={e => typed.set(e.value)}
            onSubmit={save}
            style={{flex: 1}}
          />
          <Button label={tr('Save')} onPress={save} />
        </View>
      </If>
    </View>
  );
}

/** The audio output devices libmpv found, asked once per settings visit. */
function AudioDeviceRow() {
  const devices = signal<AudioDevice[]>([]);
  void AudioOutput.devices().then(found => devices.set(found));
  const describe = (name: string) =>
    name === 'auto'
      ? tr('Auto (system default)')
      : (devices().find(d => d.name === name)?.description ?? name);
  const items = () => {
    const listed = devices().filter(d => d.name !== 'auto');
    const known =
      audioDevice() === 'auto' || listed.some(d => d.name === audioDevice());
    return [
      {value: 'auto', title: tr('Auto (system default)')},
      ...listed.map(d => ({value: d.name, title: d.description})),
      ...(known ? [] : [{value: audioDevice(), title: audioDevice()}]),
    ];
  };
  return (
    <SettingRow
      icon="speakerHigh"
      title={tr('Audio output device')}
      subtitle={tr('Current: {0}', describe(audioDevice()))}
      pick={{items: items(), value: audioDevice(), onChange: useAudioDevice}}
    />
  );
}

/** 护眼暖色's choices with their names (`EyeCare`). */
const eyeCareNames = (): Record<EyeCare, string> => ({
  off: tr('Close'),
  always: tr('Always on'),
  sun: tr('Sunset to sunrise'),
  hours: tr('Set hours'),
});
/** Hours as the Flutter app shows a span of them (`_hoursLabel`). */
export const hoursLabel = (start: number, end: number) =>
  tr('{0}:00 to {1}:00', start, end);
/** The warmths offered, as colour temperatures. */
const WARMTHS = steps(0.1, 1, 0.1).map(w => Math.round(w * 10) / 10);

/** Whether the warm light's hours are open. Kept outside the row: picking
 * an hour can switch the warm light on or off, which builds the page
 * again, and the dialog stays open through that. */
const warmHoursOpen = signal(false);

/** The span of hours a warm light is on: the row opens the two hours to
 * pick (`_pickHours`). */
function WarmHoursRow() {
  const open = warmHoursOpen;
  const now = () => warmChoice();
  const hours = steps(0, 23, 1).map(h => ({
    value: String(h),
    title: `${h}:00`,
  }));
  return (
    <>
      <SettingRow
        icon="clock"
        title={tr('Warm light hours')}
        subtitle={hoursLabel(now().eyeCareStart, now().eyeCareEnd)}
        onPress={() => open.set(true)}
      />
      <Modal
        open={open()}
        title={tr('Warm light hours')}
        onClose={() => open.set(false)}
        actions={
          <Button
            label={tr('OK')}
            onPress={() => dismiss(() => open.set(false))}
          />
        }
      >
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Text class="text-foreground" style={{fontSize: type.body}}>
            {tr('From')}
          </Text>
          <Picker
            label={`${tr('Warm light hours')} · ${tr('From')}`}
            searchLabel={tr('Search')}
            icon="clock"
            items={hours}
            value={String(now().eyeCareStart)}
            onChange={v => useWarm({eyeCareStart: Number(v)})}
          />
          <Text class="text-foreground" style={{fontSize: type.body}}>
            {tr('to')}
          </Text>
          <Picker
            label={`${tr('Warm light hours')} · ${tr('to')}`}
            searchLabel={tr('Search')}
            icon="clock"
            items={hours}
            value={String(now().eyeCareEnd)}
            onChange={v => useWarm({eyeCareEnd: Number(v)})}
          />
        </View>
      </Modal>
    </>
  );
}

/** The app's font list and text size (`openFontSettings`). */
function FontPage() {
  const choices = computed(fontChoices);
  return (
    <View style={{gap: space.md, paddingHorizontal: space.lg}}>
      <View style={{alignItems: 'flex-end'}}>
        <Button
          label={tr('Reset')}
          variant="ghost"
          onPress={() => {
            useFont('auto');
            useTextScale(1);
          }}
        />
      </View>
      <Picker
        label={tr('Font')}
        searchLabel={tr('Search')}
        icon="textAa"
        items={choices()}
        value={font()}
        onChange={useFont}
      />
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <ValueSlider
          label={tr('Font size')}
          value={textScale()}
          min={TEXT_SCALES[0]}
          max={TEXT_SCALES[TEXT_SCALES.length - 1]}
          step={0.05}
          onChange={v => useTextScale(Math.round(v * 100) / 100)}
          onChangeEnd={v => useTextScale(Math.round(v * 100) / 100)}
        />
        <Text class="text-foreground" style={{fontSize: type.body}}>
          {Math.round(textScale() * 100)}%
        </Text>
      </View>
    </View>
  );
}

function FontRow() {
  const choices = computed(fontChoices);
  return (
    <OpenRow
      icon="textbox"
      title={tr('App font')}
      subtitle={tr(
        '{0} · font size {1}%',
        choices().find(f => f.value === font())?.title ??
          (font() === 'auto' || !font() ? tr('System default') : font()),
        Math.round(textScale() * 100),
      )}
      category="style"
      sub="font"
    />
  );
}

/** The warm light: when, on which hours, and how warm. */
function WarmRows() {
  const now = () => warmChoice();
  const label = () =>
    now().eyeCare === 'hours'
      ? hoursLabel(now().eyeCareStart, now().eyeCareEnd)
      : now().eyeCare === 'sun'
        ? tr('Sunset to sunrise ({0})', sunLabel())
        : eyeCareNames()[now().eyeCare];
  return (
    <View>
      <SettingRow
        icon="eye"
        title={tr('Warm light')}
        subtitle={tr(
          'Now: {0}. Lays a warm light over the whole window, video included, with less blue; black stays black and white turns warm like paper',
          label(),
        )}
        pick={{
          items: EYE_CARE.map(e => ({value: e, title: eyeCareNames()[e]})),
          value: now().eyeCare,
          onChange: v => useWarm({eyeCare: v as EyeCare}),
        }}
      />
      <If when={now().eyeCare === 'hours'}>
        <WarmHoursRow />
      </If>
      <If when={now().eyeCare !== 'off'}>
        <SettingRow
          icon="thermometer"
          title={tr('Color temperature')}
          subtitle={tr(
            '{0} K, lower is warmer; on a schedule it changes over an hour',
            WarmLight.kelvin(now().warmth),
          )}
          pick={{
            items: WARMTHS.map(w => ({
              value: w.toFixed(1),
              title: `${WarmLight.kelvin(w)} K`,
            })),
            value: (Math.round(now().warmth * 10) / 10).toFixed(1),
            onChange: v => useWarm({warmth: Number(v)}),
          }}
        />
      </If>
    </View>
  );
}
