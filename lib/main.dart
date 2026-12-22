import 'dart:async';
import 'dart:io';
import 'dart:ui';

import 'package:flutter/services.dart' show MethodChannel;
import 'package:material_ui/material_ui.dart';

import 'app/app_controller.dart';
import 'app_directories.dart';
import 'app_log.dart';
import 'app_window.dart';
import 'appearance_settings.dart';
import 'blocked_groups.dart';
import 'device.dart';
import 'google_auth.dart';
import 'keep_awake.dart';
import 'l10n/l10n.dart';
import 'native_core.dart';
import 'network_proxy.dart';
import 'player_settings.dart';
import 'power.dart';
import 'skins/skin_library.dart';
import 'ui/accessibility.dart';
import 'ui/app_icons.dart';
import 'ui/app_shell.dart';
import 'ui/build_error_box.dart';
import 'ui/close_route.dart';
import 'ui/dialog_growth.dart';
import 'ui/frame_stats.dart';
import 'ui/glass_look.dart';
import 'ui/learning/learning_page.dart' show installLearningPack;
import 'ui/motion.dart';
import 'ui/palettes.dart';
import 'ui/skin_paint.dart' show SkinGlass;
import 'ui/smooth_wheel.dart';
import 'ui/theme.dart';
import 'ui/theme_cross_fade.dart';
import 'ui/window_chrome.dart';
import 'window_glass.dart';
import 'windows_shell.dart';
import 'youtube_player_probe.dart';

Future<void> main() async {
  FrameStats.sinceStart.start();
  WidgetsFlutterBinding.ensureInitialized();
  TapOrigin.watch();
  PlayerSettings.onBattery = () => Power.saving;
  // Before any HTTP client exists, so all of them follow the proxy setting.
  HttpOverrides.global = appHttpOverrides;
  final reportFlutterError = FlutterError.onError;
  FlutterError.onError = (details) {
    logError('UI error', details.exception, details.stack);
    reportFlutterError?.call(details);
  };
  BuildErrorBox.install();
  PlatformDispatcher.instance.onError = (error, stack) {
    logError('Unhandled error', error, stack);
    return false;
  };
  // Load the theme before the first frame so the window never flashes the
  // wrong colours. How long each step before the window takes goes into
  // the log with the first frame.
  final step = Stopwatch()..start();
  final steps = <String>[];
  void stepDone(String name) {
    steps.add('$name ${step.elapsedMilliseconds} ms');
    step.reset();
  }

  AppDirectories? directories;
  try {
    directories = await AppDirectories.create();
  } catch (e) {
    // Directories are created again, with errors reported, during startup.
    logWarn('Startup could not make the folders: $e');
  }
  // The translations come first: the saved language is only recognised once
  // they say which languages can be chosen.
  try {
    await loadTranslations(
        keepAll: false,
        completeFile: directories == null
            ? null
            : File('${directories.cache.path}${Platform.pathSeparator}translations_complete.json'));
  } catch (e) {
    logError('Could not read the translations', e);
  }
  stepDone('translations');
  // Before the skins: a skin's overrides depend on the kind of device.
  await Device.load();
  AppearanceSettingsStore? store;
  var appearance = const AppearanceSettings();
  if (directories != null) {
    try {
      BlockLists.folder = directories.data.path;
      store = AppearanceSettingsStore(directories);
      appearance = await store.load();
      stepDone('appearance');
      await SkinLibrary.instance.load(folder: directories.skins);
      stepDone('skins');
    } catch (e) {
      // Directories are created again, with errors reported, during startup.
      logWarn('Startup could not load the settings or skins: $e');
    }
  }
  var language = appearance.language;
  try {
    language = await readLanguage(language);
  } catch (e) {
    logError('Could not read the translation', e);
  }
  setLanguage(language);
  NativeCore.tellLanguage(youtubeHl);
  stepDone('language');
  installLearningPack();
  // iOS answers at once; Reduce Transparency has to be known for the first frame.
  if (Platform.isIOS) {
    await Accessibility.readSystemSettings();
  } else {
    unawaited(Accessibility.readSystemSettings());
  }
  stepDone('system settings');
  runApp(LumtubApp(controller: AppController(appearance: appearance, appearanceStore: store)));
  unawaited(WidgetsBinding.instance.waitUntilFirstFrameRasterized.then((_) async {
    final drawn = FrameStats.sinceStart.elapsedMilliseconds;
    final built = step.elapsedMilliseconds;
    final shaders = Platform.isWindows ? '; ${await _shadersKept()}; ${_pictureUploads()}' : '';
    logInfo('First frame shown $drawn ms after start '
        '(${steps.join(', ')}, then $built ms to build and draw it)$shaders');
    // Which translations settings offers, worked out once per build while
    // nothing else happens.
    unawaited(Future<void>.delayed(const Duration(seconds: 20), checkTranslations)
        .catchError((Object e) => logWarn('Could not check the translations: $e')));
  }));
}

/// How many compiled shaders the Windows runner's shader cache holds
/// once the first frame is shown (windows/shader_cache), for its log line.
Future<String> _shadersKept() async {
  final folder = Platform.environment['LUMTUB_SHADER_CACHE'];
  if (folder == null) return 'no shader cache';
  try {
    final kept =
        await Directory(folder).list().where((entry) => entry.path.endsWith('.bin')).length;
    return '$kept shaders in the shader cache';
  } on FileSystemException {
    return 'shader cache not readable';
  }
}

/// Where the engine uploads decoded pictures to the GPU, as the Windows
/// runner set it up (windows/runner/image_uploads.cpp): on the raster
/// thread, or on the IO thread, whose race with the raster thread crashed
/// Skia (lumtub#443).
String _pictureUploads() {
  final uploads = Platform.environment['LUMTUB_IMAGE_UPLOADS'];
  if (uploads == 'raster') return 'pictures upload on the raster thread';
  final why = uploads?.replaceFirst('io ', '') ?? '(not set by the runner)';
  return 'pictures upload on the IO thread $why';
}

class LumtubApp extends StatefulWidget {
  const LumtubApp({super.key, required this.controller});
  final AppController controller;

  @override
  State<LumtubApp> createState() => _LumtubAppState();
}

class _LumtubAppState extends State<LumtubApp> with WidgetsBindingObserver {
  // Building a ColorScheme from a seed is not free; the controller notifies on
  // every search result, so themes are rebuilt only when their inputs change.
  Object? _themeKey;
  late ThemeData _light;
  late ThemeData _dark;
  // Used while Windows' high contrast mode is on.
  late ThemeData _lightContrast;
  late ThemeData _darkContrast;
  late final AppLifecycleListener _lifecycle;
  bool _pausedByMinimize = false;
  WindowsShellSync? _shell;
  // The dark theme and 护眼暖色 can follow the clock or the sun.
  Timer? _clock;
  DateTime _now = DateTime.now();

  void _updateThemes(AppearanceSettings appearance, Color accent) {
    Motion.update(appearance.motion, lowResource: appearance.lowResource);
    // The wheel's glide is how scrolling feels, not an ornament: 低占用模式
    // and the system's reduced animations keep it; only 减少动画 chosen in
    // Lumtub itself turns it off.
    SmoothWheel.enabled = appearance.motion != MotionPreference.reduced;
    // Decoded thumbnails and avatars; pages rebuild them from the disk
    // cache quickly, so few are kept, fewer on phones and in 低占用模式.
    // A phone with 3 GB or less keeps as few as 低占用模式.
    final phone = PlayerSettings.smallMemory;
    final small = appearance.lowResource || PlayerSettings.lowMemory;
    PaintingBinding.instance.imageCache
      ..maximumSize = small ? 120 : (phone ? 200 : 300)
      ..maximumSizeBytes = (small ? 24 : (phone ? 32 : 48)) << 20;
    final warmth = appearance.warmthAt(DateTime.now());
    if (warmth > 0.001 && widget.controller.directOutput) {
      final controller = widget.controller;
      unawaited(controller.warmLeavesDirectOutput().then((leave) {
        if (leave) controller.leaveDirectOutput('the warm light');
      }));
    }
    final skin = SkinLibrary.instance.byId(appearance.skin);
    final glass = appearance.windowGlass && WindowGlass.state.value.shown;
    // The desktop showing through the window would show through the
    // picture's clear box too.
    if (glass && widget.controller.underWindow) {
      widget.controller.leaveDirectOutput('the window glass');
    }
    final key = (
      appearance.themeKey(accent),
      Motion.reduced,
      warmth,
      SkinLibrary.instance.revision,
      skin,
      appearance.glassOpacity,
      glass ? (appearance.windowGlassClarity, appearance.windowGlassWhole) : null,
      // A downloaded Japanese, Korean or traditional Chinese face joins the fallback.
      widget.controller.cjkFontsRevision,
    );
    if (key == _themeKey) return;
    _themeKey = key;
    ThemeData build(Brightness brightness, {bool highContrast = false}) => _glazed(
        glass ? appearance : null,
        buildAppTheme(
          accent,
          brightness,
          variant: appearance.schemeVariant,
          pureBlack: appearance.pureBlack,
          compact: appearance.compact,
          fontFamily: appearance.font,
          transition: Motion.reduced ? PageTransition.none : appearance.transition,
          quietPages: Motion.reduced && !Motion.still,
          highContrast: highContrast,
          palette: paletteOf(appearance.palette),
          warmth: warmth,
          skin: highContrast ? null : skin?.forBrightness(brightness),
          plain: appearance.lowResource,
        ));
    _useFilledIcons(skin?.icons.filled ?? false);
    // Reduce Transparency leaves the panels solid.
    _useGlass((skin?.glass ?? false) && !Accessibility.reduceTransparency
        ? appearance.glassOpacity.clamp(SkinGlass.min, 1).toDouble()
        : 1);
    _light = build(Brightness.light);
    _dark = build(Brightness.dark);
    _lightContrast = build(Brightness.light, highContrast: true);
    _darkContrast = build(Brightness.dark, highContrast: true);
  }

  /// [theme] for a window the desktop shows through, when [appearance]
  /// is given.
  static ThemeData _glazed(AppearanceSettings? appearance, ThemeData theme) => appearance == null
      ? theme
      : withGlass(theme,
          transparency: appearance.windowGlassClarity, whole: appearance.windowGlassWhole);

  void _glassChanged() {
    if (mounted) setState(() => _themeKey = null);
  }

  void _skinsChanged() {
    if (mounted) setState(() {});
  }

  @override
  void initState() {
    super.initState();
    final controller = widget.controller;
    _shown = _shownOf(controller);
    controller.addListener(_rebuildIfShownChanged);
    SkinLibrary.instance.addListener(_skinsChanged);
    WindowGlass.state.addListener(_glassChanged);
    unawaited(controller.initialize());
    _clock = Timer.periodic(const Duration(minutes: 1), (_) {
      final appearance = controller.appearance;
      final now = DateTime.now();
      if (appearance.themeModeAt(now) != appearance.themeModeAt(_now) ||
          appearance.warmthAt(now) != appearance.warmthAt(_now)) {
        setState(() => _now = now);
      } else {
        _now = now;
      }
    });
    // Google sign-in returns to a server in the app; on Android the app is
    // kept running while the browser is in front.
    if (Platform.isAndroid) {
      GoogleAuth.keepAlive = (waiting) =>
          const MethodChannel('lumtub/windows_shell').invokeMethod<void>('holdForSignIn', waiting);
    }
    // On iOS the page opens in a sheet over the app, which iOS does not
    // suspend, and closes once the app has its answer.
    if (Platform.isIOS) {
      const shell = MethodChannel('lumtub/windows_shell');
      GoogleAuth.signInPage = (uri) => shell.invokeMethod<void>('signInPage', uri.toString());
      GoogleAuth.keepAlive = (waiting) async {
        if (!waiting) await shell.invokeMethod<void>('closeSignInPage');
      };
    }
    if (Platform.isWindows ||
        Platform.isLinux ||
        Platform.isMacOS ||
        Platform.isAndroid ||
        Platform.isIOS) {
      _shell = WindowsShellSync(controller, WindowsShell());
    }
    if (controller.appearance.systemAccent) unawaited(controller.refreshWindowsAccent());
    // Closing the window ends the process without disposing widgets, so the
    // player and unsaved progress are released here first.
    WidgetsBinding.instance.addObserver(this);
    _lifecycle = AppLifecycleListener(
      onExitRequested: () async {
        // The window was asked to close: by Lumtub's own close (logged as
        // such), the system's close button, Alt+F4, the taskbar or the tray
        // menu, or Windows for a window that stopped answering.
        logInfo('The window was asked to close; exiting');
        await controller.shutdown();
        // Everything is saved and the player released. Left to the engine's
        // own teardown, media_kit_video's plugin unregistered its channel
        // from a messenger already gone, inside the window's destroy
        // message, and Windows ended the process as crashed.
        if (Platform.isWindows) exit(0);
        return AppExitResponse.exit;
      },
      // Minimising hides the window; "pause on minimise" resumes only what it
      // paused itself.
      onHide: () {
        unawaited(controller.flushForBackground());
        controller.cast.windowHidden = true;
        KeepAwake.hidden = true;
        if (Platform.isIOS || Platform.isAndroid) YoutubePlayerProbe.appHidden = true;
        unawaited(controller.setBackgroundAudioOnly(true));
        // Nothing is drawn while hidden: decoded thumbnails off the page go,
        // and come back from the disk cache when needed. Those on the page
        // stay, so coming back shows them at once instead of loading and
        // fading every card in again, which looked like the page reloading.
        PaintingBinding.instance.imageCache.clear();
        if (controller.playing == null) controller.releaseMemory();
        final player = controller.player;
        // A TV left for another app does not play on behind it.
        if (!(controller.preferences.pauseOnMinimize || Device.tv) ||
            player == null ||
            !player.state.playing) {
          return;
        }
        _pausedByMinimize = true;
        unawaited(player.pause());
      },
      // Phones leave the app often; the log shows when, next to what the
      // player did then.
      onStateChange: (state) {
        if (Platform.isIOS || Platform.isAndroid) logInfo('App ${state.name}');
      },
      // iOS takes the listening sockets of a suspended app away.
      // The picture comes back here on iOS, once the app is active again:
      // a decoder made while it is still in the background is invalid.
      onResume: () {
        unawaited(controller.reviveRelay());
        if (Platform.isIOS) unawaited(controller.setBackgroundAudioOnly(false));
      },
      onShow: () {
        // “Show animations in Windows” may have changed meanwhile.
        if (widget.controller.appearance.motion == MotionPreference.system &&
            Motion.systemPrefersReduced() != Motion.reduced) {
          setState(() => _themeKey = null);
        }
        controller.cast.windowHidden = false;
        KeepAwake.hidden = false;
        YoutubePlayerProbe.appHidden = false;
        if (!Platform.isIOS) unawaited(controller.setBackgroundAudioOnly(false));
        if (!_pausedByMinimize) return;
        _pausedByMinimize = false;
        unawaited(controller.player?.play());
      },
    );
  }

  @override
  void didHaveMemoryPressure() => widget.controller.onMemoryPressure();

  /// What the window around the pages is built from: the controller
  /// notifies on every list and player change, which the shell listens to
  /// itself, so the app around it rebuilds only when one of these changes.
  Object? _shown;
  static Object _shownOf(AppController controller) =>
      (controller.appearance, controller.accentColor, currentLanguage);

  void _rebuildIfShownChanged() {
    final shown = _shownOf(widget.controller);
    if (shown == _shown) return;
    setState(() => _shown = shown);
  }

  @override
  void dispose() {
    widget.controller.removeListener(_rebuildIfShownChanged);
    SkinLibrary.instance.removeListener(_skinsChanged);
    WindowGlass.state.removeListener(_glassChanged);
    WidgetsBinding.instance.removeObserver(this);
    _lifecycle.dispose();
    _clock?.cancel();
    _shell?.dispose();
    widget.controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Builder(
        builder: (context) {
          final appearance = widget.controller.appearance;
          _updateThemes(appearance, widget.controller.accentColor);
          return MaterialApp(
            debugShowCheckedModeBanner: false,
            title: appName,
            themeMode: appearance.themeModeAt(DateTime.now()),
            // Material's own text (tooltips, dialogs) in the language chosen
            // at start.
            locale: _materialLocale(currentLanguage.locale),
            supportedLocales: {
              for (final l in AppLanguage.selectable)
                if (_materialLocale(l.locale) case final locale?) locale
            }.toList(),
            localizationsDelegates: GlobalMaterialLocalizations.delegates,
            theme: _light,
            darkTheme: _dark,
            highContrastTheme: _lightContrast,
            highContrastDarkTheme: _darkContrast,
            // ThemeCrossFade switches the theme in one frame and fades the
            // old one out over it.
            themeAnimationDuration: Duration.zero,
            // The font size setting scales on top of Windows' text size.
            builder: (context, child) {
              final media = MediaQuery.of(context);
              _matchTitleBar(Theme.of(context));
              _matchGlass(appearance, Theme.of(context));
              final chrome =
                  WindowChrome(controller: widget.controller, title: appName, child: child!);
              return ThemeCrossFade(
                // A video is a texture, which a picture of the window may
                // leave out.
                instant: _videoShown,
                child: MediaQuery(
                  // A TV is read from across the room: text a size larger.
                  data: media.copyWith(
                      textScaler: _ScaledTextScaler(
                          media.textScaler, appearance.textScale * (Device.tv ? _tvText : 1)),
                      disableAnimations: media.disableAnimations || Motion.reduced),
                  child: SmoothWheel(child: Device.tv ? _TvFrame(child: chrome) : chrome),
                ),
              );
            },
            // The first page can't be popped, so a stray pop never leaves
            // the window empty.
            onGenerateRoute: (settings) => settings.name == Navigator.defaultRouteName
                ? HomeRoute<void>(builder: (_) => _pages, settings: settings)
                : null,
          );
        },
      );

  late final Widget _pages = AppShell(controller: widget.controller);

  bool _videoShown() => widget.controller.playing != null;
}

/// [locale] where Flutter has its own dialogs, date pickers and tooltips
/// in it, else English for those; Lumtub's own text still follows the
/// chosen language.
Locale? _materialLocale(Locale? locale) =>
    locale == null || GlobalMaterialLocalizations.delegate.isSupported(locale)
        ? locale
        : const Locale('en');

Object? _titleBar;

/// Switches every icon between outlined and filled, as the skin asks, and
/// redraws the whole window so widgets built earlier pick up the change.
void _useGlass(double opacity) {
  if (SkinGlass.opacity == opacity) return;
  SkinGlass.opacity = opacity;
  _rebuildAll();
}

void _useFilledIcons(bool filled) {
  if (AppIcons.filled == filled) return;
  AppIcons.filled = filled;
  _rebuildAll();
}

void _rebuildAll() {
  WidgetsBinding.instance.addPostFrameCallback((_) {
    void rebuild(Element element) {
      element.markNeedsBuild();
      element.visitChildren(rebuild);
    }

    WidgetsBinding.instance.rootElement?.visitChildren(rebuild);
  });
}

/// Lets the desktop through the window, or stops, as 窗口透明 says; the
/// system's own blur shaded for [brightness].
void _matchGlass(AppearanceSettings appearance, ThemeData theme) {
  if (!WindowGlass.possible) return;
  final on = appearance.windowGlass;
  final blur = appearance.windowGlassBlur;
  final dark = theme.brightness == Brightness.dark;
  // How thick Windows 10 frosts its blur, which on its own blurs little:
  // thinner the clearer 透明度 asks for, so the slider runs from frosted
  // to see-through (Windows 11 and other systems blur well and ignore it).
  final frost = 0.9 - 0.65 * appearance.windowGlassClarity.clamp(0.0, 1.0);
  final tint = glassTint(theme).withValues(alpha: frost);
  WidgetsBinding.instance.addPostFrameCallback(
      (_) => unawaited(WindowGlass.apply(on: on, dark: dark, blur: blur, tint: tint)));
}

/// The Windows title bar in the page's own colours, so the window reads as
/// one surface in light and dark themes.
void _matchTitleBar(ThemeData theme) {
  if (!Platform.isWindows) return;
  final scheme = theme.colorScheme;
  // Under glass the system's bar, which shows the glass too.
  final caption = theme.extension<GlassLook>() != null
      ? Colors.transparent
      : theme.extension<AppTones>()?.chrome ?? scheme.surface;
  final key = (caption, scheme.onSurface, scheme.brightness);
  if (key == _titleBar) return;
  _titleBar = key;
  WidgetsBinding.instance.addPostFrameCallback((_) => AppWindow.setTitleBar(
        caption: caption.toARGB32(),
        text: scheme.onSurface.toARGB32(),
        dark: scheme.brightness == Brightness.dark,
      ));
}

/// How much larger text is on a TV.
const _tvText = 1.15;

/// Keeps pages inside the part of a TV picture every set shows: some
/// still cut the edges off (overscan). A video in full screen fills it all.
class _TvFrame extends StatelessWidget {
  const _TvFrame({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => ColoredBox(
        // A skin's window paints itself, veiled page by page.
        color: Theme.of(context).extension<SkinTheme>()?.skin != null
            ? Colors.transparent
            : Theme.of(context).scaffoldBackgroundColor,
        child: ValueListenableBuilder<bool>(
          valueListenable: WindowChrome.fullscreen,
          builder: (context, fullscreen, child) => Padding(
              padding: fullscreen
                  ? EdgeInsets.zero
                  : const EdgeInsets.symmetric(horizontal: 48, vertical: 27),
              child: child),
          child: child,
        ),
      );
}

class _ScaledTextScaler extends TextScaler {
  const _ScaledTextScaler(this.base, this.factor);
  final TextScaler base;
  final double factor;

  @override
  double scale(double fontSize) => base.scale(fontSize) * factor;

  @override
  double get textScaleFactor => base.scale(1) * factor;

  @override
  bool operator ==(Object other) =>
      other is _ScaledTextScaler && other.base == base && other.factor == factor;

  @override
  int get hashCode => Object.hash(base, factor);
}
