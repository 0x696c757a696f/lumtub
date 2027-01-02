import {
  resource,
  openUrl,
  type Signal,
  platform,
  Clipboard,
  effect,
  Image,
  token,
  type JSX,
  keymap,
  reduceMotion,
  Scroll,
  type ScrollRef,
  signal,
  Text,
  untracked,
  View,
} from 'nsh';
import {scrollKeys} from '../app/page-scroll';
import {Application} from 'nsh/desktop';
import {
  AudioOutput,
  type AudioDevice,
  BlockLists,
  Downloads,
  LocalFiles,
  Formats,
  type FormatStatus,
  GraphicsCard,
  Network,
  Playback,
  Power,
  type WindowsVideo,
  Reminder,
  Languages,
  PlayerTuning,
  Skins,
  Upscale,
  X11Mode,
} from 'lumtub-native';
import {font, offeredFonts, LEGACY_SKIN, skin} from '../app/appearance';
import {drawsMenuBar} from '../shell/WindowBars';
import {
  blockChoices,
  blockedChannels,
  unrecommendedChannels,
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
  useFilterFollowed,
  useFilterSwitch,
  useHideShorts,
  useHideWatched,
  useMinLength,
} from '../app/filters';
import {forgetAll, history} from '../app/history';
import {forgetAllProgress} from '../app/progress';
import {exportBackup, importBackup} from '../app/backup';
import {HEART, REPOSITORY} from './support';
import {componentStatus} from '../app/components';
import {appVersion, updateStatus} from '../app/updates';
import {
  cacheUsage,
  changeCacheLocation,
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
  rtl,
  tr,
  trMessage,
  trn,
  useLanguage,
  keyNames,
} from '../app/l10n';
import {felt, tick} from '../app/haptics';
import {clearNotInterested, notInterested} from '../app/not-interested';
import {
  restoreSubtitleStyle,
  FEED_INTERVALS,
  feedAutoRefresh,
  feedRefreshMinutes,
  recordHistory,
  useFeedRefreshMinutes,
  SUBTITLE_FONTS,
  subtitleLook,
  useSubtitleLook,
  autoFullscreen,
  autoPlay,
  autoPlayUnmeteredOnly,
  exitFullscreenOnEnd,
  expandDescription,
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
  meteredQuality,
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
  autoLightsOff,
  lightsOffDim,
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
  secondColor,
  secondFont,
  secondOpacity,
  secondScale,
  libassSubtitles,
  subtitleLanguage,
  subtitleOriginal,
  subtitleMode,
  pipSubtitles,
  miniPlayerSubtitles,
  useSmallSubtitles,
  useDefaultQuality,
  useMeteredQuality,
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
  useLogLevel,
  useSwitch,
  useVolumeStep,
  volumeStep,
  useSecondLanguage,
  longSeekSeconds,
  useLongSeekSeconds,
  useSecondLook,
  useSecondScale,
  SUBTITLE_COLORS,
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
  Avatar,
  Button,
  compact,
  Icon,
  type IconName,
  minCardWidth,
  Modal,
  ValueSlider,
  Pressable,
  pressTarget,
  Prompt,
  SearchField,
  space,
  PageBar,
  Swatch,
  Tick,
  type,
  VIDEO_LAYOUTS,
  videoLayout,
  smoothWheel,
  displayWeight,
} from '../ui';
import {EASE_IN_POINTS, EXPAND} from '../app/motion';
import {AddBlocked, BlockedRow, KeywordRow, UnrecommendedRow} from './filters';
import {
  colorLabel,
  SubtitleColorDialog,
  SubtitleFontPrompt,
  SubtitlePreview,
} from './subtitle-style';
import {exportFollows, importFollows} from './follow-import';
import {updateBell} from '../app/account';
import {AccountSettings, SignOutRow} from './account-settings';
import {componentEntries, componentSummary} from './components';
import {serverEntries} from './connected-servers';
import {installedFonts, loadInstalledFonts} from '../app/system-fonts';
import {KnownLanguagesRow, modeTitle, SubtitleModeRow} from './subtitle-auto';
import {NetworkCheckRow, PlaybackTestRow} from './diagnostics';
import {
  BlockGroupActions,
  BlockGroupPage,
  blockGroupTitle,
  blockListEntries,
  blockListTitle,
} from './block-lists';
import {ScrobbleSettings} from './scrobble-settings';
import {disableCodecs, H264_NEEDED} from '../app/codecs';
import {decoding, inspect, warnOfQuality} from '../app/decoding';
import {navigate, playing, type SettingsSub} from '../app/nav';
import type {PlayerFigures} from './player-stats';
import {
  shortcutHelpOpen,
  showGestureHelp,
  showMouseHelp,
} from './shortcut-help';
import {
  grown,
  isTablet,
  SETTINGS_WIDE,
  touchFirst,
  windowFrame,
  isPhone,
} from '../app/form';
import {tv} from '../app/tv';
import {say} from '../app/say';
import {account} from '../app/account';
import {forgetChannels} from '../app/channel-playback';
import {forgetBrandings} from '../app/dearrow';
import {feedLoading, refreshFeed} from '../app/feed';
import {follows} from '../app/follows';
import {keysOf} from '../app/shortcuts';
import {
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
import {glassOn, useGlass} from '../app/glass';
import {learningEntries} from './learning-settings';
import {relayEntries, RelayActions, RelayRow} from './relay-servers';
import {UpdateCheckRow} from './update-settings';
import {SyncRow} from './learning-sync';
import {translationEntries, translationSummary} from './translation-settings';
import {ShortcutsRow} from './shortcut-settings';
import {colorEntries} from './accent';
import {FontPage} from './fonts';
import {speedEntries, SpeedReset} from './speeds';
import {glassPossible, glassTitle, warmEntries} from './look-settings';
import {
  emptyEntry,
  type Entry,
  gutter,
  headerEntry,
  LinedRow,
  LongRows,
  type OpenedPage,
  RowsPane,
  RowCard,
  Rows,
  SectionHeading,
  SettingsColumn,
  SIDE_WIDTH,
  tipEntry,
} from './setting-section';
import {
  InlineSlide,
  FactRow,
  IconPatch,
  PATCH_INSET,
  PlainRow,
  PlainTick,
  SettingRow,
  SplitSwitchRow,
  SwitchRow,
} from './setting-tiles';
import type {Slide} from './slide-setting';
import {measuredWidth} from '../ui/measured-width';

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

/** The groups as the list shows them: under three headings, each over one
 * card on a narrow window. */
const CATEGORY_CARDS = (
  [
    [
      'Player',
      [
        'play',
        'quality',
        'sound',
        'picture',
        'subtitles',
        'learning',
        'controls',
      ],
    ],
    [
      'YouTube',
      ['account', 'recommend', 'filters', 'subscriptions', 'enhance'],
    ],
    ['General', ['style', 'network', 'privacy', 'storage', 'about']],
  ] as const
).map(([heading, ids]) => ({
  heading,
  groups: ids.map(id => CATEGORIES.find(c => c.id === id)!),
}));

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

/** Settings (lib/ui/pages/settings_page.dart): a search box and the groups
 * at the left, the chosen group's settings at the right; in a narrow
 * window the groups alone, a group opening as a page of its own ([own]),
 * over the list kept as it was. [sub] is a page inside a group. */
export function SettingsPage(props: {
  category?: string;
  own?: boolean;
  sub?: SettingsSub;
  group?: string;
}) {
  const {width, measure} = measuredWidth('settings');
  // A wide window opens on the first group (Flutter's `initial`).
  const chosen = signal('play');
  const query = signal('');
  const wide = () => width() >= SETTINGS_WIDE;
  const searching = () => query().trim().length > 0;

  const matching = () => {
    const q = query().trim().toLowerCase();
    const rows: Entry[] = [];
    for (const c of CATEGORIES) {
      const whole = tr(c.title).toLowerCase().includes(q);
      const found = entries(c.id).filter(
        e =>
          (!e.kind || e.kind === 'own') &&
          (whole ||
            e.title.toLowerCase().includes(q) ||
            (e.words ?? '').toLowerCase().includes(q)),
      );
      if (found.length > 0) rows.push(headerEntry(tr(c.title)), ...found);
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

  // Opened on a group, a window's list has that group in its middle.
  let side: ScrollRef | undefined;
  const room = signal(0);
  const groups = signal<{y: number; height: number} | null>(null);
  const picked = signal<{y: number; height: number} | null>(null);
  let placed = !props.category;
  effect(() => {
    const [seen, all, row] = [room(), groups(), picked()];
    if (placed || !seen || !all || !row) return;
    placed = true;
    const middle = all.y + row.y + (row.height - seen) / 2;
    const end = all.y + all.height + space.xl - seen;
    untracked(() =>
      side?.scrollTo({y: Math.max(0, Math.min(end, middle)), animated: false}),
    );
  });

  const list = () => (
    <Scroll
      ref={(view: ScrollRef) => (side = view)}
      style={{flex: 1}}
      smoothWheel={smoothWheel()}
      contentStyle={{paddingBottom: space.xl}}
      onLayout={e => room.set(e.bounds.size.height)}
    >
      <If when={!tv()}>
        <View
          style={{
            paddingHorizontal: wide() ? space.md : gutter(),
            paddingTop: space.sm,
            paddingBottom: space.lg,
          }}
        >
          <SearchField
            value={query()}
            placeholder={tr('Search settings')}
            onChange={v => query.set(v)}
            onSubmit={() => {}}
          />
        </View>
      </If>
      <If when={!searching() || wide()}>
        <View
          role="tablist"
          accessibilityLabel={tr('Settings')}
          onLayout={e =>
            groups.set({
              y: e.bounds.origin.y,
              height: e.bounds.size.height,
            })
          }
        >
          <If when={!wide()}>
            <Section>
              <RowCard>
                <AccountTile onPress={() => choose('account')} />
              </RowCard>
            </Section>
          </If>
          <Each of={CATEGORY_CARDS}>
            {(card, block) => {
              const tiles = () => (
                <>
                  <Each of={card().groups}>
                    {(c, at) => (
                      <If
                        when={wide()}
                        else={
                          <If when={c().id !== 'account'}>
                            <CategoryTile
                              title={tr(c().title)}
                              subtitle={tr(c().subtitle)}
                              news={c().id === 'about' && updateStatus().news}
                              icon={c().icon}
                              lined={
                                at() >
                                (card().groups[0].id === 'account' ? 1 : 0)
                              }
                              onPress={() => choose(c().id)}
                            />
                          </If>
                        }
                      >
                        <SideRow
                          title={tr(c().title)}
                          icon={c().icon}
                          selected={!searching() && chosen() === c().id}
                          onPress={() => choose(c().id)}
                          news={c().id === 'about' && updateStatus().news}
                          // A TV shows the group the remote is on; OK is
                          // then only needed to step into its rows.
                          onFocused={() => {
                            if (searching() || chosen() !== c().id)
                              choose(c().id);
                          }}
                          onPlace={(y, height) => {
                            if (chosen() === c().id) picked.set({y, height});
                          }}
                        />
                      </If>
                    )}
                  </Each>
                  <If when={card().heading === 'YouTube'}>
                    <SignOutRow
                      row={
                        wide()
                          ? onPress => (
                              <SideRow
                                title={tr('Sign out')}
                                icon="signOut"
                                selected={false}
                                onPress={onPress}
                              />
                            )
                          : undefined
                      }
                    />
                  </If>
                </>
              );
              return (
                <If
                  when={wide()}
                  else={
                    <Section heading={tr(card().heading)}>
                      <RowCard>{tiles()}</RowCard>
                    </Section>
                  }
                >
                  <SideHeading
                    text={tr(card().heading)}
                    first={block() === 0}
                  />
                  {tiles()}
                </If>
              );
            }}
          </Each>
        </View>
      </If>
      <If when={searching() && !wide()}>
        <Rows entries={matching()} />
      </If>
    </Scroll>
  );

  // A wide window names the group over its rows; a pushed page has its
  // name in the bar. The rows are asked for inside, so that a setting which
  // brings or takes a row changes that row alone, not the whole page.
  const scrolled = (
    rows: () => Entry[],
    page: {named?: string; own?: OpenedPage} = {},
  ) => (
    <RowsPane>
      <Scroll
        style={{flex: 1}}
        smoothWheel={smoothWheel()}
        contentStyle={{
          paddingTop: page.own ? space.md : space.lg,
          paddingBottom: page.own ? space.xxl : space.xl,
        }}
        {...scrollKeys()}
      >
        <If when={page.named}>{id => <GroupTitle id={id()} />}</If>
        <Rows entries={rows()} own={page.own} />
      </Scroll>
    </RowsPane>
  );
  const group = (id: string, page: {named?: string; own?: OpenedPage}) =>
    scrolled(() => entries(id), page);
  const behindRow = (sub: SettingsSub) =>
    scrolled(() => subEntries(sub), {own: 'sub'});

  return (
    <View style={{flex: 1}} onLayout={e => measure(e.bounds.size.width)}>
      <View
        style={{
          flex: 1,
          flexDirection: 'column',
          display: covered() ? 'none' : 'flex',
        }}
      >
        <If when={wide()}>
          <View style={{flex: 1, flexDirection: 'row'}}>
            <View style={tv() ? {flex: 3} : {width: grown(SIDE_WIDTH, 1.4)}}>
              {list()}
            </View>
            <View class="bg-border" style={{width: 1}} />
            <View style={{flex: tv() ? 7 : 1}}>
              <If when={searching()}>{scrolled(matching)}</If>
              <If when={!searching()}>{group(chosen(), {named: chosen()})}</If>
            </View>
          </View>
        </If>
        <If when={width() > 0 && !wide()}>{list()}</If>
      </View>
      <If when={props.own}>
        <View
          testID="own-page"
          style={{
            flex: 1,
            flexDirection: 'column',
            display: props.sub ? 'none' : 'flex',
          }}
        >
          <PageBar title={title(props.category ?? '')} />
          {group(props.category ?? '', {own: 'category'})}
        </View>
      </If>
      <If when={props.sub}>
        <View style={{flex: 1}}>
          <PageBar
            title={subTitle(props.sub!, props.group)}
            trailing={subActions(props.sub!, props.group)}
          />
          {longPage(props.sub!, props.group) ?? behindRow(props.sub!)}
        </View>
      </If>
    </View>
  );
}

/** What a pushed page offers at the end of its heading. */
function subActions(sub: SettingsSub, group?: string): JSX.Element {
  switch (sub) {
    case 'blocked':
      return <AddBlocked />;
    case 'speed':
      return <SpeedReset />;
    case 'picture':
      return (
        <Button
          label={tr('Reset all')}
          variant="bar"
          onPress={resetAdjustments}
        />
      );
    case 'group':
      return <BlockGroupActions media={false} id={group ?? ''} />;
    case 'mediaGroup':
      return <BlockGroupActions media={true} id={group ?? ''} />;
    case 'piped':
    case 'invidious':
      return <RelayActions kind={sub} />;
    default:
      return undefined;
  }
}

function subTitle(sub: SettingsSub, group?: string): string {
  switch (sub) {
    case 'subtitles':
      return tr('Subtitle settings');
    case 'translation':
      return tr('Translation & AI');
    case 'sponsorblock':
      return tr('SponsorBlock');
    case 'speed':
      return tr('Speed settings');
    case 'font':
      return tr('App font');
    case 'color':
      return tr('Custom color');
    case 'picture':
      return tr('Video and A/V sync adjustments');
    case 'blocked':
      return tr('Blocked channels');
    case 'groups':
      return blockListTitle(false);
    case 'media':
      return blockListTitle(true);
    case 'group':
      return blockGroupTitle(false, group ?? '');
    case 'mediaGroup':
      return blockGroupTitle(true, group ?? '');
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
 * (`openBlockedChannels`); Add is in the page's heading. */
function blockedEntries(): Entry[] {
  const blocked = blockedChannels();
  const unrecommended = unrecommendedChannels();
  return [
    headerEntry(tr('Blocked channels')),
    ...(blocked.length === 0
      ? [
          emptyEntry(
            tr(
              'No channels blocked yet. Use “Add” at the top right, or choose “Block this channel” on a video card, channel page or the watch page.',
            ),
          ),
        ]
      : blocked.map(channel => ({
          title: channel.name,
          id: `blocked ${channel.id || channel.name}`,
          row: () => <BlockedRow channel={channel} />,
        }))),
    tipEntry(() =>
      tr(
        'Blocked channels never show in the home feed, Explore, search, related videos or the subscription feed. The list stays on this computer.',
      ),
    ),
    headerEntry(tr('Channels not recommended')),
    ...(unrecommended.length === 0
      ? [
          emptyEntry(
            tr(
              "None yet. Choose “Don't recommend this channel” on a video card, channel page or the watch page.",
            ),
          ),
        ]
      : unrecommended.map(channel => ({
          title: channel.name,
          id: `quiet ${channel.id}`,
          row: () => <UnrecommendedRow channel={channel} />,
        }))),
    tipEntry(() =>
      tr(
        'Channels not recommended stay out of the home feed, Explore and related videos, but still show in searches and follows.',
      ),
    ),
  ];
}

/** A row that opens the page [sub] of [category]. */
function OpenRow(props: {
  icon: IconName;
  title: string;
  subtitle?: string;
  category: string;
  sub: SettingsSub;
  /** Without the mark of a page that opens. */
  plain?: boolean;
  /** Its icon filled. */
  fill?: boolean;
}) {
  return (
    <SettingRow
      icon={props.icon}
      fill={props.fill}
      title={props.title}
      subtitle={props.subtitle}
      opens={!props.plain}
      onPress={() =>
        navigate({name: 'settings', category: props.category, sub: props.sub})
      }
    />
  );
}

/** A section of a narrow window's list of groups. */
function Section(props: {heading?: string; children?: JSX.Element}) {
  return (
    <SettingsColumn>
      <View style={{gap: space.sm, paddingBottom: space.xl}}>
        <If when={props.heading}>{text => <SectionHeading text={text()} />}</If>
        {props.children}
      </View>
    </SettingsColumn>
  );
}

/** The name over some groups of the side list. */
function SideHeading(props: {text: string; first: boolean}) {
  return (
    <Text
      role="header"
      class="text-muted-foreground"
      style={{
        fontSize: type.caption,
        lineHeight: 16,
        fontWeight: '600',
        paddingStart: space.xl,
        paddingEnd: space.lg,
        paddingTop: !props.first ? space.lg : tv() ? space.md : 0,
        paddingBottom: space.xs,
      }}
    >
      {props.text}
    </Text>
  );
}

/** The account over a narrow window's list: whose it is, or that signing
 * in is offered, and the mark of a page that opens. */
function AccountTile(props: {onPress: () => void}) {
  const signedIn = () => account().active && !!account().name;
  return (
    <Pressable
      look="band"
      role="tab"
      accessibilityLabel={tr('YouTube account')}
      onPress={props.onPress}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.lg,
        paddingHorizontal: space.lg,
        minHeight: 89,
        paddingTop: space.sm,
        paddingBottom: space.sm + 1,
      }}
    >
      <If
        when={signedIn()}
        else={
          <View
            class="bg-primary-wash rounded-full"
            style={{
              width: ACCOUNT_PICTURE,
              height: ACCOUNT_PICTURE,
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            <Icon name="userCircle" size={26} />
          </View>
        }
      >
        <Avatar
          channel={{name: account().name ?? '', avatar: account().avatar ?? ''}}
          size={ACCOUNT_PICTURE}
        />
      </If>
      <View style={{flex: 1}}>
        <Text
          class="text-foreground"
          style={{
            fontSize: type.title,
            lineHeight: 24,
            fontWeight: '600',
            numberOfLines: 1,
          }}
        >
          {signedIn() ? account().name : tr('YouTube account')}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 17}}
        >
          {signedIn()
            ? tr('YouTube account')
            : tr(
                'Browser sign-in, Google sign-in, syncing subscriptions and playlists',
              )}
        </Text>
      </View>
      <Icon
        name={rtl() ? 'caretLeft' : 'caretRight'}
        size={16}
        tone="muted-foreground"
      />
    </Pressable>
  );
}

/** The side of the account's picture over the list. */
const ACCOUNT_PICTURE = 48;

/** A group in a narrow window's list, a row of a card: its icon on a patch
 * washed with the skin's accent, its name, what it holds and the mark of a
 * page that opens (`_GroupTile`). */
function CategoryTile(props: {
  title: string;
  subtitle: string;
  icon: IconName;
  /** Whether a hairline parts it from the row over it in its card. */
  lined: boolean;
  /** Marks that an update is waiting. */
  news?: boolean;
  onPress: () => void;
}) {
  const row = () => (
    <SettingRow
      icon={props.icon}
      leading={
        <View>
          <IconPatch icon={props.icon} />
          <If when={props.news}>
            <NewsDot />
          </If>
        </View>
      }
      title={props.title}
      subtitle={props.subtitle}
      tab
      opens
      onPress={props.onPress}
    />
  );
  return (
    <If when={props.lined} else={row()}>
      <LinedRow start={PATCH_INSET}>{row()}</LinedRow>
    </If>
  );
}

/** A group in the side list: icon and name, the chosen one on the skin's
 * selected ground. A window's is a short row for a pointer; a TV's is its
 * own, for a remote and a sofa (docs/TV.md: no row under 56, menu names in
 * the larger size). */
function SideRow(props: {
  title: string;
  icon: IconName;
  selected: boolean;
  news?: boolean;
  onPress: () => void;
  /** A TV's remote has come to it. */
  onFocused?: () => void;
  /** Told where it is among the groups. */
  onPlace?: (y: number, height: number) => void;
}) {
  const sizes = tv() ? TV_SIDE : SIDE;
  return (
    <Pressable
      look="row"
      role="tab"
      selected={props.selected}
      accessibilityLabel={props.title}
      onPress={props.onPress}
      remote={on =>
        effect(() => {
          if (on()) untracked(() => props.onFocused?.());
        })
      }
      onLayout={e => props.onPlace?.(e.bounds.origin.y, e.bounds.size.height)}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.lg,
        marginHorizontal: space.md,
        marginVertical: 1,
        paddingHorizontal: space.md,
        paddingVertical: space.sm,
        minHeight: Math.max(sizes.row, pressTarget),
      }}
    >
      <View>
        <Icon
          name={props.icon}
          size={sizes.icon}
          tone={props.selected ? 'selected-foreground' : 'muted-foreground'}
        />
        <If when={props.news}>
          <NewsDot />
        </If>
      </View>
      <Text
        class={props.selected ? 'text-selected-foreground' : 'text-foreground'}
        style={{
          flex: 1,
          fontSize: sizes.name,
          lineHeight: 20,
          fontWeight: props.selected ? '600' : '500',
          // A TV's larger letters take a long name to a second line
          // instead of cutting it; its rows are tall enough for two.
          numberOfLines: tv() ? 2 : 1,
        }}
      >
        {props.title}
      </Text>
    </Pressable>
  );
}

/** The dot on the About group while an update is waiting (`UpdateDot`). */
function NewsDot() {
  return (
    <View
      class="bg-primary rounded-full"
      testID="update-dot"
      style={{position: 'absolute', top: 0, right: 0, width: 8, height: 8}}
    />
  );
}

/** The side list's row, icon and name: a window's, and a TV's. */
const SIDE = {row: 40, icon: 20, name: type.body} as const;
const TV_SIDE = {row: 56, icon: 24, name: type.title} as const;

/** A group's name over its rows on a wide window; the rows under it say
 * what it holds. */
function GroupTitle(props: {id: string}) {
  const group = () => CATEGORIES.find(c => c.id === props.id);
  return (
    <SettingsColumn>
      <View
        style={{
          paddingHorizontal: space.xs,
          paddingBottom: space.lg,
        }}
      >
        <Text
          role="header"
          class="text-foreground font-display"
          style={{
            fontSize: type.heading,
            lineHeight: tv() ? 28 : 32,
            fontWeight: displayWeight(tv() ? '600' : '700'),
          }}
        >
          {tr(group()?.title ?? '')}
        </Text>
      </View>
    </SettingsColumn>
  );
}

/** The codecs as the rows name them. */
const CODEC_NAMES: Record<string, string> = {
  av1: 'AV1',
  vp9: 'VP9',
  h264: 'H.264',
  vp8: 'VP8',
};

/** Whether [codec] is H.264 and no other is decoded in hardware here, so it
 * has to stay on (`FormatPolicy.canDisableH264`). */
const needed = (codec: string) =>
  codec === 'h264' &&
  Formats.refusal(formatStatus().disabled, [codec]) === codec;

/** Turns codec [id] off or on again, or says why it has to stay
 * (`toggleCodec`). */
function toggleCodec(id: string, off: boolean): void {
  const now = formatStatus().disabled;
  disableCodecs(off ? [...now, id] : now.filter(c => c !== id));
}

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
          status.disabled.map(c => CODEC_NAMES[c] ?? c).join(tr(', ')),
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

/** Graphics card: the card used from the next start, with a restart offered. */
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

/** The picture enhancement tiers this device offers (`UpscaleShaders.offered`). */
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
  hwdec: ['Hardware decoding method', 'Next video'],
  scale: ['Video scaling algorithm', 'Immediately'],
  deband: ['Debanding', 'Immediately'],
  interpolation: ['Frame interpolation', 'Next video'],
  'hwdec-codecs': ['Hardware-decoded codecs', 'Next video'],
  'vd-lavc-dr': ['Decode directly to video memory', 'Next video'],
  'video-sync': ['Video sync', 'Immediately'],
  autosync: ['Auto sync', 'Immediately'],
  af: ['Audio filter', 'Immediately'],
  'cache-secs': ['Cache read-ahead time', 'Immediately'],
  'demuxer-max-bytes': ['Cache memory limit', 'Immediately'],
  'volume-max': ['Max volume', 'Immediately'],
  cache: ['Network cache mode', 'Immediately'],
  'audio-device': ['Audio output device', 'Immediately'],
};

/** Advanced libmpv options: the options handed to libmpv, and a way back to the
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
            paddingVertical: space.md,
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
                  style={
                    // A phone has the value under its option, not beside it.
                    isPhone()
                      ? {gap: 2}
                      : {
                          flexDirection: 'row',
                          gap: space.md,
                          alignItems: 'center',
                        }
                  }
                >
                  <View style={{flex: isPhone() ? undefined : 1, gap: 2}}>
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
                      maxWidth: isPhone() ? undefined : 260,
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
          <If when={now()?.range === 'mapped' && now()?.savingPower}>
            {caption(
              tr('HDR is off while the phone saves power'),
              'text-muted-foreground',
            )}
          </If>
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
 * the video, the screen, the way the picture takes and what is seen, as
 * the player's figures [f] say. */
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
  const kind =
    transfer === 'pq'
      ? 'HDR10 (PQ)'
      : transfer === 'hlg'
        ? 'HLG'
        : tr('Standard range');
  const primaries = f?.primaries ?? '';
  const video = primaries ? `${kind} · ${primaries.toUpperCase()}` : kind;
  const kinds = f?.screenKinds;
  const screen = kinds
    ? kinds.join(', ') || tr('Standard range')
    : f?.screenHdr === true
      ? 'HDR10, HLG'
      : f?.screenHdr === false
        ? tr('Standard range')
        : tr('Not reported by the system');
  const path =
    f?.path === 'layer'
      ? tr('System video layer')
      : f?.path === 'swapchain'
        ? tr('HDR10 layer under the window')
        : f?.path === 'subsurface'
          ? tr('10-bit Wayland surface')
          : f?.path === 'decoder'
            ? tr('MediaCodec straight to the screen')
            : f?.path === 'mapped'
              ? tr('mpv maps HDR to standard range')
              : tr('Standard range picture');
  const output =
    f?.range === 'hdr'
      ? 'HDR'
      : f?.range === 'mapped'
        ? tr('HDR mapped to standard range')
        : f?.range === 'sdr'
          ? tr('Standard range')
          : tr('Not confirmed');
  return [video, screen, path, output];
}

/** The playback source (`playbackSource`): a named-server choice opens that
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
    // A custom one opens the servers, so which is used is seen.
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
          label={tr('Custom DoH address')}
          hint={tr('e.g. https://dns.example.com/dns-query')}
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

/** Block disputed religious groups / state media: the row that opens the list's page. */
function blockedSummary(): string {
  const blocked = blockedChannels().length;
  const unrecommended = unrecommendedChannels().length;
  return blocked + unrecommended === 0
    ? tr(
        'Add one here, or choose “Block this channel” on a video card, channel page or the watch page',
      )
    : tr('{0} blocked, {1} not recommended', blocked, unrecommended);
}

/** Where a chosen app icon shows on this system. */
function appIconNote(): string {
  if (platform.os === 'android')
    return tr(
      'The home screen icon; your launcher may take a moment to show it',
    );
  return platform.os === 'macos'
    ? tr(
        'Shown in the Dock while Lumtub runs; when it is closed the Dock shows the classic one',
      )
    : tr(
        'The icon on the window, taskbar and tray; the installed program keeps the classic one',
      );
}

function BlockListRow(props: {media: boolean}) {
  const master = () => (props.media ? blockStateMedia() : blockGroups());
  const onCount = () => (
    blockChoices(),
    BlockLists.groups(
      props.media ? 'state-media' : 'religion',
      language(),
    ).filter(g => g.on).length
  );
  return (
    <SettingRow
      icon={props.media ? 'megaphone' : 'prohibit'}
      fill={!props.media}
      title={blockListTitle(props.media)}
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
      opens
      onPress={() =>
        navigate({
          name: 'settings',
          category: 'filters',
          sub: props.media ? 'media' : 'groups',
        })
      }
    />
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
  tr('Off'),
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
/** The dialogs of the font and colour rows are open. */
const fontAsked = [signal(false), signal(false)];
const colorAsked = [signal(false), signal(false)];
/** Marks the font typed in among the fonts offered. */
const OTHER_FONT = '\u0000other';

/** One subtitle's font, size, colour and opacity
 * (`_subtitleStyleRows`). */
export function subtitleFaceEntries(second: boolean, inline = false): Entry[] {
  const i = second ? 1 : 0;
  const words = second
    ? tr('Second subtitle style')
    : tr('First subtitle style');
  const font = () => (second ? secondFont() : subtitleLook().font);
  const scale = () => (second ? secondScale() : subtitleLook().scale);
  const color = () => (second ? secondColor() : subtitleLook().color);
  const opacity = () => (second ? secondOpacity() : subtitleLook().opacity);
  const use = (
    change: {font?: string; color?: number; opacity?: number},
    preview = false,
  ) =>
    second ? useSecondLook(change, preview) : useSubtitleLook(change, preview);
  loadInstalledFonts();
  const known = () =>
    SUBTITLE_FONTS.some(f => f.id === font()) ||
    installedFonts().includes(font());
  const fontName = (id: string) => {
    const known = SUBTITLE_FONTS.find(f => f.id === id);
    return known?.name ? tr(known.name) : id || tr('Default');
  };
  return [
    {
      title: tr('Font'),
      words,
      row: () => (
        <>
          <SettingRow
            icon="textAUnderline"
            title={tr('Font')}
            subtitle={fontName(font())}
            pick={{
              label: `${words} · ${tr('Font')}`,
              items: [
                ...SUBTITLE_FONTS.map(f => ({
                  value: f.id || 'default',
                  title: fontName(f.id),
                })),
                {
                  value: OTHER_FONT,
                  title: known()
                    ? tr('Other font…')
                    : tr('Other font: {0}', font()),
                },
                // "Installed system fonts" (desktops).
                ...installedFonts()
                  .filter(name => !SUBTITLE_FONTS.some(f => f.id === name))
                  .map(name => ({value: name, title: name})),
              ],
              value: known() ? font() || 'default' : OTHER_FONT,
              onChange: v =>
                v === OTHER_FONT
                  ? fontAsked[i].set(true)
                  : use({font: v === 'default' ? '' : v}),
            }}
          />
          <If when={fontAsked[i]()}>
            <SubtitleFontPrompt
              initial={known() ? '' : font()}
              onDone={chosen => {
                fontAsked[i].set(false);
                if (chosen !== undefined) use({font: chosen});
              }}
            />
          </If>
        </>
      ),
    },
    {
      title: tr('Size'),
      words,
      row: () => {
        const change = (v: number, preview = false) =>
          second
            ? useSecondScale(v, preview)
            : useSubtitleLook({scale: v}, preview);
        const slide = (): Slide => ({
          label: second ? `${words} · ${tr('Size')}` : tr('Subtitle size'),
          value: scale(),
          min: 0.5,
          max: 3,
          step: 0.1,
          digits: 1,
          suffix: '×',
          onChange: v => change(v),
          onPreview: v => change(v, true),
        });
        return inline ? (
          <InlineSlide title={tr('Size')} slide={slide()} />
        ) : (
          <SettingRow
            icon="textAa"
            title={tr('Size')}
            subtitle={`${scale().toFixed(1)}×`}
            slide={slide()}
          />
        );
      },
    },
    {
      title: tr('Color'),
      words,
      row: () => (
        <>
          <SettingRow
            icon="palette"
            title={tr('Color')}
            subtitle={colorLabel(color())}
            onPress={() => colorAsked[i].set(true)}
          >
            <Swatch rgb={color()} label={colorLabel(color())} size={20} />
          </SettingRow>
          <If when={inline}>
            <View
              style={{
                flexDirection: 'row',
                flexWrap: 'wrap',
                gap: space.sm,
                paddingHorizontal: space.md,
              }}
            >
              <Each of={SUBTITLE_COLORS}>
                {rgb => (
                  <Swatch
                    rgb={rgb()}
                    label={colorLabel(rgb())}
                    selected={rgb() === color()}
                    onPress={felt(() => use({color: rgb()}))}
                  />
                )}
              </Each>
            </View>
          </If>
          <If when={colorAsked[i]()}>
            <SubtitleColorDialog
              color={color()}
              onDone={chosen => {
                colorAsked[i].set(false);
                if (chosen !== undefined && chosen !== color()) {
                  tick();
                  use({color: chosen});
                }
              }}
            />
          </If>
        </>
      ),
    },
    {
      title: tr('Opacity'),
      words,
      row: () => {
        const slide = (): Slide => ({
          label: `${words} · ${tr('Opacity')}`,
          value: Math.round(opacity() * 100),
          min: 10,
          max: 100,
          step: 5,
          suffix: '%',
          onChange: v => use({opacity: v / 100}),
          onPreview: v => use({opacity: v / 100}, true),
        });
        return inline ? (
          <InlineSlide title={tr('Opacity')} slide={slide()} />
        ) : (
          <SettingRow
            icon="drop"
            title={tr('Opacity')}
            subtitle={`${Math.round(opacity() * 100)}%`}
            slide={slide()}
          />
        );
      },
    },
  ];
}

/** The style both subtitles share, and the way back to the defaults; a
 * change applies to a playing video at once. */
export function subtitleStyleEntries(inline = false): Entry[] {
  const look = subtitleLook;
  return [
    {
      title: tr('Subtitle position'),
      row: () => {
        const slide = (): Slide => ({
          value: look().position,
          min: 0,
          max: 100,
          step: 1,
          suffix: '%',
          onChange: v => useSubtitleLook({position: v}),
          onPreview: v => useSubtitleLook({position: v}, true),
        });
        return inline ? (
          <InlineSlide title={tr('Subtitle position')} slide={slide()} />
        ) : (
          <SettingRow
            icon="alignBottom"
            title={tr('Subtitle position')}
            subtitle={tr(
              'Current: {0}% (100 is the bottom of the frame)',
              look().position,
            )}
            slide={slide()}
          />
        );
      },
    },
    {
      title: tr('Outline thickness'),
      row: () => {
        const slide = (): Slide => ({
          value: look().border,
          min: 0,
          max: 8,
          step: 0.5,
          digits: 1,
          onChange: v => useSubtitleLook({border: v}),
          onPreview: v => useSubtitleLook({border: v}, true),
        });
        return inline ? (
          <InlineSlide title={tr('Outline thickness')} slide={slide()} />
        ) : (
          <SettingRow
            icon="rectangleDashed"
            title={tr('Outline thickness')}
            subtitle={tr('Current: {0}', look().border.toFixed(1))}
            slide={slide()}
          />
        );
      },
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
          onChange={felt(on => useSubtitleLook({background: on}))}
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
          onChange={felt(on => useSubtitleLook({bold: on}))}
        />
      ),
    },
    {
      title: tr('Restore default style'),
      row: () => (
        <SettingRow
          icon="arrowCounterClockwise"
          title={tr('Restore default style')}
          subtitle={tr(
            'Microsoft YaHei, a white first subtitle and a smaller light gold second one',
          )}
          onPress={felt(restoreSubtitleStyle)}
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
/** When subtitles show and in which language, as the rows that open them
 * say it. */
export function subtitleChoice(): string {
  const tag = subtitleLanguage();
  const name = subtitleOriginal()
    ? tr("Video's own language")
    : tag === 'interface'
      ? tr('Interface language ({0})', languageName(language()))
      : languageName(tag);
  return `${modeTitle(subtitleMode())} · ${name}`;
}

/** What the row that opens the subtitle page says now. */
const subtitleSummary = () =>
  `${subtitleChoice()} · ${subtitleLook().scale.toFixed(1)}×`;

const languageName = (tag: string) =>
  Languages.names(language(), [tag])[0] || tag;

/** A page inside a group that may have hundreds of rows, in a list which
 * builds only the ones on screen. */
function longPage(sub: SettingsSub, group?: string): JSX.Element | undefined {
  switch (sub) {
    case 'font':
      return <FontPage />;
    case 'blocked':
      return <LongRows entries={blockedEntries()} />;
    case 'group':
    case 'mediaGroup':
      return <BlockGroupPage media={sub === 'mediaGroup'} id={group ?? ''} />;
    default:
      return undefined;
  }
}

/** The rows of a page inside a group, but for a [longPage]. */
function subEntries(sub: SettingsSub): Entry[] {
  switch (sub) {
    case 'translation':
      return translationEntries();
    case 'sponsorblock':
      return sponsorEntries();
    case 'subtitles':
      return subtitleEntries();
    case 'speed':
      return speedEntries();
    case 'color':
      return colorEntries();
    case 'picture':
      return adjustmentEntries();
    case 'groups':
      return blockListEntries(false);
    case 'media':
      return blockListEntries(true);
    case 'piped':
      return relayEntries('piped');
    case 'invidious':
      return relayEntries('invidious');
    case 'components':
      return componentEntries();
    case 'servers':
      return serverEntries();
    default:
      return [];
  }
}

/** "Subtitle settings" (`openSubtitleSettings`). */
function subtitleEntries(): Entry[] {
  // Each style's four rows, then the general ones.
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
    {title: '', row: () => <SubtitlePreview />},
    headerEntry(tr('First subtitle style')),
    ...subtitleFaceEntries(false),
    headerEntry(tr('Second subtitle style')),
    ...subtitleFaceEntries(true),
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
    ...style,
    tipEntry(() =>
      tr(
        'Subtitles are fetched by yt-dlp; auto-generated subtitles are used when no manual ones exist. Language and enable settings take effect from the next video; styles apply immediately.',
      ),
    ),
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
        <PlainTick
          title={tr(category.name)}
          subtitle={tr(category.detail)}
          checked={sponsorCategories().includes(category.id)}
          disabled={off()}
          onChange={on => useSponsorCategory(category.id, on)}
        />
      ),
    })),
    tipEntry(() =>
      tr(
        'Segment data comes from the SponsorBlock community (sponsor.ajay.app). Lookups send only the first 4 characters of the video ID hash, never your account or watch history.',
      ),
    ),
  ];
}

/** Ends a card: the rows after it share the next one. */
const GAP: Entry = {title: '', kind: 'gap', row: () => null};

/** The cards of each group, in the Flutter app's split (`settingSections()`
 * in lib/ui/pages/settings_sections.dart): a card's heading ('' for a card
 * without one), then its rows by the English of their titles. No card holds
 * more than eight rows. */
const SECTIONS: Record<string, readonly (readonly string[])[]> = {
  play: [
    [
      '',
      'Speed settings',
      'Autoplay',
      'Playback order',
      'Resume from last position',
      'Remember speed and volume per channel',
      'Remove from Watch later when finished',
    ],
    [
      'Mini player',
      'In-app mini player',
      'Picture in picture when leaving the app',
    ],
    ['Fullscreen', 'Auto fullscreen', 'Exit fullscreen automatically'],
    ['Lights off', 'Lights off while playing', 'Lights-off darkness'],
    [
      'Background playback',
      'Pause when minimized',
      'Audio only when minimized',
      'Keep playing in the background',
    ],
    [
      'Related videos',
      'Show related videos on the video page',
      'Expand video description by default',
    ],
  ],
  quality: [
    [
      'Quality',
      'Default quality',
      'Playback strategy',
      'Playback strategy on battery',
      'HDR videos',
    ],
    ['Video format', 'Disable {0}', 'Current rule', 'AV1 on this device'],
    [
      'Decoding',
      'Enable hardware decoding',
      'Hardware decoding mode',
      'Decode directly to video memory',
      'Decoding status',
      'Match the frame rate',
      'Graphics card',
    ],
    ['Diagnostics', 'Playback test'],
  ],
  sound: [
    [
      'Audio',
      'Default audio quality',
      'Dubbed audio',
      'Audio output device',
      'Mix with other apps',
    ],
    [
      'Volume',
      'Player volume',
      'Max volume',
      'Volume normalization',
      'Volume balance',
      'Skip silence',
    ],
  ],
  picture: [
    [
      '',
      'Video scaling algorithm',
      'Picture enhancement',
      'Debanding',
      'Frame interpolation',
    ],
    [
      'Advanced',
      'Video sync',
      'Auto sync',
      'Video and A/V sync adjustments',
      'Custom mpv options',
      'Advanced libmpv options',
    ],
  ],
  learning: [
    ['', 'Learning mode', 'Learning pack'],
    [
      'Subtitles',
      'Pause while the mouse is on a subtitle line',
      'Show pinyin and kana above subtitles',
      'Hard words only',
      'Show new and learning words',
      'Romanization above Korean',
      'Pause after each line',
      'Blur the translation',
    ],
    [
      'Words',
      'Import known words',
      'Voice for reading words',
      'Meanings in',
      'My English level',
      'Find your level in 2 minutes',
      'My level in other languages',
    ],
    ['About', 'Data sources and licenses', 'Activation and privacy'],
  ],
  controls: [
    [
      'Player',
      'Playback controls display time',
      'Most replayed curve',
      'Thin progress line',
    ],
    [
      'Keyboard shortcuts',
      'Enable keyboard controls',
      'Seek duration',
      'Long seek duration',
      'Volume step',
      'Customize shortcuts',
      'Keyboard shortcuts help',
    ],
    [
      'Gestures',
      'Scroll wheel over the video',
      'Mouse and touch on the video',
      'Touch gestures on the video',
      'Swipe up or down outside fullscreen',
      'Right click on the video',
      'Middle click on the video',
    ],
  ],
  account: [
    ['', 'YouTube account'],
    [
      '',
      'Subscribe when following',
      'Sync watch history to YouTube',
      'Show the number of new notifications',
    ],
    ['', 'Scrobble songs to ListenBrainz'],
  ],
  recommend: [
    [
      'For you',
      'Show For you on Home',
      'Source of For you',
      'Auto-refresh For you',
      'Shorts in For You',
      'Vertical videos in For You',
      'Clear Not interested',
    ],
    ['Home', 'Show Continue watching on Home', 'Show Recently watched on Home'],
    [
      'Focus mode',
      'Focus mode: hide the home page',
      'Focus mode: hide related videos',
      'Focus mode: hide comments',
    ],
  ],
  filters: [
    [
      'Channels',
      'Blocked channels',
      'Block controversial religious groups',
      'Block state propaganda media',
      'Update block lists automatically',
    ],
    [
      'Videos',
      'Hide Shorts',
      'Hide AI-generated videos',
      'Title keyword filter',
      'Minimum video length',
      'Hide watched videos',
      'Hide members-only videos',
    ],
  ],
  subscriptions: [
    [
      '',
      'Refresh automatically when opening Subscriptions',
      'Auto-refresh interval',
      'Apply filters to subscription feed too',
      'Refresh subscription feed now',
    ],
    ['Backup', 'Import from file', 'Export subscriptions'],
  ],
  style: [
    [
      '',
      'Language',
      'Skins',
      'App icon',
      'App font',
      'Pure black theme',
      'Compact mode',
      'Low resource mode',
    ],
    ['Warm light', 'Warm light', 'Warm light hours', 'Color temperature'],
    [
      'Videos',
      'Video list style',
      'Minimum video card width',
      'Thumbnail quality',
      'Use dark theme on the video page',
    ],
    ['Animation', 'Page transitions', 'Reduce animations'],
    [
      'Home',
      'Default start page',
      'Navigation bar style',
      'Hide the side rail while watching',
      'Side rail icons only',
      'Show bottom status bar',
    ],
    [
      'Window',
      'Window transparency',
      'Use the system title bar',
      'Hide the title bar',
      'Hide the menu bar',
      'Minimize to tray on close',
      'Minimize to tray',
      'X11 compatibility mode',
    ],
  ],
  network: [
    [
      '',
      'Network proxy',
      'Encrypted DNS',
      'IPv4 only',
      'Ask again with my account when blocked',
    ],
    [
      '',
      'Certificate authorities',
      'Restricted CA trust',
      'Post-quantum encryption',
      'Key exchange by site',
    ],
    [
      'Playback source',
      'Playback source',
      'Fall back to Piped or Invidious when YouTube refuses',
      'Piped servers',
      'Invidious instance',
    ],
    ['Buffering', 'Buffering mode', 'Buffer size', 'Buffer duration'],
    ['Diagnostics', 'Network check'],
  ],
  privacy: [
    [
      '',
      'Incognito mode',
      'Save watch history',
      'Save playback position',
      'Watch statistics',
    ],
    [
      'Clear',
      'Clear watch history',
      'Clear search history',
      'Clear playback progress',
      'Clear local data',
    ],
    ['', 'Connected servers'],
  ],
  storage: [
    [
      'Update',
      'Update Lumtub automatically',
      'Check for component updates automatically',
      'Components & data packs',
    ],
    ['Downloads', 'Download location', 'Simultaneous downloads'],
    ['', 'Cache location', 'Clear cache', 'Data location'],
    ['Backup', 'Export settings', 'Sync across devices'],
    ['', 'Reset all settings'],
  ],
  about: [
    ['', 'Current version', 'Check for updates'],
    [
      'Support Lumtub',
      'Support development',
      'Star it on GitHub',
      'Support reminder',
    ],
    ['', 'Source code', 'Feedback'],
    ['Diagnostics', 'Error log', 'Log level', 'Copy diagnostics'],
    ['', 'Open source licenses'],
  ],
};

/** The rows of the group [id] in its cards (`SECTIONS`), a heading over each
 * card that has one. A card none of whose rows is here is left out; a row no
 * card names comes last, in a card without a heading. One pass over the rows
 * and one over the cards. */
function entries(id: string): Entry[] {
  const rows = groupEntries(id);
  const cards = SECTIONS[id];
  if (!cards) return rows;
  const place = new Map<string, [card: number, at: number]>();
  cards.forEach((card, c) => {
    for (let at = 1; at < card.length; at++) place.set(tr(card[at]), [c, at]);
  });
  const held: {at: number; row: Entry}[][] = cards.map(() => []);
  const rest: Entry[] = [];
  for (const row of rows) {
    const found = place.get(row.key ? tr(row.key) : row.title);
    if (found) held[found[0]].push({at: found[1], row});
    else rest.push(row);
  }
  const ordered: Entry[] = [];
  held.forEach((card, c) => {
    if (card.length === 0) return;
    const heading = cards[c][0];
    ordered.push(heading ? headerEntry(tr(heading)) : GAP);
    card.sort((a, b) => a.at - b.at);
    for (const one of card) ordered.push(one.row);
  });
  if (rest.length > 0) ordered.push(GAP, ...rest);
  return ordered;
}

/** Every row of the group [id], before its cards. */
function groupEntries(id: string): Entry[] {
  switch (id) {
    case 'account':
      return [
        {
          title: tr('YouTube account'),
          words: tr(
            'Browser sign-in, Google sign-in, syncing subscriptions and playlists',
          ),
          kind: 'own',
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
              fill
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
              checked={autoPlay()}
              onChange={on => useSwitch(autoPlay, on)}
            />
          ),
        },
        {
          title: tr('No autoplay on mobile data'),
          words: tr('Autoplay'),
          row: () => (
            <SwitchRow
              icon="network"
              title={tr('No autoplay on mobile data')}
              checked={autoPlayUnmeteredOnly()}
              disabled={!autoPlay()}
              onChange={on => useSwitch(autoPlayUnmeteredOnly, on)}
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
              fill
              title={tr('Resume from last position')}
              subtitle={
                recordProgress()
                  ? undefined
                  : tr('Needs Save playback position in Privacy settings')
              }
              checked={resumePlayback()}
              disabled={!recordProgress()}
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
              slide={{
                value: lightsOffDim(),
                min: 50,
                max: 98,
                step: 1,
                suffix: '%',
                onChange: useLightsOffDim,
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
        ...(platform.os === 'android' && !tv()
          ? [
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
              icon="notepad"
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
              icon="musicNote"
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
              slide={{
                value: defaultVolume(),
                min: 0,
                max: 100,
                step: 5,
                suffix: '%',
                onChange: useDefaultVolume,
              }}
            />
          ),
        },
        {
          title: tr('Max volume'),
          words: tr('Volume boost'),
          row: () => (
            <SettingRow
              icon="megaphone"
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
              slide={{
                value: volumeBalance(),
                min: 0,
                max: 100,
                step: 10,
                suffix: '%',
                onChange: useVolumeBalance,
              }}
            />
          ),
        },
        {
          title: tr('Skip silence'),
          words: tr('Silence skip silent pauses faster'),
          row: () => (
            <SwitchRow
              icon="gauge"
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
                          detail: tr(u.detail),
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
              fill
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
              icon="arrowsLeftRight"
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
                autosync() === 0 ? tr('Off') : autosync(),
              )}
              slide={{
                value: autosync(),
                min: 0,
                max: 30,
                step: 1,
                onChange: v => useTuning({autosync: v}),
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
            <SplitSwitchRow
              icon="airplaneTakeoff"
              title={tr('SponsorBlock')}
              subtitle={
                sponsorBlock()
                  ? tr(
                      'On · Skipping {0} segment types, click to configure',
                      sponsorCategories().length,
                    )
                  : tr('Tap to configure')
              }
              checked={sponsorBlock()}
              onChange={on => useSwitch(sponsorBlock, on)}
              onPress={() =>
                navigate({
                  name: 'settings',
                  category: 'enhance',
                  sub: 'sponsorblock',
                })
              }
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
              subtitle={keyNames(
                tr(
                  "Watch history, searches and progress aren't recorded and For you doesn't learn; it ends when Lumtub closes. Shortcut Ctrl+Shift+N",
                ),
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
              fill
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
              opens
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
              onPress={() =>
                void confirmClear(
                  tr('Clear watch history?'),
                  tr(
                    'Only deletes records on this device. Your YouTube account is not affected.',
                  ),
                  forgetAll,
                  tr('Watch history cleared.'),
                )
              }
            />
          ),
        },
        {
          title: tr('Clear search history'),
          row: () => (
            <SettingRow
              icon="listMagnifyingGlass"
              title={tr('Clear search history')}
              onPress={() =>
                void confirmClear(
                  tr('Clear search history?'),
                  tr('Only deletes search terms saved on this device.'),
                  forgetSearches,
                  tr('Search history cleared.'),
                )
              }
            />
          ),
        },
        {
          title: tr('Clear playback progress'),
          row: () => (
            <SettingRow
              icon="arrowCounterClockwise"
              title={tr('Clear playback progress')}
              subtitle={tr('Start all videos from the beginning')}
              onPress={() =>
                void confirmClear(
                  tr('Clear playback progress?'),
                  tr(
                    '"Continue watching" and the progress bars on cards will also be cleared.',
                  ),
                  forgetAllProgress,
                  tr('Playback progress cleared.'),
                )
              }
            />
          ),
        },
        {
          title: tr('Connected servers'),
          words: tr(
            'privacy servers network connections telemetry third party',
          ),
          row: () => (
            <OpenRow
              icon="network"
              title={tr('Connected servers')}
              subtitle={tr(
                'Which servers Lumtub connects to and what each learns; whatever can be turned off can be turned off here',
              )}
              category="privacy"
              sub="servers"
            />
          ),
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
                if (answer.action !== 'clear') return;
                clearNotInterested();
                say(tr('Cleared "Not interested" history'));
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
              subtitle={tr(
                'The watch page neither shows nor loads related videos; the queue plays as usual. The same switch as “Show related videos” under Other settings',
              )}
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
              disabled={!keyboardControls()}
              title={tr('Seek duration')}
              subtitle={tr(
                '{0}: {1} s',
                keysShown('seekBack', 'seekForward'),
                seekSeconds(),
              )}
              slide={{
                value: seekSeconds(),
                min: 1,
                max: 30,
                step: 1,
                suffix: tr(' s'),
                onChange: useSeekSeconds,
              }}
            />
          ),
        },
        {
          title: tr('Long seek duration'),
          row: () => (
            <SettingRow
              icon="caretDoubleRight"
              disabled={!keyboardControls()}
              title={tr('Long seek duration')}
              subtitle={tr(
                '{0}: {1} s',
                keysShown('longSeekBack', 'longSeekForward'),
                longSeekSeconds(),
              )}
              slide={{
                value: longSeekSeconds(),
                min: 5,
                max: 120,
                step: 5,
                suffix: tr(' s'),
                onChange: useLongSeekSeconds,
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
              subtitle={tr(
                '{0} and scroll wheel: {1}% per step',
                keysShown('volumeUp', 'volumeDown'),
                volumeStep(),
              )}
              slide={{
                value: volumeStep(),
                min: 1,
                max: 20,
                step: 1,
                suffix: '%',
                onChange: useVolumeStep,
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
                      onPress={showGestureHelp}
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
                      onPress={showMouseHelp}
                    />
                  ),
                },
              ]),
        {
          title: tr('Customize shortcuts'),
          words: tr('Keyboard shortcuts'),
          row: () => <ShortcutsRow />,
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
              onPress={() => shortcutHelpOpen.set(true)}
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
              fill
              title={tr('Blocked channels')}
              subtitle={blockedSummary()}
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
          row: () => <BlockListRow media={false} />,
        },
        {
          title: tr('Block state propaganda media'),
          words: tr('CGTN CCTV RT government propaganda state media'),
          row: () => <BlockListRow media={true} />,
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
          row: () => <KeywordRow />,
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
              disabled={feedLoading()}
              onPress={() => void refreshFeed()}
            />
          ),
        },
        // Nothing a remote cannot finish: a TV has no file picker to
        // import from or export to (docs/TV.md, pages).
        ...(tv()
          ? []
          : [
              {
                title: tr('Import from file'),
                row: () => (
                  <SettingRow
                    icon="downloadSimple"
                    title={tr('Import from file')}
                    subtitle={tr(
                      'Import subscriptions from a NewPipe, FreeTube or Google Takeout file; nothing is uploaded',
                    )}
                    onPress={() =>
                      void importFollows().then(said => {
                        if (said) say(said);
                      })
                    }
                  />
                ),
              },
              {
                title: tr('Export subscriptions'),
                words: tr('Backup'),
                row: () => (
                  <SettingRow
                    icon="fileArrowUp"
                    title={tr('Export subscriptions')}
                    subtitle={tr(
                      'Saves your followed channels as a NewPipe file, which NewPipe, FreeTube and Lumtub can import. Exporting settings also includes them',
                    )}
                    onPress={() => void exportFollows().then(say)}
                  />
                ),
              },
            ]),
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
          row: () => (
            <OpenRow
              icon="puzzlePiece"
              title={tr('Components & data packs')}
              subtitle={componentSummary()}
              category="storage"
              sub="components"
            />
          ),
        },
        {
          title: tr('Cache location'),
          words: tr('Cache folder'),
          row: () => <CacheLocationRow />,
        },
        {
          title: tr('Clear cache'),
          words: tr('Cache usage'),
          row: () => <ClearCacheRow />,
        },
        {
          title: tr('Download location'),
          words: tr('downloads save location folder'),
          row: () => <DownloadLocationRow />,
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
          row: () => (
            <SettingRow
              icon="fileArrowUp"
              title={tr('Export settings')}
              subtitle={tr(
                'Saves one backup file with your settings, subscriptions, favorites, Watch later, playlists and everything you learnt (vocabulary book with its pictures and sounds, reviews, known words, AI explanations), without accounts, watch history or local paths',
              )}
              onPress={() => void exportBackup().then(say)}
            />
          ),
        },
        {
          title: tr('Import settings'),
          words: tr('Restore'),
          row: () => (
            <SettingRow
              icon="downloadSimple"
              title={tr('Import settings')}
              subtitle={tr(
                'Restore from a backup file; it is merged with what is here, so nothing on this device is lost',
              )}
              onPress={() =>
                void importBackup().then(said => {
                  if (said) say(said);
                })
              }
            />
          ),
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
          row: () => <VersionCard />,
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
              leading={<Icon name="heart" fill size={24} color={HEART} />}
              title={tr('Support development')}
              subtitle={tr('Sponsor Lumtub on GitHub Sponsors or with crypto')}
              opens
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
              leading={<Icon name="star" size={24} color={STAR} />}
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
              title={tr('GitHub repository')}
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
              opens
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
                    if (level) useLogLevel(level);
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
              onPress={() =>
                void Clipboard.writeText(diagnostics()).then(() =>
                  say(tr('Diagnostics copied')),
                )
              }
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
              opens
              onPress={() => navigate({name: 'licenses'})}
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
                onChange: v => {
                  warnOfQuality(Number(v), true);
                  useDefaultQuality(Number(v));
                },
              }}
            />
          ),
        },
        ...(touchFirst
          ? [
              {
                title: tr('Quality on mobile data'),
                words: tr('Quality resolution'),
                row: () => (
                  <SettingRow
                    icon="deviceMobile"
                    title={tr('Quality on mobile data')}
                    subtitle={
                      meteredQuality() === 0
                        ? tr('Same as on Wi-Fi')
                        : tr('Current: {0}', qualityLabel(meteredQuality()))
                    }
                    pick={{
                      items: QUALITY_HEIGHTS.map(h => ({
                        value: String(h),
                        title:
                          h === 0 ? tr('Same as on Wi-Fi') : qualityLabel(h),
                      })),
                      value: String(meteredQuality()),
                      onChange: v => useMeteredQuality(Number(v)),
                    }}
                  />
                ),
              },
            ]
          : []),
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
                    detail: tr(s.detail),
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
                          detail: tr(b.detail),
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
          key: 'Disable {0}',
          words: tr('video format disable video codecs'),
          row: () => (
            <SwitchRow
              icon="prohibit"
              title={tr('Disable {0}', codec.name)}
              subtitle={
                needed(codec.id)
                  ? tr(H264_NEEDED)
                  : i === 0
                    ? tr(
                        'Once disabled, no playback strategy picks that codec.',
                      )
                    : undefined
              }
              disabled={needed(codec.id)}
              checked={formatStatus().disabled.includes(codec.id)}
              onChange={on => toggleCodec(codec.id, on)}
            />
          ),
        })),
        {
          title: tr('Current rule'),
          words: tr('Video format'),
          row: () => (
            <FactRow icon="checkSquare" text={formatRule(formatStatus())} />
          ),
        },
        {
          title: tr('AV1 on this device'),
          words: tr('AV1 hardware decoding'),
          row: () => (
            <FactRow
              icon="cpu"
              title={tr('AV1 on this device')}
              text={av1Note(formatStatus())}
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
                    detail: tr(h.detail),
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
          row: () => <DecoderOrderRow />,
        },
        {
          title: tr('Decode directly to video memory'),
          words: 'vd-lavc-dr direct rendering',
          row: () => (
            <SettingRow
              icon="cpu"
              fill
              title={tr('Decode directly to video memory (vd-lavc-dr)')}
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
              fill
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
          row: () => <RelayRow kind="piped" />,
        },
        {
          title: tr('Invidious instance'),
          words: tr('Invidious instance speed test list update instance'),
          row: () => <RelayRow kind="invidious" />,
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
              icon="hardDrive"
              title={tr('Buffer size')}
              subtitle={tr(
                'Current: {0} MB, memory limit for read-ahead',
                cacheMemoryMb(),
              )}
              slide={{
                value: cacheMemoryMb(),
                min: 16,
                max: 512,
                step: 16,
                suffix: ' MB',
                onChange: v => usePlaybackMore({cacheMemoryMb: v}),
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
              slide={{
                value: cacheSeconds(),
                min: 1,
                max: 300,
                step: 1,
                suffix: tr(' s'),
                onChange: v => usePlaybackMore({cacheSeconds: v}),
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
          words: `${tr('skin theme y2k retro aero chrome pixel classic window frame title bar menu bar')} ${tr('color scheme theme rice paper candlelight ink bamboo rime pine soot night voyage dusk hills falling petals sandstone high contrast')} ${tr('Custom color')} ${tr('theme color palette dynamic color')} ${tr('Theme mode')} ${tr('dark light sunrise sunset schedule night')}`,
          row: () => (
            <SettingRow
              icon="paintBrush"
              title={tr('Skins')}
              subtitle={tr(
                'Current: {0}',
                skin() === LEGACY_SKIN
                  ? tr('Legacy')
                  : tr(Skins.name(skin(), language())),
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
                  <SplitSwitchRow
                    icon="browsers"
                    title={glassTitle()}
                    subtitle={tr(
                      'Glass like Windows 7 under any skin; how clear, where and blur are on the Skins page',
                    )}
                    checked={glassOn()}
                    onChange={on => useGlass({on})}
                    onPress={() => navigate({name: 'skins'})}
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
        ...(!windowFrame ||
        systemTitleBar() ||
        token('menubar-height') === 0 ||
        !drawsMenuBar()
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
              // The legacy look has no menu bar to hide.
            ].slice(0, skin() === LEGACY_SKIN ? 1 : 2)),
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
                      'Current: {0}. {1}',
                      tr(APP_ICONS.find(i => i.id === appIcon())!.name),
                      appIconNote(),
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
        ...warmEntries(),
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
              slide={{
                value: minCardWidth(),
                min: 180,
                max: 420,
                step: 10,
                suffix: tr(' px'),
                onChange: useCardWidth,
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

/** Clear local data (`_ClearDataDialog`): what to remove, the kinds that
 * leave no settings to redo chosen to start with. */
/** mpv's hardware decoders, several of them tried in the order they were
 * ticked (`OrderedMultiSelectDialog`). */
function DecoderOrderRow() {
  const open = signal(false);
  const chosen = signal<string[]>([]);
  // Only this graphics card's decoders; a chosen one of another maker's is
  // dropped when the list is saved.
  const offered = () => {
    const names = Playback.decoders();
    return DECODERS.filter(d => d.id !== 'no' && names.includes(d.id));
  };
  const show = () => {
    const names = offered().map(d => d.id);
    chosen.set(
      hwdec()
        .split(',')
        .filter(name => names.includes(name)),
    );
    open.set(true);
  };
  const label = (id: string, name: string) => {
    const at = chosen().indexOf(id);
    return at < 0 ? tr(name) : `${at + 1}. ${tr(name)}`;
  };
  return (
    <>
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
        disabled={hwdec() === 'no'}
        onPress={show}
      />
      <Modal
        open={open()}
        title={tr('Hardware decoding mode')}
        onClose={() => open.set(false)}
        actions={
          <>
            <Button
              label={tr('Cancel')}
              variant="ghost"
              onPress={() => dismiss(() => open.set(false))}
            />
            <Button
              label={tr('OK')}
              disabled={chosen().length === 0}
              onPress={() => {
                usePlayback({hwdec: chosen().join(',')});
                open.set(false);
              }}
            />
          </>
        }
      >
        <View>
          <Each of={offered()} key={(d: (typeof DECODERS)[number]) => d.id}>
            {d => (
              <Tick
                checked={chosen().includes(d().id)}
                label={label(d().id, d().name)}
                onChange={on =>
                  chosen.set(
                    on
                      ? [...chosen(), d().id]
                      : chosen().filter(id => id !== d().id),
                  )
                }
              >
                <Text
                  class="text-popover-foreground"
                  style={{fontSize: type.body}}
                >
                  {label(d().id, d().name)}
                </Text>
              </Tick>
            )}
          </Each>
        </View>
      </Modal>
    </>
  );
}

function ClearLocalDataRow() {
  const open = signal(false);
  const chosen = signal<LocalData[]>([]);
  const show = () => {
    chosen.set(['history', 'progress', 'recommendations', 'cache']);
    open.set(true);
  };
  const clear = async () => {
    const kinds = chosen();
    open.set(false);
    say(
      (await clearLocalData(kinds)) || tr('The chosen local data was cleared'),
    );
  };
  return (
    <>
      <SettingRow
        icon="broom"
        title={tr('Clear local data')}
        subtitle={tr(
          'Choose what to remove from this computer; favorites, playlists and followed channels are kept',
        )}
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
              variant="stop"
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

/** Where the cache is; a press moves it (`_changeCacheLocation`). Phones have
 * no folder to pick. */
function CacheLocationRow() {
  const folder = signal(LocalFiles.cacheRoot());
  const move = async () => {
    const said = await changeCacheLocation();
    if (!said) return;
    folder.set(LocalFiles.cacheRoot());
    say(said);
  };
  return (
    <SettingRow
      icon="folder"
      title={tr('Cache location')}
      subtitle={folder()}
      onPress={touchFirst ? undefined : () => void move()}
    />
  );
}

/** Where downloads go; a press changes it (`_downloadLocationTap`). */
function DownloadLocationRow() {
  const place = signal(Downloads.location());
  const change = async () => {
    if (await Downloads.changeDirectory()) place.set(Downloads.location());
  };
  return (
    <SettingRow
      icon="arrowCircleDown"
      title={tr('Download location')}
      subtitle={trMessage(place().text)}
      onPress={place().canChange ? () => void change() : undefined}
    />
  );
}

/** Clear cache, with what the cache holds now. */
function ClearCacheRow() {
  const usage = signal('');
  const measure = () => void cacheUsage().then(u => usage.set(u));
  measure();
  return (
    <SettingRow
      icon="broom"
      title={tr('Clear cache')}
      subtitle={tr(
        'Using {0}. Only thumbnails and temporary files created by Lumtub are cleared',
        usage(),
      )}
      onPress={() =>
        void clearCache().then(said => {
          say(said);
          measure();
        })
      }
    />
  );
}

/** The star's own colour in About. */
const STAR = '#e3b341';

/** The app's mark, its name and what it is, and its version, which a press
 * copies. */
function VersionCard() {
  const version = appVersion();
  return (
    <View style={{paddingVertical: space.lg}}>
      <View style={{alignItems: 'center', paddingBottom: space.sm}}>
        <Icon name="monitorPlay" fill size={72} tone="primary" />
        <Text
          class="text-foreground"
          style={{
            fontSize: type.title,
            lineHeight: 32,
            fontWeight: '600',
            marginTop: space.xs,
          }}
        >
          Lumtub
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, lineHeight: 20, textAlign: 'center'}}
        >
          {tr('A third-party YouTube client built with NSH and mpv')}
        </Text>
      </View>
      <PlainRow
        leading={<Icon name="gitCommit" size={24} tone="muted-foreground" />}
        title={tr('Current version')}
        onPress={() =>
          void Clipboard.writeText(version).then(() =>
            say(tr('Version number copied')),
          )
        }
      >
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, lineHeight: 20}}
        >
          {version}
        </Text>
      </PlainRow>
    </View>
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
  if (answer.action !== 'reset') return;
  await resetSettings();
  say(tr('Default settings restored.'));
}

async function confirmClear(
  title: string,
  description: string,
  clear: () => void,
  done: string,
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
  if (answer.action !== 'clear') return;
  clear();
  say(done);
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

/** The interface's languages, and the one kept when it is none of them
 * (an older settings file's `zh-CN`), so that the list shows it chosen. */
const withStored = (kept: string, special: string[]): string[] => {
  const tags: string[] = languages().map(l => l.tag);
  return special.includes(kept) || tags.includes(kept) ? tags : [...tags, kept];
};

/** The language subtitles turn on in: the interface language's, or one
 * of the languages the interface has, named in the interface language. */
function SubtitleLanguageRow() {
  const items = () => {
    const tags = withStored(subtitleLanguage(), ['interface']);
    const names = Languages.names(language(), tags);
    const own = names[tags.indexOf(language())] || language();
    return [
      {value: 'original', title: tr("Video's own language")},
      {value: 'interface', title: tr('Interface language ({0})', own)},
      ...tags.map((tag, i) => ({value: tag, title: names[i] || tag})),
    ];
  };
  const value = () => (subtitleOriginal() ? 'original' : subtitleLanguage());
  return (
    <SettingRow
      icon="translate"
      title={tr('First subtitle language')}
      pick={{
        items: items(),
        value: value(),
        onChange: useSubtitleLanguage,
      }}
    />
  );
}

/** The keys set for actions [a] and [b], for a row's text (`_keysOf`). */
const keysShown = (a: string, b: string): string =>
  [a, b]
    .map(action =>
      keysOf(action)
        .map(k => keymap.label(k))
        .join(', '),
    )
    .filter(keys => keys)
    .join(' / ');

/** The second subtitle's language (lib/ui/pages/settings_subpages.dart
 * `openSubtitleSettings`): never, the interface's, the language spoken,
 * or one of the interface's languages. */
function SecondLanguageRow() {
  const items = () => {
    const tags = withStored(secondLanguage(), ['', 'interface', 'original']);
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
  return (
    <SettingRow
      icon="closedCaptioning"
      title={tr('Second subtitle language')}
      disabled={subtitleMode() === 'off'}
      pick={{
        items: items(),
        value: value(),
        onChange: v => useSecondLanguage(v === 'never' ? '' : v),
      }}
    />
  );
}

/** The proxy: follow the system, none, or an address typed in a dialog
 * (`_editProxy`), checked by the Rust side as it is typed. */
function ProxyRow() {
  const asking = signal(false);
  const inUse = resource(
    () => `${proxyMode()} ${proxyAddress()}`,
    () => Network.proxyInUse(),
  );
  const now = () => {
    const url = inUse();
    return tr(
      '{0}. {1}',
      proxyModes().find(m => m.value === proxyMode())?.title ?? '',
      url
        ? tr('Currently using {0}{1}', url, '')
        : tr('Currently connecting directly'),
    );
  };
  const willUse = (text: string) => {
    const address = Network.proxyAddress(text);
    if (!address) return '';
    const note = address.startsWith('http://')
      ? ''
      : tr(
          ". Video streams only support HTTP proxies, so they'll connect directly",
        );
    return tr('Will use {0}{1}', address, note);
  };
  return (
    <>
      <SettingRow
        icon="lockKey"
        title={tr('Network proxy')}
        subtitle={now()}
        pick={{
          items: proxyModes(),
          value: proxyMode(),
          onChange: mode =>
            mode === 'manual' ? asking.set(true) : useProxy(mode as ProxyMode),
        }}
      />
      <If when={asking()}>
        <Prompt
          title={tr('Proxy address')}
          label={tr('Proxy address')}
          hint={tr('e.g. 127.0.0.1:7890 or socks5://127.0.0.1:7891')}
          confirm={tr('Save')}
          initial={proxyAddress()}
          help={willUse}
          error={text =>
            Network.proxyAddress(text)
              ? ''
              : tr(
                  'Enter host:port, optionally prefixed with http:// or socks5://',
                )
          }
          onDone={text => {
            asking.set(false);
            if (text !== undefined) useProxy('manual', text);
          }}
        />
      </If>
    </>
  );
}

/** How [choice] of `--vd-lavc-dr` is named (`directRendering`). */
const directLabel = (choice: DirectRendering) =>
  choice === 'auto' ? tr('auto (default)') : choice;

/** Marks a custom choice in a picker of presets. */
const CUSTOM = '\u0000custom';

/** Volume normalization: a preset, or the person's own audio filter, typed
 * in a dialog (`_pickAudioFilter`). */
function NormalizationRow() {
  const asking = signal(false);
  const own = () =>
    customAudioFilter() ? tr('Custom: {0}', customAudioFilter()) : tr('Custom');
  const items = () => [
    ...NORMALIZATIONS.map((f, i) => ({
      value: f as string,
      title: normalizationNames()[i],
    })),
    {value: CUSTOM, title: own()},
  ];
  const now = () => (customAudioFilter() ? CUSTOM : normalization());
  return (
    <>
      <SettingRow
        icon="equalizer"
        title={tr('Volume normalization')}
        subtitle={tr(
          'Current: {0}',
          items().find(item => item.value === now())?.title ?? '',
        )}
        pick={{
          items: items(),
          value: now(),
          again: CUSTOM,
          onChange: value =>
            value === CUSTOM
              ? asking.set(true)
              : usePlayback({normalization: value}),
        }}
      />
      <If when={asking()}>
        <Prompt
          title={tr('Custom audio filter')}
          label={tr('Custom audio filter')}
          hint={tr('e.g. loudnorm=I=-14:LRA=7:TP=-2')}
          confirm={tr('Save')}
          initial={customAudioFilter()}
          code
          error={text =>
            PlayerTuning.filterUsable(text) ? '' : tr('Invalid option value')
          }
          onDone={text => {
            asking.set(false);
            if (text !== undefined && PlayerTuning.filterUsable(text))
              useTuning({customAudioFilter: text});
          }}
        />
      </If>
    </>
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
/** One adjustment of [slide]: its name, a slider that shows it on a playing
 * video while it moves, the value and the way back to none. A TV lists the
 * values instead. */
function AdjustmentRow(props: {title: string; slide: Slide}) {
  const text = () => `${props.slide.value}${props.slide.suffix ?? ''}`;
  return (
    <If
      when={!tv()}
      else={
        <SettingRow
          icon="slidersHorizontal"
          title={props.title}
          slide={props.slide}
        />
      }
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          paddingStart: space.lg,
          paddingEnd: space.sm,
          paddingVertical: space.xs,
        }}
      >
        <Text
          class="text-foreground"
          style={{width: 72, fontSize: type.body, lineHeight: 20}}
        >
          {props.title}
        </Text>
        <ValueSlider
          label={props.title}
          value={props.slide.value}
          min={props.slide.min}
          max={props.slide.max}
          step={props.slide.step}
          onChange={v =>
            (props.slide.onPreview ?? props.slide.onChange)(Math.round(v))
          }
          onChangeEnd={v => props.slide.onChange(Math.round(v))}
        />
        <Text
          class="text-foreground"
          style={{width: 64, fontSize: type.body, textAlign: 'end'}}
        >
          {text()}
        </Text>
        <Button
          label={tr('Reset')}
          accessibilityLabel={`${tr('Reset')} · ${props.title}`}
          iconOnly
          variant="ghost"
          icon="arrowCounterClockwise"
          iconSize={20}
          disabled={props.slide.value === 0}
          onPress={() => props.slide.onChange(0)}
        />
      </View>
    </If>
  );
}

/** Brightness, contrast, saturation, gamma, hue and the audio delay
 * (`_PicturePage`); a playing video takes each at once. */
const adjustmentEntries = (): Entry[] => [
  headerEntry(tr('Video')),
  ...pictureNames().map((title, index) => ({
    title,
    row: () => (
      <AdjustmentRow
        title={title}
        slide={{
          value: picture()[index],
          min: -PICTURE_LIMITS[index],
          max: PICTURE_LIMITS[index],
          step: 1,
          onChange: value => useAdjustment({index, value}),
          onPreview: value => useAdjustment({index, value}, true),
        }}
      />
    ),
  })),
  headerEntry(tr('A/V sync')),
  {
    title: tr('Audio delay'),
    row: () => (
      <AdjustmentRow
        title={tr('Audio delay')}
        slide={{
          value: audioDelayMs(),
          min: -2000,
          max: 2000,
          step: 10,
          suffix: ' ms',
          onChange: v => useAdjustment({audioDelayMs: v}),
          onPreview: v => useAdjustment({audioDelayMs: v}, true),
        }}
      />
    ),
  },
  tipEntry(() =>
    tr(
      'Previews live on the playing video while dragging. Positive audio delay plays sound later; negative plays it earlier. These values apply to all subsequent videos.',
    ),
  ),
];

/** Why a custom line was left out, as the Flutter app says it. */
const problemText = (problem: string): string =>
  ({
    profile: tr("Profiles aren't supported"),
    name: tr('Invalid option name'),
    blocked: tr("Lumtub doesn't allow setting this option"),
  })[problem] ?? tr('Invalid option value');

/** The person's own libmpv options in mpv.conf form, typed in a dialog that
 * says which lines cannot be used and why (`_editMpvConf`). */
function MpvConfRow() {
  const asking = signal(false);
  const summary = () => {
    const {options, rejected} = confCheck();
    if (options === 0)
      return tr('Use mpv.conf format, e.g. demuxer-readahead-secs=20');
    return tr(
      '{0} options set{1}',
      options,
      rejected.length === 0
        ? ''
        : tr(", {0} lines couldn't be used", rejected.length),
    );
  };
  return (
    <>
      <SettingRow
        icon="code"
        title={tr('Custom mpv options')}
        subtitle={summary()}
        onPress={() => asking.set(true)}
      />
      <If when={asking()}>
        <Prompt
          title={tr('Custom mpv options')}
          label={tr('Custom mpv options')}
          hint={tr(
            '# One per line, same as mpv.conf\ndemuxer-readahead-secs=20\nhwdec-codecs = h264,vc1,hevc,vp8,vp9,av1,prores,ffv1\nvd-lavc-dr = auto',
          )}
          confirm={tr('Save')}
          initial={mpvConf()}
          lines={8}
          code
          help={text =>
            tr(
              '{0} options available, applied after other settings. Some take effect on the next video or after restart.',
              PlayerTuning.checkConf(text).options,
            )
          }
          error={text =>
            PlayerTuning.checkConf(text)
              .rejected.map(r =>
                tr("Won't apply: {0} ({1})", r.line, problemText(r.problem)),
              )
              .join('\n')
          }
          onDone={text => {
            asking.set(false);
            if (text !== undefined) useTuning({mpvConf: text});
          }}
        />
      </If>
    </>
  );
}

/** The levels of the CA trust limit with their names (`CaRestrict`). */
const restrictLevels = (): {value: string; title: string}[] => [
  {value: 'off', title: tr('Off (default)')},
  {value: 'core', title: tr('Core: {0} countries and regions', 25)},
  {value: 'extended', title: tr('Extended: {0} countries and regions', 63)},
  {value: 'all', title: tr('Extended and under review: {0}', 71)},
  {value: 'custom', title: tr('My own list')},
];

/** The CA trust limit: a level, or the person's own list of countries, typed
 * in a dialog. */
function RestrictRow() {
  const asking = signal(false);
  const now = () => {
    const name =
      restrictLevels().find(l => l.value === caRestrict())?.title ?? '';
    return restrictedCountries().length === 0
      ? name
      : `${name} (${restrictedCountries().join(' ')})`;
  };
  return (
    <>
      <SettingRow
        icon="shield"
        title={tr('Restricted CA trust')}
        subtitle={tr(
          "Now: {0}. Refuses any site whose verified certificate chain holds a certificate authority of these jurisdictions, cross-signed ones included, for example a state that could order a forged certificate. Grouped by censorship and known HTTPS interception, not by any authority's own record; sites certified there will not open. Applies to every list, System too",
          now(),
        )}
        pick={{
          items: restrictLevels(),
          value: caRestrict(),
          again: 'custom',
          onChange: level =>
            level === 'custom' ? asking.set(true) : useRestrict(level),
        }}
      />
      <If when={asking()}>
        <Prompt
          title={tr('My own list')}
          label={tr('My own list')}
          hint={tr('Country codes, such as CN HK RU')}
          confirm={tr('Save')}
          initial={
            caRestrictCustom() ||
            'CN HK MO KP MM VN AF KZ TM TJ UZ RU BY AZ IR SA AE SY EG LY SD ER GQ CU VE'
          }
          onDone={text => {
            asking.set(false);
            if (text !== undefined) useRestrict('custom', text);
          }}
        />
      </If>
    </>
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
      icon="speakerHifi"
      title={tr('Audio output device')}
      subtitle={tr('Current: {0}', describe(audioDevice()))}
      pick={{items: items(), value: audioDevice(), onChange: useAudioDevice}}
    />
  );
}

function FontRow() {
  return (
    <OpenRow
      icon="textbox"
      title={tr('App font')}
      subtitle={tr(
        '{0} · font size {1}%',
        offeredFonts().find(f => f.value === font())?.title ??
          (font() === 'auto' || !font() ? tr('System default') : font()),
        Math.round(textScale() * 100),
      )}
      category="style"
      sub="font"
    />
  );
}
