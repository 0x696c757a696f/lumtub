// Lumtub on NSH, a test shell (never merged into the Flutter app): the
// Flutter app's pages in TSX over Lumtub's Rust core (`lumtub-native`).
// Pages compose the ui layer (`src/ui`); colours come from the skins.

import './src/fonts';
import {
  cleanup,
  computed,
  effect,
  keymap,
  lifecycle,
  mount,
  platform,
  safeArea,
  signal,
  token,
  untracked,
  View,
} from 'nsh';
import {Application, currentWindow} from 'nsh/desktop';
import {BackHandler} from 'nsh/mobile';
import {
  AiFilter,
  Bench,
  Diagnostics,
  FlutterImport,
  Formats,
  GraphicsCard,
  LocalFiles,
  Logs,
  Phone,
  Playback,
  Scrobble,
  Subtitles,
} from 'lumtub-native';
import {layPageArea, railed, windowWidth} from './src/app/stage';
import {forcedDark, startAppearance} from './src/app/appearance';
import {useTray} from './src/app/tray';
import {startAppIcon} from './src/app/app-icon';
import {history, lookAtStreams, startHistory} from './src/app/history';
import {
  aiFilter,
  audioDescription,
  dubLanguage,
  learningMode,
  logLevel,
  preferencesRead,
  miniPlayer,
  startPreferences,
  subtitlesByService,
} from './src/app/preferences';
import {isPhone, touchFirst, watchesLikePhone} from './src/app/form';
import {language, startLanguage} from './src/app/l10n';
import {
  back,
  framedLayout,
  navigate,
  overWatch,
  page,
  playerLayout,
  playing,
  type Page,
} from './src/app/nav';
import {LineExplanationHost} from './src/features/line-explanation';
import {SavedWordDialog} from './src/features/saved-word';
import {NoteHost} from './src/features/video-notes';
import {WordCardHost} from './src/features/word-card';
import {ShortcutHelp, shortcutHelpOpen} from './src/features/shortcut-help';
import {bare} from './src/app/page-motion';
import {refreshPage, scrollPage} from './src/app/page-scroll';
import {GalleryPage} from './src/features/gallery';
import {heroReasons, HomePage} from './src/features/home';
import {SearchResults} from './src/features/search';
import {NotificationsDialog} from './src/features/notifications';
import {MINI_BAR, WatchPage, type WatchTarget} from './src/features/watch';
import {BottomBar, LibraryTabs, Rail} from './src/shell/Rail';
import {EdgeSwipe} from './src/shell/EdgeSwipe';
import {wheelBack} from './src/app/wheel-back';
import {PageStack} from './src/shell/PageStack';
import {SaidSnack} from './src/shell/SaidSnack';
import {StatusBar} from './src/shell/StatusBar';
import {PeekingBar} from './src/shell/PeekingBar';
import {TopBar} from './src/shell/TopBar';
import {
  barsHeight,
  menuBarKeys,
  ownTitle,
  pressedAt,
  ResizeEdges,
  WindowBars,
} from './src/shell/WindowBars';
import {HistoryPage} from './src/features/history';
import {SettingsPage} from './src/features/settings';
import {SkinsPage} from './src/features/skins';
import {LearningHome} from './src/features/learning-home';
import {LevelTestPage} from './src/features/level-test';
import {LevelVideosPage} from './src/features/level-videos';
import {LearningDialogHost} from './src/features/learning-buy';
import {ReviewPage} from './src/features/review';
import {VocabularyPage} from './src/features/vocabulary';
import {CollectionsPage} from './src/features/wander-collections';
import {PoolPage} from './src/features/wander-pool';
import {WatchStatsPage} from './src/features/watch-stats';
import {LicensesPage} from './src/features/licenses';
import {LogsPage} from './src/features/logs';
import {SupportPage} from './src/features/support';
import {ChannelView, SubscriptionsPage} from './src/features/channel';
import {startFilters} from './src/app/filters';
import {follows, startFollows} from './src/app/follows';
import {startAccount} from './src/app/account';
import {startGroups} from './src/app/groups';
import {startBatteryNote} from './src/app/battery-note';
import {settingUp, startComponents} from './src/app/components';
import {ComponentSetup} from './src/features/component-setup';
import {appVersion, startUpdates} from './src/app/updates';
import {watchDownloads} from './src/app/download-toast';
import {UpdateNotice} from './src/features/update-settings';
import {startPlaylists} from './src/app/playlists';
import {sleepLearning} from './src/app/learning';
import {startSync} from './src/app/sync';
import {startNotInterested} from './src/app/not-interested';
import {keepForYou, startForYou} from './src/app/for-you';
import {startSearches} from './src/app/searches';
import {startSupportReminder} from './src/app/support-reminder';
import {startProgress} from './src/app/progress';
import {startChannelPlayback} from './src/app/channel-playback';
import {startChannelSorts} from './src/app/channel-sorts';
import {startExploreFilters} from './src/app/explore-filters';
import {startExploreZones} from './src/app/explore-zones';
import {
  darkWatchPage,
  lowResource,
  showStatusBar,
  startLooks,
  watchHidesRail,
} from './src/app/looks';
import {glassAlpha, glassWhole, pageAt, startGlass} from './src/app/glass';
import {
  AddToPlaylistHost,
  PlaylistsPage,
  PlaylistView,
  YouTubePlaylistView,
} from './src/features/playlists';
import {DownloadsPage} from './src/features/downloads';
import {CastDialogHost} from './src/features/cast';
import {DownloadDialogHost} from './src/features/download-dialog';
import {SaveToYouTubeDialogs} from './src/features/youtube-actions';
import {ExplorePage} from './src/features/explore';
import {openVideo} from './src/app/queue';
import {openShared} from './src/app/shared-link';
import {notePress} from './src/app/tap-origin';
import {VideoMenuItems} from './src/features/video-menu';
import {
  expanding,
  moving,
  Dark,
  glassThinning,
  Guarded,
  SkinDecorations,
  Surface,
  videoMenu,
} from './src/ui';
import {EASE_POINTS} from './src/app/motion';
import {bindShortcuts, recordingKey} from './src/app/shortcuts';
import {followTitleSettings} from './src/app/titles';
import {
  focusMenu,
  focusWithin,
  inMenu,
  startTv,
  startTvKeys,
  tv,
  TV,
} from './src/app/tv';
import {TvNav} from './src/shell/TvNav';
import {
  closeTvSearch,
  openTvSearch,
  TvSearch,
  tvSearchOpen,
} from './src/features/tv-search';

/** When the app's code first ran. */
const startedAt = Date.now();

/** One page of the app, as [props.page] says. */
function PageBody(props: {page: () => Page; railed: () => boolean}) {
  const is = (name: Page['name']) => props.page().name === name;
  const library = () =>
    ['history', 'playlists', 'downloads'].includes(props.page().name);
  const channel = () => {
    const current = props.page();
    return current.name === 'channel' ? current : undefined;
  };
  const listOpen = () => {
    const current = props.page();
    return current.name === 'playlist' ? current.id : undefined;
  };
  const youtubeList = () => {
    const current = props.page();
    return current.name === 'youtubePlaylist' ? current.playlist : undefined;
  };
  const settingsAt = () => {
    const current = props.page();
    return current.name === 'settings' ? current : undefined;
  };
  const review = () => {
    const current = props.page();
    return current.name === 'review' ? {video: current.video} : undefined;
  };
  const wanderPool = () => {
    const current = props.page();
    return current.name === 'wanderPool' ? current : undefined;
  };
  const levelTest = () => {
    const current = props.page();
    return current.name === 'levelTest'
      ? {language: current.language}
      : undefined;
  };
  const query = () => {
    const current = props.page();
    return current.name === 'search' ? current.query : '';
  };
  return (
    <>
      <If when={!props.railed() && !tv() && library()}>
        <LibraryTabs />
      </If>
      <If when={is('home')}>
        <UpdateNotice />
        <HomePage onOpen={openVideo} />
      </If>
      <If when={is('search')}>
        <SearchResults query={query()} onOpen={openVideo} />
      </If>
      <If when={channel()}>
        {c => (
          <ChannelView
            channel={c().channel}
            tab={c().tab}
            post={c().post}
            onOpen={openVideo}
          />
        )}
      </If>
      <If when={listOpen()}>
        {id => <PlaylistView id={id()} onOpen={openVideo} />}
      </If>
      <If when={youtubeList()}>
        {list => <YouTubePlaylistView playlist={list()} onOpen={openVideo} />}
      </If>
      <If when={is('gallery')}>
        <GalleryPage />
      </If>
      <If when={is('settings')}>
        <SettingsPage
          category={settingsAt()?.category}
          own={settingsAt()?.own}
          sub={settingsAt()?.sub}
          group={settingsAt()?.group}
        />
      </If>
      <If when={is('skins')}>
        <SkinsPage />
      </If>
      <If when={is('watchStats')}>
        <WatchStatsPage />
      </If>
      <If when={is('logs')}>
        <LogsPage />
      </If>
      <If when={is('licenses')}>
        <LicensesPage />
      </If>
      <If when={is('support')}>
        <SupportPage />
      </If>
      <If when={is('explore')}>
        <ExplorePage onOpen={openVideo} />
      </If>
      <If when={is('subscriptions')}>
        <SubscriptionsPage onOpen={openVideo} />
      </If>
      <If when={is('history')}>
        <HistoryPage onOpen={openVideo} />
      </If>
      <If when={is('playlists')}>
        <PlaylistsPage />
      </If>
      <If when={is('downloads')}>
        <DownloadsPage onOpen={openVideo} />
      </If>
      <If when={is('learning')}>
        <LearningHome onOpen={openVideo} />
      </If>
      <If when={is('vocabulary')}>
        <VocabularyPage />
      </If>
      <If when={review()}>{r => <ReviewPage video={r().video} />}</If>
      <If when={levelTest()}>
        {t => <LevelTestPage language={t().language} />}
      </If>
      <If when={is('levelVideos')}>
        <LevelVideosPage onOpen={openVideo} />
      </If>
      <If when={is('wanderCollections')}>
        <CollectionsPage />
      </If>
      <If when={wanderPool()}>{p => <PoolPage choices={p().choices} />}</If>
    </>
  );
}

function App() {
  // The line the Android, iOS and Mac builds' start checks
  // (ci/android-start.sh, ci/ios-start.sh, ci/macos-start.sh) wait for in
  // the system log.
  if (['android', 'ios', 'macos'].includes(platform.os)) {
    console.info('Lumtub started');
  }
  Logs.write('info', `Lumtub ${appVersion()} started · ${platform.os}`);
  requestAnimationFrame(() =>
    Logs.write(
      'info',
      `First frame shown ${Date.now() - startedAt} ms after start`,
    ),
  );
  const win = currentWindow();
  if (win) useTray(win);
  Application.on('quit', () => {
    Playback.hush();
    Logs.endRun();
    return keepForYou();
  });
  const bench = Bench.video();
  if (bench) page.set({name: 'watch', playable: bench});
  // At the first start the Flutter app's settings come over, before any
  // setting is read.
  const carried = FlutterImport.settings().catch(() => {});
  // Whether this is a TV comes next: its skins and its defaults differ.
  const tvKnown = carried.then(() => startTv(touchFirst));
  const languageKnown = tvKnown.then(startLanguage);
  void languageKnown.then(startAppearance);
  void tvKnown.then(startPreferences);
  if (platform.os === 'windows') void carried.then(() => GraphicsCard.adopt());
  startTvKeys();
  // Not before the settings are read: the default would turn a log that
  // was off on again for the start.
  const levelKnown = signal(false);
  void preferencesRead.then(() => levelKnown.set(true));
  effect(() => {
    if (levelKnown()) Logs.setLevel(logLevel());
  });
  void preferencesRead.then(() => LocalFiles.tidyPictures());
  effect(() => {
    if (!learningMode()) sleepLearning();
  });
  effect(() => void Formats.setDub(dubLanguage(language())));
  effect(() => Formats.setDescribed(audioDescription()));
  effect(() => Subtitles.setByService(subtitlesByService()));
  followTitleSettings();
  // At the first start the Flutter app's library comes over, before the
  // lists are read.
  const carriedOver = languageKnown
    .then(() => FlutterImport.run(language()))
    .catch(() => {});
  void carriedOver.then(startHistory).then(lookAtStreams);
  effect(() => {
    if (page().name === 'home' || page().name === 'history')
      void untracked(lookAtStreams);
  });
  void carriedOver.then(startFollows);
  if (!bench) void carriedOver.then(startSync);
  void carriedOver.then(startGroups);
  startAccount();
  void carriedOver.then(startPlaylists);
  // Sends the listens that were waiting for ListenBrainz.
  Scrobble.status();
  void carriedOver.then(startNotInterested);
  startForYou();
  void carriedOver.then(startSearches);
  void startGlass(carried);
  void carriedOver.then(startProgress);
  void carriedOver.then(startChannelPlayback);
  void carried.then(startChannelSorts);
  void carried.then(startFilters);
  effect(() =>
    AiFilter.set(
      aiFilter(),
      follows().map(c => c.id),
    ),
  );
  if (!bench) void carried.then(startLooks);
  if (!bench) startComponents();
  if (!bench) void carried.then(startBatteryNote);
  if (!bench) startUpdates();
  // Downloads left running from the last start toast when they end.
  if (!bench) setTimeout(watchDownloads, 5000);
  if (!bench) void carried.then(startAppIcon);
  void carried.then(startExploreZones);
  void carried.then(startExploreFilters);
  if (!bench) startSupportReminder();
  videoMenu.set((video, open, actions) => (
    <VideoMenuItems video={video} open={open} actions={actions} />
  ));
  const open = openVideo;
  if (['android', 'ios'].includes(platform.os)) {
    let was = untracked(lifecycle);
    effect(() => {
      const now = lifecycle();
      if (now === was) return;
      was = now;
      Phone.appHidden(now === 'background');
      Logs.write('info', `App ${now}`);
    });
  }

  // The highest refresh rate the phone has (90, 120 Hz) while the app is
  // looked at; the system's choice in Low resource mode and on a TV.
  if (platform.os === 'android')
    effect(() => {
      if (lifecycle() === 'active') Phone.smoothScreen(!lowResource() && !tv());
    });

  // What another app shared brings the app forward.
  if (platform.os === 'android')
    effect(() => {
      if (lifecycle() === 'active') untracked(() => void openShared());
    });

  keymap.bind({
    f5: refreshPage,
    'mod+r': refreshPage,
    // Shown beside Settings in the menu bar.
    'mod+,': () => navigate({name: 'settings'}),
    'ctrl+shift+g': () =>
      navigate(page().name === 'gallery' ? {name: 'home'} : {name: 'gallery'}),
  });
  bindShortcuts({
    back: () => back(),
    // Out of the video filling the window, else a page back.
    exitFullscreen: () => {
      if (recordingKey()) return;
      if (shortcutHelpOpen()) shortcutHelpOpen.set(false);
      else if (
        is('watch') &&
        (playerLayout() === 'fill' || playerLayout() === 'pip')
      ) {
        playerLayout.set(framedLayout());
        if (win.state()?.mode === 'fullScreen') win.setMode('normal');
      } else back();
    },
    top: () => scrollPage(-Infinity),
    bottom: () => scrollPage(Infinity),
    pageUp: () => scrollPage(-1),
    pageDown: () => scrollPage(1),
    help: () => shortcutHelpOpen.set(!shortcutHelpOpen()),
  });

  const watching = (): WatchTarget | undefined => {
    const current = page();
    if (current.name !== 'watch') return undefined;
    if (current.playable) return {playable: current.playable};
    return current.video ? {video: current.video} : undefined;
  };
  /** The video the watch page plays: kept playing in the mini player over
   * the other pages when Settings' "In-app mini player" is on. */
  const sameVideo = (a: WatchTarget, b: WatchTarget) =>
    'video' in a && 'video' in b
      ? a.video.id === b.video.id
      : 'playable' in a &&
        'playable' in b &&
        a.playable.source === b.playable.source;
  // The sound ends with the press; the player goes when its view does.
  const close = () => {
    Playback.hush();
    playing.set(undefined);
  };
  effect(() => {
    const target = watching();
    untracked(() => {
      const now = playing();
      if (target) {
        if (!now || !sameVideo(now, target)) playing.set(target);
        if (playerLayout() === 'normal') playerLayout.set(framedLayout());
      } else {
        if (!miniPlayer() && !overWatch()) close();
        if (playerLayout() !== 'normal') playerLayout.set('normal');
      }
    });
  });
  const expand = (target: WatchTarget) =>
    navigate(
      'video' in target
        ? {name: 'watch', video: target.video}
        : {name: 'watch', playable: target.playable},
    );
  const is = (name: Page['name']) => page().name === name;
  /** The player fills the window (W, full screen, picture in picture): no
   * frame around it. */
  const filling = () =>
    is('watch') && (playerLayout() === 'fill' || playerLayout() === 'pip');
  /** The frame round the watch page. When the video takes its room or gives
   * it back, the bars fade and the page moves over 300 ms
   * (`AnimatedVisibility`); a change of page does not. */
  let framed = '';
  const frame = computed(() => {
    const bars = !filling();
    const rail =
      bars &&
      !(is('watch') && (playerLayout() === 'theater' || watchHidesRail()));
    const now = is('watch') ? `${bars}|${rail}` : '';
    if (now && framed && now !== framed) expanding(300, EASE_POINTS, true);
    framed = now;
    return {bars, rail};
  });
  /** Theater mode gives the video the top bar's room too, where a mouse
   * can bring it back at the window's top edge (`peekTopBar`). */
  const peeks = () =>
    !touchFirst && is('watch') && playerLayout() === 'theater';
  /** A phone's watch page starts with the player, as phone apps do: no
   * top bar, rail or bottom bar; back is the system's. */
  const watchingOnPhone = () => is('watch') && watchesLikePhone();
  /** A phone's mini player is a bar across the bottom, above which the
   * page ends. */
  const miniBar = () =>
    playing() !== undefined && !is('watch') && !unseen() && isPhone();
  /** Settings over the watch page with the mini player off: the video goes
   * on behind it, out of sight. */
  const unseen = () => !miniPlayer() && overWatch();
  // Filling the window takes the system's title bar away too, where the
  // app draws none of its own (`_useCustomFrame(ownTitleBar || filling)`).
  if (!touchFirst && win) {
    effect(() => {
      if (!(is('watch') && playerLayout() === 'fill') || ownTitle()) return;
      win.set(
        platform.os === 'macos'
          ? {titleBar: {style: 'hidden'}}
          : {frame: 'none'},
      );
      cleanup(() => win.set({frame: 'default', titleBar: {style: 'default'}}));
    });
  }
  // Android's back: past the dialogs (NSH closes the top one), out of
  // the video filling the screen, then through the pages; on the first
  // page the app goes to the background, as Home does, so a video goes
  // on playing (lib/ui/app_shell.dart `PopScope`).
  BackHandler.on('press', () => {
    if (tvSearchOpen()) {
      closeTvSearch();
      focusMenu();
      return true;
    }
    // A TV's player fills the screen and is closed as a whole.
    if (filling()) {
      playerLayout.set('normal');
      if (!tv()) return true;
    }
    if (back()) return true;
    // A TV's Back goes to the side menu first, and leaves from there
    // (`_tvBackToMenu`).
    if (tv() && !inMenu() && !is('watch') && focusMenu()) return true;
    if (!is('home')) {
      page.set({name: 'home'});
      return true;
    }
    return Phone.toBackground();
  });
  effect(() => {
    const dark = is('watch') && darkWatchPage();
    untracked(() => forcedDark.set(dark));
  });
  // What the home page had three seconds in, so one that looks empty after
  // an update can be told apart from one still loading.
  setTimeout(
    () =>
      untracked(() =>
        Logs.write(
          'info',
          `Home 3 s after ready: ${page().name}, ${heroReasons().size} recommended, ${history().length} watched, window ${Math.round(windowWidth())} wide, ${lifecycle()}, ${Diagnostics.memoryMb()} MB held`,
        ),
      ),
    3000,
  );
  /** A skin's tabs under the top bar take the bottom bar's place. */
  /** A change of theme or skin fades the page's colours (`ThemeCrossFade`). */
  const fade = () => moving('transition-colors duration-250');
  const tabsOnTop = () => !railed() && !tv() && token('tabs-top') === 1;
  const tabsUnder = () =>
    !railed() && !tv() && frame().bars && !watchingOnPhone() && !tabsOnTop();
  /** The bottom bar's height with the gesture bar under it. */
  const tabsHeight = signal(0);
  effect(() => {
    if (is('watch')) return;
    untracked(() => {
      if (playerLayout() === 'normal') return;
      playerLayout.set('normal');
      if (win.state()?.mode === 'fullScreen') win.setMode('normal');
    });
  });
  /** The page colour over the skin's backdrop under the pages: solid
   * while the desktop shows through the frame only, at the glass's alpha
   * while through the whole window. */
  const veiled = () =>
    glassAlpha() < 1
      ? pageAt(glassWhole() ? glassAlpha() : 1)
      : pageAt(token('veil') * glassThinning());
  return (
    <View
      class={platform.os === 'ios' ? 'bg-background' : ''}
      style={{flex: 1}}
      {...(touchFirst ? {} : menuBarKeys)}
      onFocusIn={() => focusWithin(true)}
      onFocusOut={() => focusWithin(false)}
      onTouchStartCapture={e => {
        notePress(e);
        pressedAt(e.pageY, barsHeight());
      }}
      onLayout={e => windowWidth.set(e.bounds.size.width)}
      // The player takes sideways swipes on the watch page.
      onWheel={touchFirst || is('watch') ? undefined : wheelBack}
    >
      <EdgeSwipe follows={() => playing() === undefined}>
        <Surface
          part="window"
          class={`bg-background ${fade()}`}
          style={{
            flex: 1,
            // Below the status bar and the camera's cutout; the sides and
            // the bottom too beside the rail (the bottom bar keeps clear of
            // the gesture bar itself).
            // A TV's background runs to the screen's edges; its pages keep
            // inside the part every set shows (`_TvFrame`) by themselves.
            ...(filling() || tv()
              ? {}
              : railed()
                ? {padding: 'env(safe-area-inset-top)'}
                : {paddingTop: 'env(safe-area-inset-top)'}),
          }}
        >
          <SkinDecorations above={false} />
          <If when={!touchFirst && !filling()}>
            <View>
              <WindowBars />
              <If when={is('watch')}>
                <Dark />
              </If>
            </View>
          </If>
          <PageStack
            hidden={is('watch')}
            bottomTabs={() => !railed() && !tv()}
            fill={pageAt(1)}
            foot={() => (railed() ? 0 : safeArea().bottom)}
            ground={() => (
              // Through glass the desktop would show through both pages.
              <If
                when={glassAlpha() < 1}
                else={
                  <Surface
                    part="window"
                    class={`bg-background ${fade()}`}
                    style={{flex: 1}}
                  >
                    <SkinDecorations above={false} />
                    <View
                      class={fade()}
                      style={{flex: 1, backgroundColor: veiled()}}
                    />
                  </Surface>
                }
              >
                <View style={{flex: 1, backgroundColor: pageAt(1)}} />
              </If>
            )}
            render={shown => (
              <Guarded>
                <PageBody page={shown} railed={railed} />
              </Guarded>
            )}
            shell={pages => (
              <>
                <If when={frame().bars && !watchingOnPhone() && !tv()}>
                  <View style={{zIndex: peeks() ? 1 : 0}}>
                    <PeekingBar peeks={peeks()}>
                      <TopBar />
                    </PeekingBar>
                    <If when={tabsOnTop()}>
                      <BottomBar />
                    </If>
                    <If when={is('watch')}>
                      <Dark />
                    </If>
                  </View>
                </If>
                <View style={{flex: 1, flexDirection: 'row'}}>
                  <If
                    when={
                      frame().rail && railed() && !tv() && !watchingOnPhone()
                    }
                  >
                    <View>
                      <Rail />
                      <If when={is('watch')}>
                        <Dark />
                      </If>
                    </View>
                  </If>
                  <View
                    class={fade()}
                    onLayout={e =>
                      layPageArea(e.bounds.size.width, e.bounds.size.height)
                    }
                    style={{
                      flex: 1,
                      backgroundColor: veiled(),
                      paddingBottom: miniBar() ? MINI_BAR : 0,
                      // A TV's words and controls keep inside the safe area, and
                      // its side menu lies over the page's start.
                      ...(tv() && !filling()
                        ? {
                            paddingLeft:
                              TV.safeX + (is('watch') ? 0 : TV.navClosed),
                            paddingRight: TV.safeX,
                            paddingTop: TV.safeY,
                            paddingBottom:
                              TV.safeY + (miniBar() ? MINI_BAR : 0),
                          }
                        : undefined),
                    }}
                  >
                    {pages}
                    <If when={playing()}>
                      {target => (
                        <WatchPage
                          target={target()}
                          mini={!is('watch')}
                          hidden={unseen()}
                          onOpen={open}
                          onExpand={() => expand(target())}
                          onClose={close}
                        />
                      )}
                    </If>
                  </View>
                  <If when={tv() && !is('watch')}>
                    <TvNav onSearch={openTvSearch} />
                  </If>
                </View>
                <If when={frame().bars && showStatusBar() && !touchFirst}>
                  <View>
                    <StatusBar />
                    <If when={is('watch')}>
                      <Dark />
                    </If>
                  </View>
                </If>
                <If when={tabsUnder()}>
                  <View
                    onLayout={e => tabsHeight.set(e.bounds.size.height)}
                    style={{paddingBottom: 'env(safe-area-inset-bottom)'}}
                  >
                    <BottomBar />
                    <If when={is('watch')}>
                      <Dark />
                    </If>
                  </View>
                </If>
                {/* With the tabs at the top nothing else keeps the page clear
                 * of the gesture bar. */}
                <If when={tabsOnTop() && !is('watch')}>
                  <View
                    class={fade()}
                    style={{
                      backgroundColor: veiled(),
                      paddingBottom: 'env(safe-area-inset-bottom)',
                    }}
                  />
                </If>
              </>
            )}
          />
          <SaidSnack
            above={tabsUnder() && !bare(page()) ? tabsHeight() : undefined}
          />
        </Surface>
      </EdgeSwipe>
      <SkinDecorations above />
      <ResizeEdges />
      {/* The file a measuring run opens needs no components. */}
      <If when={settingUp() && !bench}>
        <ComponentSetup />
      </If>
      <Guarded>
        <DownloadDialogHost />
        <SaveToYouTubeDialogs />
        <CastDialogHost />
        <AddToPlaylistHost />
        <LearningDialogHost />
        <NotificationsDialog />
        <ShortcutHelp />
        <NoteHost />
        <SavedWordDialog />
        <WordCardHost />
        <LineExplanationHost />
      </Guarded>
      <If when={tvSearchOpen()}>
        <TvSearch />
      </If>
    </View>
  );
}

mount(App);
