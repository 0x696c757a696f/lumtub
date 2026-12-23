import 'dart:async';
import 'dart:ffi' show Abi;
import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../../ai_filter.dart';
import '../../app/app_controller.dart';
import '../../app_log.dart';
import '../../app_preferences.dart';
import '../../app_window.dart';
import '../../appearance_settings.dart';
import '../../blocked_groups.dart';
import '../../ca_restrict.dart';
import '../../decoder_status.dart';
import '../../device.dart';
import '../../downloads/download_manager.dart' show DownloadManager;
import '../../encrypted_dns.dart';
import '../../feed_quality.dart';
import '../../format_policy.dart';
import '../../friendly_error.dart';
import '../../l10n/l10n.dart';
import '../../library_store.dart' show LibraryMerge;
import '../../native_core.dart';
import '../../network_proxy.dart';
import '../../piped_streams.dart';
import '../../player_settings.dart';
import '../../power.dart';
import '../../progress_line.dart';
import '../../right_click.dart';
import '../../save_file.dart';
import '../../shortcut_bindings.dart';
import '../../skins/skin_library.dart';
import '../../small_player_swipe.dart';
import '../../sun_times.dart';
import '../../upscale_shaders.dart';
import '../../video_codec.dart';
import '../../wheel_gesture.dart';
import '../../widgets/settings_tiles.dart';
import '../../window_frame.dart';
import '../../window_glass.dart';
import '../../windows_video_info.dart';
import '../app_icons.dart';
import '../common.dart';
import '../diagnostics_dialog.dart';
import '../dialog_growth.dart';
import '../format_policy_dialogs.dart';
import '../learning/learning_page.dart';
import '../motion.dart';
import '../player_shortcuts.dart';
import '../shortcut_settings.dart';
import '../skin_chrome.dart' show drawsMenuBar;
import '../theme.dart';
import '../video_card.dart' show promptText;
import 'account_settings.dart';
import 'downloads_page.dart' show openInExplorer;
import 'learning_sync_settings.dart';
import 'relay_servers_page.dart';
import 'scrobble_settings.dart';
import 'settings_subpages.dart';
import 'skins_page.dart';
import 'subscription_import_dialog.dart';
import 'translation_settings_page.dart';
import 'watch_stats_page.dart';

part 'settings_rows_general.dart';
part 'settings_rows_player.dart';
part 'settings_rows_youtube.dart';

/// The groups of settings: each holds one kind of setting, so none grows
/// into a catch-all. [SettingsBlock] says where each stands in the list.
enum SettingsCategory {
  play('Playback settings', 'Speed, autoplay, play order, mini player, fullscreen, lights off'),
  quality('Quality & decoding', 'Default quality, video formats, hardware decoding, playback test'),
  sound('Sound', 'Audio quality, output device, volume, normalization, skipping silence'),
  picture('Picture', 'Scaling, debanding, frame interpolation, video sync, mpv options'),
  subtitles('Subtitles & translation', 'Subtitle languages and style, translation and AI'),
  learning('Learning', 'Learning pack, dictionaries, pausing after each line, blurred translation'),
  controls('Controls & shortcuts', 'Player controls, progress bar, keyboard and mouse'),
  network('Network', 'Proxy, encrypted DNS, certificates, playback source, buffering'),
  recommend('Home & recommendations', 'For you, Continue watching, Not interested, focus mode'),
  filters(
      'Filters & blocking', 'Blocked channels, block lists, Shorts, AI videos, keywords, length'),
  subscriptions('Subscription settings', 'Subscription feed refresh and filtering'),
  enhance('YouTube extras', 'SponsorBlock, dislikes, DeArrow'),
  privacy(
      'Privacy settings', 'Incognito mode, watch history, playback progress, connected servers'),
  style('Appearance', 'Language, theme, skins, fonts, warm light, layout, tray'),
  storage('Storage & updates', 'Components, updates, cache, download and data locations, backup'),
  account(
      'YouTube account', 'Browser sign-in, Google sign-in, syncing subscriptions and playlists'),
  about('About', 'Version, logs, diagnostics, open-source licenses');

  const SettingsCategory(this._title, this._subtitle);

  IconData get icon => switch (this) {
        play => AppIcons.playCircle,
        quality => AppIcons.highDefinition,
        sound => AppIcons.speakerHigh,
        picture => AppIcons.image,
        subtitles => AppIcons.subtitles,
        learning => AppIcons.graduationCap,
        controls => AppIcons.keyboard,
        network => AppIcons.globe,
        recommend => AppIcons.compass,
        filters => AppIcons.funnel,
        subscriptions => AppIcons.stackSimple,
        enhance => AppIcons.puzzlePiece,
        privacy => AppIcons.shieldWarning,
        style => AppIcons.cards,
        storage => AppIcons.hardDrive,
        account => AppIcons.userCircle,
        about => AppIcons.info,
      };
  final String _title;
  String get title => tr(_title);
  final String _subtitle;
  String get subtitle => tr(_subtitle);
}

/// The headings the list of groups is read under, in display order.
enum SettingsBlock {
  player('Player', [
    SettingsCategory.play,
    SettingsCategory.quality,
    SettingsCategory.sound,
    SettingsCategory.picture,
    SettingsCategory.subtitles,
    SettingsCategory.learning,
    SettingsCategory.controls,
  ]),
  youtube('YouTube', [
    SettingsCategory.account,
    SettingsCategory.recommend,
    SettingsCategory.filters,
    SettingsCategory.subscriptions,
    SettingsCategory.enhance,
  ]),
  general('General', [
    SettingsCategory.style,
    SettingsCategory.network,
    SettingsCategory.privacy,
    SettingsCategory.storage,
    SettingsCategory.about,
  ]);

  const SettingsBlock(this._title, this.categories);
  final String _title;
  String get title => tr(_title);
  final List<SettingsCategory> categories;
}

/// One searchable row of a settings group.
class SettingEntry {
  const SettingEntry(this.title, this.builder, {this.subtitle});
  final String title;

  /// Extra words the search matches, such as the mpv option name.
  final String? subtitle;
  final WidgetBuilder builder;

  bool matches(String query) =>
      title.toLowerCase().contains(query) || (subtitle?.toLowerCase().contains(query) ?? false);
}

/// A run of rows of a settings group that belong together: one card on
/// the page, under [heading] when it has one.
class SettingSection {
  const SettingSection({required this.entries, this.heading, this.bare = false});
  final String? heading;

  /// Whether the rows stand on the page without a card, for a row that
  /// draws cards of its own.
  final bool bare;
  final List<SettingEntry> entries;
}

String qualityLabel(int height, [int? fps]) =>
    height == 0 ? tr('Auto (up to screen resolution)') : heightLabel(height, fps);

List<(String, String)> get _scaleModes => [
      ('spline36', tr('Spline36 (default)')),
      ('bilinear', tr('Bilinear (lightest)')),
      ('lanczos', tr('Lanczos (sharper)')),
      ('ewa_lanczossharp', tr('EWA Lanczos Sharp (sharpest, heavy GPU load)')),
    ];
List<(String, String)> get _cacheModes =>
    [('auto', tr('Auto (recommended)')), ('yes', tr('Enable')), ('no', tr('Disable'))];
List<(ThemeMode, String)> get themeModes => [
      (ThemeMode.system, tr('Follow system')),
      (ThemeMode.light, tr('Light')),
      (ThemeMode.dark, tr('Dark'))
    ];
List<(int, String)> get _durations => [
      (0, tr('Any')),
      (1, tr('1 minute')),
      (3, tr('3 minutes')),
      (5, tr('5 minutes')),
      (10, tr('10 minutes')),
      (20, tr('20 minutes'))
    ];
List<(AiFilterMode, String)> get _aiFilterModes => [
      (AiFilterMode.off, tr('Close')),
      (AiFilterMode.labeled, tr('Hide videos YouTube labels as made with AI')),
      (AiFilterMode.labeledAndList, tr('Also hide known AI content-farm channels')),
    ];
List<(FeedLevel, String)> get _feedLevels => [
      (FeedLevel.off, tr('Any')),
      (FeedLevel.reduce, tr('Fewer')),
      (FeedLevel.drop, tr("Don't recommend"))
    ];
List<(FeedSource, String)> get _feedSources => [
      (FeedSource.mixed, tr('Lumtub and YouTube')),
      (FeedSource.youtube, tr('YouTube only')),
      (FeedSource.local, tr('Lumtub only'))
    ];
List<(int, String)> get _feedIntervals => [
      (5, tr('5 minutes')),
      (10, tr('10 minutes')),
      (30, tr('30 minutes')),
      (60, tr('1 hour')),
      (180, tr('3 hours'))
    ];
List<(int, String)> get _hideTimes => [
      (2, tr('2 seconds')),
      (3, tr('3 seconds (default)')),
      (5, tr('5 seconds')),
      (10, tr('10 seconds')),
      (30, tr('30 seconds (for screen readers)')),
      (0, tr('Never hide'))
    ];
List<(int, String)> get _volumeMaxes =>
    [(100, tr('100% (no boost)')), (130, '130%'), (150, '150%'), (200, '200%')];

String labelOf<T>(List<(T, String)> values, T value) {
  for (final (key, label) in values) {
    if (key == value) return label;
  }
  return '$value';
}

List<(T, String)> _enumValues<T extends Enum>(List<T> values, String Function(T) label) =>
    [for (final v in values) (v, label(v))];

Widget _icon(IconData icon) => Icon(icon);

String _hoursLabel(int start, int end) => tr('{0}:00 to {1}:00', [start, end]);

/// Today's sunrise and sunset for 日落到日出, as the settings show them.
String _sunLabel() {
  final sun = SunTimes.here;
  final times = sun.on(DateTime.now());
  String clock(DateTime t) => '${t.hour}:${t.minute.toString().padLeft(2, '0')}';
  if (times == null) {
    return sun.polarNight(DateTime.now())
        ? tr('The sun does not rise today')
        : tr('The sun does not set today');
  }
  return tr('sunrise {0}, sunset {1} today', [clock(times.$1), clock(times.$2)]);
}

String _darkLabel(AppearanceSettings a) => switch (a.darkSchedule) {
      DarkSchedule.off => themeModes.firstWhere((m) => m.$1 == a.themeMode).$2,
      DarkSchedule.sun => tr('Dark from sunset to sunrise ({0})', [_sunLabel()]),
      DarkSchedule.hours => tr('Dark from {0}', [_hoursLabel(a.darkStart, a.darkEnd)]),
    };

String _eyeCareLabel(AppearanceSettings a) => switch (a.eyeCare) {
      EyeCare.sun => tr('Sunset to sunrise ({0})', [_sunLabel()]),
      EyeCare.hours => _hoursLabel(a.eyeCareStart, a.eyeCareEnd),
      _ => a.eyeCare.label,
    };

/// Asks for a span of hours, which may run through midnight.
/// Light, dark or following the system, the sun or set hours, and the
/// hours when they are set; for the skins page.
List<Widget> themeModeTiles(BuildContext context, AppController controller) {
  final appearance = controller.appearance;
  void saveLooks(AppearanceSettings next) => controller.saveAppearance(next);
  return [
    NormalItem(
      title: tr('Theme mode'),
      subtitle: _darkLabel(appearance),
      leading: Icon(AppIcons.sunHorizon),
      onTap: () => pickFromDialog<String>(
        context,
        title: tr('Theme mode'),
        value: appearance.darkSchedule == DarkSchedule.off
            ? appearance.themeMode.name
            : appearance.darkSchedule.name,
        values: [
          for (final (mode, label) in themeModes) (mode.name, label),
          (DarkSchedule.sun.name, tr('Dark from sunset to sunrise')),
          (DarkSchedule.hours.name, tr('Dark during set hours')),
        ],
        onSelected: (choice) async {
          if (choice == DarkSchedule.sun.name) {
            return saveLooks(appearance.copyWith(darkSchedule: DarkSchedule.sun));
          }
          if (choice == DarkSchedule.hours.name) {
            final hours = await _pickHours(
                context, tr('Dark hours'), appearance.darkStart, appearance.darkEnd);
            if (hours != null) {
              saveLooks(controller.appearance.copyWith(
                  darkSchedule: DarkSchedule.hours, darkStart: hours.$1, darkEnd: hours.$2));
            }
            return;
          }
          saveLooks(appearance.copyWith(
              darkSchedule: DarkSchedule.off, themeMode: ThemeMode.values.byName(choice)));
        },
      ),
    ),
    if (appearance.darkSchedule == DarkSchedule.hours)
      NormalItem(
        title: tr('Dark hours'),
        subtitle: _hoursLabel(appearance.darkStart, appearance.darkEnd),
        leading: Icon(AppIcons.clock),
        onTap: () async {
          final hours =
              await _pickHours(context, tr('Dark hours'), appearance.darkStart, appearance.darkEnd);
          if (hours != null) {
            saveLooks(controller.appearance.copyWith(darkStart: hours.$1, darkEnd: hours.$2));
          }
        },
      ),
  ];
}

Future<(int, int)?> _pickHours(BuildContext context, String title, int start, int end) =>
    showAppDialog<(int, int)>(
      context: context,
      builder: (context) {
        var from = start;
        var to = end;
        Widget hour(int value, ValueChanged<int> changed) => DropdownButton<int>(
              value: value,
              items: [
                for (var h = 0; h < 24; h++) DropdownMenuItem(value: h, child: Text('$h:00'))
              ],
              onChanged: (v) => v == null ? null : changed(v),
            );
        return StatefulBuilder(
          builder: (context, setState) => AlertDialog(
            title: Text(title),
            content: Row(mainAxisSize: MainAxisSize.min, children: [
              Text(tr('From')),
              const SizedBox(width: Space.s),
              hour(from, (v) => setState(() => from = v)),
              const SizedBox(width: Space.m),
              Text(tr('to')),
              const SizedBox(width: Space.s),
              hour(to, (v) => setState(() => to = v)),
            ]),
            actions: [
              TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
              FilledButton(
                  onPressed: () => Navigator.pop(context, (from, to)), child: Text(tr('OK'))),
            ],
          ),
        );
      },
    );

/// The rows of [category] as one list, for search and for callers that
/// look a row up.
List<SettingEntry> settingEntries(SettingsCategory category, AppController controller) =>
    [for (final section in settingSections(category, controller)) ...section.entries];

/// The rows of [category] in the sections its page shows them in.
List<SettingSection> settingSections(SettingsCategory category, AppController controller) {
  final rows = _Rows(controller);
  return switch (category) {
    SettingsCategory.play => rows.play,
    SettingsCategory.quality => rows.quality,
    SettingsCategory.sound => rows.sound,
    SettingsCategory.picture => rows.picture,
    SettingsCategory.subtitles => rows.subtitles,
    SettingsCategory.learning => rows.learning,
    SettingsCategory.controls => rows.controls,
    SettingsCategory.network => rows.network,
    SettingsCategory.recommend => rows.recommend,
    SettingsCategory.filters => rows.filters,
    SettingsCategory.subscriptions => rows.subscriptions,
    SettingsCategory.enhance => rows.enhance,
    SettingsCategory.privacy => rows.privacy,
    SettingsCategory.style => rows.style,
    SettingsCategory.storage => rows.storage,
    SettingsCategory.account => rows.account,
    SettingsCategory.about => aboutSections(controller),
  };
}

/// What the rows of every group read and save through. Each group's rows
/// are a getter on it, in the file of the group's block.
class _Rows {
  _Rows(this.controller);
  final AppController controller;

  PlayerSettings get settings => controller.settings;
  AppPreferences get prefs => controller.preferences;
  AppearanceSettings get appearance => controller.appearance;
  bool get hardware => settings.hwdec != 'no';
  void save(PlayerSettings next) => controller.saveSettings(next);
  void savePrefs(AppPreferences next) => controller.savePreferences(next);
  void saveLooks(AppearanceSettings next) => controller.saveAppearance(next);

  /// Saves the language and offers to restart, since text on screen keeps
  /// the language Lumtub started in.
  Future<void> changeLanguage(BuildContext context, AppearanceSettings next) async {
    if (next.language == appearance.language) return;
    await controller.saveAppearance(next);
    if (!context.mounted || next.language.resolved == currentLanguage) return;
    final restart = await confirmDialog(context,
        title: tr('Restart to change the language'),
        content: tr('Lumtub shows the new language after a restart. Restart now?'),
        confirm: tr('Restart now'));
    if (restart) await controller.restart();
  }
}

String trimSpeed(double speed) => speed.toString().replaceFirst(RegExp(r'\.0$'), '');

TextStyle _note(BuildContext context) =>
    TextStyle(color: context.colors.outline, fontSize: 12, height: 1.5);

Future<void> _exportSettings(BuildContext context, AppController controller) async {
  final now = DateTime.now();
  final name = tr('Lumtub_backup_{0}{1}{2}.zip',
      [now.year, now.month.toString().padLeft(2, '0'), now.day.toString().padLeft(2, '0')]);
  try {
    if (!await saveFileAs(name, await controller.exportBackup(),
        mime: 'application/zip', label: 'ZIP', extension: 'zip')) {
      return;
    }
    if (context.mounted) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(tr('Backup saved'))));
    }
  } catch (e) {
    logError('Could not export the backup', e);
    if (context.mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(tr('Export failed: {0}', [friendlyFileError(e)]))));
    }
  }
}

Future<void> _importSettings(BuildContext context, AppController controller) async {
  final picked = await openFile(acceptedTypeGroups: const [
    XTypeGroup(
        label: 'Lumtub',
        extensions: ['zip', 'json'],
        mimeTypes: ['application/zip', 'application/json'])
  ]);
  if (picked == null) return;
  final ({LibraryMerge library, int learnt})? result;
  try {
    result = await controller.importBackup(File(picked.path));
  } catch (e) {
    logError('Could not import the backup', e);
    if (context.mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(tr("Couldn't read file: {0}", [friendlyFileError(e)]))));
    }
    return;
  }
  final merge = result?.library;
  final message = result == null || merge == null
      ? tr("This isn't a backup exported by Lumtub")
      : merge.changed || result.learnt > 0
          ? tr(
              'Backup imported; added {0} channels, {1} videos, {2} playlists and {3} learning entries',
              [merge.channels, merge.videos, merge.playlists, result.learnt])
          : tr('Settings imported');
  if (context.mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));
}

Widget _concurrentDownloads(BuildContext context, AppController controller) {
  final manager = controller.downloads;
  if (manager == null) {
    return NormalItem(
        title: tr('Simultaneous downloads'),
        subtitle: tr('Preparing…'),
        leading: _icon(AppIcons.stack));
  }
  final values = [
    for (var n = 1; n <= DownloadManager.maxConcurrentLimit; n++)
      (n, n == 2 ? tr('{0} (default)', [n]) : '$n'),
  ];
  return ListenableBuilder(
    listenable: manager,
    builder: (context, _) => NormalItem(
      title: tr('Simultaneous downloads'),
      subtitle: tr('Up to {0} videos download at a time; live recordings are not counted',
          [manager.maxConcurrent]),
      leading: _icon(AppIcons.stack),
      onTap: () => pickFromDialog<int>(context,
          title: tr('Simultaneous downloads'),
          value: manager.maxConcurrent,
          values: values,
          onSelected: (v) => unawaited(manager.setMaxConcurrent(v))),
    ),
  );
}

String _downloadLocationText(AppController controller) {
  final manager = controller.downloads;
  if (manager == null) return tr('Preparing…');
  if (Platform.isIOS) {
    return tr('In the Files app: On My iPad (or iPhone) › Lumtub › Videos › Lumtub');
  }
  if (Platform.isAndroid) {
    return _sharedOnAndroid(manager.directory)
        ? tr('{0}\nNew downloads are saved here, where the gallery and file managers see them',
            [manager.directory])
        : tr('Inside Lumtub, where other apps cannot see them; tap to save to the Download folder');
  }
  return tr('{0}\nNew downloads are saved here; click to change', [manager.directory]);
}

bool _sharedOnAndroid(String directory) => directory.startsWith('/storage/');

VoidCallback? _downloadLocationTap(AppController controller) {
  final manager = controller.downloads;
  if (manager == null) return null;
  if (Platform.isAndroid) {
    return _sharedOnAndroid(manager.directory)
        ? null
        : () => unawaited(controller.useSharedDownloadsFolder(ask: true));
  }
  if (manager.fixedDirectory) return null;
  return () => _changeDownloadLocation(controller);
}

Future<void> _changeDownloadLocation(AppController controller) async {
  final manager = controller.downloads!;
  final selected = await getDirectoryPath(initialDirectory: manager.directory);
  if (selected != null) await manager.setDirectory(selected);
}

Future<void> _changeCacheLocation(BuildContext context, AppController controller) async {
  if (controller.cacheRoot == null) return;
  if (!controller.ensureNotPlaying(
      tr('Go back to the list and stop the current video before moving the cache.'))) {
    return;
  }
  final selected = await getDirectoryPath(initialDirectory: controller.cacheRoot!.path);
  if (selected == null || !context.mounted) return;
  await controller.changeCacheLocation(
      selected,
      (targetPath) => showAppDialog<bool>(
          context: context,
          builder: (context) => AlertDialog(
                title: Text(tr('Move existing cache?')),
                content: Text(tr(
                    'New location: {0}\n\nOnly the thumbnail, temp file, yt-dlp and mpv cache folders created by Lumtub are moved.',
                    [targetPath])),
                actions: [
                  TextButton(
                      onPressed: () => Navigator.pop(context, false),
                      child: Text(tr("Don't migrate"))),
                  FilledButton(
                      onPressed: () => Navigator.pop(context, true), child: Text(tr('Move'))),
                ],
              )));
}

/// GPU, the decoder in use, which codecs were verified to decode in
/// hardware, and the optional Windows video extensions.
class _DecoderStatus extends StatefulWidget {
  const _DecoderStatus({required this.controller});
  final AppController controller;

  @override
  State<_DecoderStatus> createState() => _DecoderStatusState();
}

class _DecoderStatusState extends State<_DecoderStatus> {
  @override
  void initState() {
    super.initState();
    widget.controller.refreshWindowsVideoInfo();
  }

  AppController get controller => widget.controller;

  @override
  Widget build(BuildContext context) {
    final info = controller.windowsVideoInfo;
    final colors = context.colors;
    return ExpansionTile(
      // Its own key: an unkeyed tile shares the page's PageStorage slot with
      // the list's scroll offset, and reads that double as its open state.
      key: const PageStorageKey('expand:decoder'),
      leading: Icon(AppIcons.gauge),
      title: Text(tr('Decoding status'), style: Theme.of(context).textTheme.titleMedium),
      subtitle: Text(tr('Current: {0} · {1}', [controller.currentCodec, controller.currentHwdec]),
          style: _subtitle(context)),
      children: [
        if (Platform.isWindows)
          ListTile(
              dense: true,
              title: const Text('GPU'),
              subtitle: Text(info.gpuNames.isEmpty
                  ? tr('Not detected or unreadable')
                  : info.gpuNames.join('\n'))),
        ListTile(
          dense: true,
          title: Text(tr('Current decoding method')),
          subtitle: Text(
              tr('Video: {0}\nMethod: {1}', [controller.currentCodec, controller.currentHwdec])),
          trailing: OutlinedButton(
              onPressed: controller.playing == null ? null : controller.inspectCurrentDecoder,
              child: Text(tr('Detect'))),
        ),
        // What the video is, what the screen shows, the way the picture
        // takes and what is seen: HDR only where the system confirms it.
        Builder(builder: (context) {
          final range = controller.dynamicRange;
          return ListTile(
            dense: true,
            title: Text(tr('Dynamic range')),
            subtitle: Text(tr('Video: {0}\nScreen: {1}\nPath: {2}\nShown as: {3}', [
              range.videoLabel,
              range.screenLabel,
              range.pathLabel,
              range.outputLabel,
            ])),
          );
        }),
        for (final (key, label) in const [('h264', 'H.264'), ('vp9', 'VP9'), ('av1', 'AV1')])
          ListTile(
            dense: true,
            title: Text(tr('{0} hardware decoding', [label])),
            trailing: Builder(builder: (context) {
              final status = controller.decodeStates[key] ?? const DecoderStatus.unverified();
              return Text(status.label,
                  style: TextStyle(
                      color: status.isVerified ? colors.primary : colors.onSurfaceVariant));
            }),
          ),
        if (Platform.isWindows) ...[
          _extension(context, 'VP9 Video Extensions', info.vp9Extension,
              'https://apps.microsoft.com/detail/9n4d0msmp0pt'),
          _extension(context, 'AV1 Video Extension', info.av1Extension,
              'https://apps.microsoft.com/detail/9mvzqvxjbq9v'),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 4, 16, 12),
            child: Text(
                tr("Status updates only after a matching codec actually plays. Store extensions are Windows Media Foundation components. Lumtub doesn't need them, and they can't give hardware decoding to unsupported graphics cards."),
                style: _note(context)),
          ),
        ] else
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 4, 16, 12),
            child: Text(tr('The status updates only after a video in that format has played.'),
                style: _note(context)),
          ),
      ],
    );
  }

  Widget _extension(BuildContext context, String title, ExtensionStatus status, String storeUrl) {
    final colors = context.colors;
    return ListTile(
      dense: true,
      title: Text(title),
      trailing: switch (status) {
        ExtensionStatus.missing => TextButton(
            onPressed: () => controller.openStore(storeUrl), child: Text(tr('View in Store'))),
        ExtensionStatus.present => Text(tr('Installed'), style: TextStyle(color: colors.primary)),
        ExtensionStatus.unknown =>
          Text(tr('Not verified yet'), style: TextStyle(color: colors.onSurfaceVariant)),
      },
    );
  }
}

class _AdvancedOptions extends StatelessWidget {
  const _AdvancedOptions({required this.settings, required this.onReset});
  final PlayerSettings settings;
  final VoidCallback onReset;

  @override
  Widget build(BuildContext context) {
    Widget option(String name, String value, String description, String applies) => ListTile(
          dense: true,
          title: Text(name, style: const TextStyle(fontFamily: 'monospace')),
          subtitle: Text(tr('{0} · takes effect {1}', [description, applies])),
          trailing:
              Text(value, style: TextStyle(color: context.colors.primary, fontFamily: 'monospace')),
        );
    return ExpansionTile(
      key: const PageStorageKey('expand:mpv'),
      leading: Icon(AppIcons.slidersHorizontal),
      title: Text(tr('Advanced libmpv options'), style: Theme.of(context).textTheme.titleMedium),
      subtitle: Text(tr('See the options passed to libmpv, or restore defaults'),
          style: _subtitle(context)),
      children: [
        option('hwdec', settings.hwdec, tr('Hardware decoding method'), tr('Next segment')),
        option('scale', settings.scale, tr('Video scaling algorithm'), tr('Immediately')),
        option('deband', settings.deband ? 'yes' : 'no', tr('Debanding'), tr('Immediately')),
        option('interpolation', settings.interpolation ? 'yes' : 'no', tr('Frame interpolation'),
            tr('Next segment')),
        option(
            'hwdec-codecs', defaultHwdecCodecs, tr('Hardware-decoded codecs'), tr('Next segment')),
        option('vd-lavc-dr', settings.directRendering, tr('Decode directly to video memory'),
            tr('Next segment')),
        option('video-sync', settings.videoSync.mpvValue, tr('Video sync'), tr('Immediately')),
        option('autosync', settings.autosync == 0 ? 'no' : '${settings.autosync}', tr('Auto sync'),
            tr('Immediately')),
        option('af', settings.audioFilter.isEmpty ? tr('(None)') : settings.audioFilter,
            tr('Audio filter'), tr('Immediately')),
        for (final (key, value) in settings.customOptions.entries.map((e) => (e.key, e.value)))
          option(key, value, tr('Custom options'), tr('Immediately or next video')),
        option('cache', settings.cacheMode, tr('Network cache mode'), tr('Immediately')),
        option('cache-secs', '${settings.cacheSeconds}', tr('Cache read-ahead time'),
            tr('Immediately')),
        option('demuxer-max-bytes', '${settings.cacheMemoryMb}MiB', tr('Cache memory limit'),
            tr('Immediately')),
        option('volume-max', '${settings.volumeMax}', tr('Max volume'), tr('Immediately')),
        option('audio-device', settings.audioDevice, tr('Audio output device'), tr('Immediately')),
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 4, 16, 16),
            child: OutlinedButton.icon(
                onPressed: onReset,
                icon: Icon(AppIcons.arrowCounterClockwise),
                label: Text(tr('Restore all player defaults'))),
          ),
        ),
      ],
    );
  }
}

Future<void> _pickAudioFilter(BuildContext context, AppController controller) async {
  const custom = '\u0000custom';
  final current = controller.settings.audioFilter;
  final preset = audioFilterPresets.any((p) => p.$1 == current);
  final chosen = await showAppDialog<String>(
    context: context,
    builder: (context) => SelectDialog<String>(
      title: tr('Volume normalization'),
      value: preset ? current : custom,
      values: [
        ...audioFilterPresets,
        (custom, preset ? tr('Custom') : tr('Custom: {0}', [current]))
      ],
    ),
  );
  if (chosen == null || !context.mounted) return;
  if (chosen != custom) {
    await controller.saveSettings(controller.settings.copyWith(audioFilter: chosen));
    return;
  }
  final text = await showAppDialog<String>(
    context: context,
    builder: (context) => TextEditDialog(
        title: tr('Custom audio filter'),
        initialText: preset ? '' : current,
        hintText: tr('e.g. loudnorm=I=-14:LRA=7:TP=-2'),
        monospace: true),
  );
  if (text != null) {
    await controller.saveSettings(
        controller.settings.copyWith(audioFilter: text.trim().replaceAll(RegExp(r'[\r\n]'), '')));
  }
}

Future<void> editRelayServer(BuildContext context, AppController controller, RelayKind kind) async {
  final piped = kind == RelayKind.piped;
  final text = await showAppDialog<String>(
    context: context,
    builder: (context) => TextEditDialog(
      title: piped ? tr('Piped servers') : tr('Invidious instance'),
      initialText: piped ? controller.settings.pipedServer : controller.settings.invidiousServer,
      hintText:
          piped ? tr('e.g. https://pipedapi.kavin.rocks') : tr('For example https://yewtu.be'),
      helper: (text) {
        final colors = context.colors;
        final server = normalizePipedServer(text);
        return Text(
            server == null
                ? (piped
                    ? tr('Enter the Piped API address (https://…)')
                    : tr('Enter the Invidious instance address (https://…)'))
                : tr('Will use {0}', [server]),
            style: TextStyle(fontSize: 12, color: server == null ? colors.error : colors.outline));
      },
    ),
  );
  final server = text == null ? null : normalizePipedServer(text);
  if (server == null) return;
  final settings = controller.settings;
  await controller.saveSettings(piped
      ? settings.copyWith(playbackSource: PlaybackSource.pipedCustom, pipedServer: server)
      : settings.copyWith(playbackSource: PlaybackSource.invidiousCustom, invidiousServer: server));
}

Future<void> _clearLocalData(BuildContext context, AppController controller) async {
  final chosen = await showAppDialog<Set<LocalData>>(
      context: context, builder: (context) => const _ClearDataDialog());
  if (chosen == null || chosen.isEmpty) return;
  await controller.clearLocalData(chosen);
}

class _ClearDataDialog extends StatefulWidget {
  const _ClearDataDialog();

  @override
  State<_ClearDataDialog> createState() => _ClearDataDialogState();
}

class _ClearDataDialogState extends State<_ClearDataDialog> {
  // What leaves no settings to redo is chosen to start with.
  final _chosen = {
    LocalData.history,
    LocalData.progress,
    LocalData.recommendations,
    LocalData.cache
  };

  @override
  Widget build(BuildContext context) => AlertDialog(
        title: Text(tr('Clear local data')),
        content: SizedBox(
          width: dialogWidth(context, 420),
          child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                for (final kind in LocalData.values)
                  CheckboxListTile(
                    dense: true,
                    contentPadding: EdgeInsets.zero,
                    value: _chosen.contains(kind),
                    title: Text(kind.label),
                    onChanged: (v) =>
                        setState(() => v ?? false ? _chosen.add(kind) : _chosen.remove(kind)),
                  ),
                const SizedBox(height: 8),
                Text(
                    tr("Only data on this computer is removed; your YouTube account isn't affected. Favorites, playlists and followed channels are kept."),
                    style: TextStyle(fontSize: 12, color: context.colors.outline)),
              ]),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
            style: FilledButton.styleFrom(
                backgroundColor: context.colors.error, foregroundColor: context.colors.onError),
            onPressed: _chosen.isEmpty ? null : () => Navigator.pop(context, {..._chosen}),
            child: Text(tr('Clear')),
          ),
        ],
      );
}

Future<String?> _editDnsUrl(BuildContext context, String current) async {
  final text = await showAppDialog<String>(
    context: context,
    builder: (context) => TextEditDialog(
      title: tr('Custom DoH address'),
      initialText: current,
      hintText: tr('e.g. https://dns.example.com/dns-query'),
      helper: (text) {
        final colors = context.colors;
        final url = DnsServer.normalize(text);
        return Text(
            url == null
                ? tr('Enter a DoH address starting with https://')
                : tr('Will use {0}', [url]),
            style: TextStyle(fontSize: 12, color: url == null ? colors.error : colors.outline));
      },
    ),
  );
  return text == null ? null : DnsServer.normalize(text);
}

/// Looks www.youtube.com up over [server] and says how it went.
Future<void> _showTlsSeen(BuildContext context) => showAppDialog<void>(
      context: context,
      builder: (context) {
        final seen = NativeCore.tlsSeen();
        final colors = context.colors;
        return AlertDialog(
          title: Text(tr('Key exchange by site')),
          content: SizedBox(
            width: dialogWidth(context, 480),
            child: seen.isEmpty
                ? Text(tr('No HTTPS connection yet since Lumtub started'))
                : ListView(
                    shrinkWrap: true,
                    children: [
                      for (final site in seen)
                        ListTile(
                          dense: true,
                          contentPadding: EdgeInsets.zero,
                          leading: Icon(site.postQuantum ? AppIcons.lockSimple : AppIcons.lockOpen,
                              size: 18, color: site.postQuantum ? colors.primary : colors.outline),
                          title: Text(site.host),
                          subtitle: Text(site.postQuantum
                              ? tr('{0}, post-quantum', [site.group])
                              : tr('{0}, not post-quantum', [site.group])),
                        ),
                    ],
                  ),
          ),
          actions: [
            TextButton(onPressed: () => Navigator.of(context).pop(), child: Text(tr('Close')))
          ],
        );
      },
    );

Future<void> _testDns(BuildContext context, DnsServer server) async {
  final messenger = ScaffoldMessenger.of(context);
  messenger.showSnackBar(SnackBar(
      content: Text(tr('Testing {0}…', [server.name])), duration: const Duration(seconds: 10)));
  final result = await testDnsServer(server);
  messenger.hideCurrentSnackBar();
  messenger.showSnackBar(SnackBar(
    content: Text(result.ok
        ? tr('{0} works: www.youtube.com → {1} in {2} ms',
            [server.name, result.addresses.take(2).join(tr(', ')), result.milliseconds])
        : tr("Can't reach {0} right now ({1}); the system DNS is used meanwhile",
            [server.name, result.error])),
    duration: const Duration(seconds: 6),
  ));
}

Future<void> _editProxy(BuildContext context, AppController controller) async {
  final text = await showAppDialog<String>(
    context: context,
    builder: (context) => TextEditDialog(
      title: tr('Proxy address'),
      initialText: controller.settings.proxyAddress,
      hintText: tr('e.g. 127.0.0.1:7890 or socks5://127.0.0.1:7891'),
      helper: (text) {
        final colors = context.colors;
        final address = NetworkProxy.normalize(text);
        return Text(
          address == null
              ? tr('Enter host:port, optionally prefixed with http:// or socks5://')
              : tr('Will use {0}{1}', [
                  address,
                  address.startsWith('http://')
                      ? ''
                      : tr(". Video streams only support HTTP proxies, so they'll connect directly")
                ]),
          style: TextStyle(fontSize: 12, color: address == null ? colors.error : colors.outline),
        );
      },
    ),
  );
  final address = text == null ? null : NetworkProxy.normalize(text);
  if (address != null) {
    await controller.saveSettings(
        controller.settings.copyWith(proxyMode: ProxyMode.custom, proxyAddress: address));
  }
}

Future<void> _editMpvConf(BuildContext context, AppController controller) async {
  final text = await showAppDialog<String>(
    context: context,
    builder: (context) => TextEditDialog(
      title: tr('Custom mpv options'),
      initialText: controller.settings.mpvConf,
      hintText: tr(
          '# One per line, same as mpv.conf\ndemuxer-readahead-secs=20\nhwdec-codecs = h264,vc1,hevc,vp8,vp9,av1,prores,ffv1\nvd-lavc-dr = auto'),
      monospace: true,
      maxLines: 14,
      helper: (text) {
        final (options, rejected) = parseMpvConf(text);
        final colors = context.colors;
        return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(
              tr('{0} options available, applied after other settings. Some take effect on the next video or after restart.',
                  [options.length]),
              style: TextStyle(fontSize: 12, color: colors.outline)),
          for (final (line, reason) in rejected)
            Text(tr("Won't apply: {0} ({1})", [line, reason]),
                style: TextStyle(fontSize: 12, color: colors.error)),
        ]);
      },
    ),
  );
  if (text != null) await controller.saveSettings(controller.settings.copyWith(mpvConf: text));
}

TextStyle _subtitle(BuildContext context) =>
    Theme.of(context).textTheme.labelMedium!.copyWith(color: context.colors.outline);

/// Linux on Wayland: draw the window through XWayland from the next start,
/// so it can stay on top and picture in picture can be placed.
class _X11ModeSwitch extends StatefulWidget {
  const _X11ModeSwitch({required this.controller, required this.data});

  final AppController controller;
  final Directory data;

  @override
  State<_X11ModeSwitch> createState() => _X11ModeSwitchState();
}

class _X11ModeSwitchState extends State<_X11ModeSwitch> {
  bool _on = false;

  @override
  void initState() {
    super.initState();
    unawaited(AppWindow.x11Marker(widget.data).exists().then((on) {
      if (mounted && on != _on) setState(() => _on = on);
    }));
  }

  Future<void> _set(bool on) async {
    final marker = AppWindow.x11Marker(widget.data);
    try {
      if (on) {
        await marker.writeAsString('');
      } else if (await marker.exists()) {
        await marker.delete();
      }
    } catch (_) {
      return;
    }
    if (!mounted) return;
    setState(() => _on = on);
    final restart = await confirmDialog(context,
        title: tr('Takes effect after a restart'),
        content: tr('Lumtub uses the new display mode after it restarts. Restart now?'),
        confirm: tr('Restart now'));
    if (restart) await widget.controller.restart();
  }

  @override
  Widget build(BuildContext context) => SwitchItem(
        title: tr('X11 compatibility mode'),
        subtitle: tr(
            'Draws the window through XWayland so pinning and picture in picture stay on top; may look slightly blurry with display scaling'),
        leading: Icon(AppIcons.layout),
        value: _on,
        onChanged: (v) => unawaited(_set(v)),
      );
}

/// The keys of two opposite actions, as `← / →`.
String _keysOf(AppPreferences prefs, PlayerAction a, PlayerAction b) {
  final keys = shortcutKeys(prefs.shortcutKeys);
  return [
    for (final action in [a, b]) keys[action]!.map((k) => k.label).join(', ')
  ].where((k) => k.isNotEmpty).join(' / ');
}

/// When the block lists in use were changed, and the downloaded ones a
/// restart brings in.
String _blockListsVersion(AppController controller) {
  String day(int seconds) {
    final t = DateTime.fromMillisecondsSinceEpoch(seconds * 1000).toLocal();
    return '${t.year}-${t.month.toString().padLeft(2, '0')}-${t.day.toString().padLeft(2, '0')}';
  }

  final now = BlockLists.instance.version;
  final waiting = controller.blockListUpdates?.waiting;
  final current = now > 0 ? day(now) : '?';
  return waiting != null
      ? tr('Lists of {0}; those of {1} are used after a restart', [current, day(waiting)])
      : tr('Lists of {0}', [current]);
}
