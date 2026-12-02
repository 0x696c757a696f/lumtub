import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:media_kit/media_kit.dart';

import '../app/app_controller.dart';
import '../device.dart';
import '../l10n/l10n.dart';
import '../models.dart' show SubtitleKind, SubtitleOption;
import '../player_settings.dart' show SubtitleLanguage, interfaceTranslationLanguage;
import '../subtitle_translation.dart';
import '../translation.dart' show TranslationException;
import 'app_icons.dart';
import 'common.dart' show ErrorBanner, LeavesByKeys, textGrowth;
import 'haptics.dart';
import 'learning/learning_page.dart';
import 'learning/learning_style.dart';
import 'pages/translation_settings_page.dart' show openTranslationSettings;
import 'player_panel.dart';
import 'subtitle_list_panel.dart';
import 'theme.dart';

/// The player's 字幕 panel: the main subtitle and the one shown above it
/// (双语字幕). A choice applies immediately and the panel stays open; a
/// track active on one side shows a swap hint on the other and tapping it
/// swaps the two sides.
Future<void> showSubtitlePanel(
  BuildContext context,
  AppController controller,
  Player player, {
  required VoidCallback onSettings,
  VoidCallback? onList,
}) =>
    showPlayerPanel(
      context,
      title: tr('Subtitles'),
      width: Device.tv ? 680 : 580,
      actions: [
        PanelAction(
          icon: AppIcons.textAlignLeft,
          label: tr('Subtitle list'),
          onPressed: (panel) {
            Navigator.of(panel).pop();
            onList != null ? onList() : unawaited(showSubtitleList(context, controller, player));
          },
        ),
        PanelAction(
          icon: AppIcons.slidersHorizontal,
          label: tr('Subtitle settings'),
          onPressed: (panel) {
            Navigator.of(panel).pop();
            onSettings();
          },
        ),
      ],
      builder: (context) => _SubtitlePanel(controller: controller, player: player),
    );

class _SubtitlePanel extends StatefulWidget {
  const _SubtitlePanel({required this.controller, required this.player});

  final AppController controller;
  final Player player;

  @override
  State<_SubtitlePanel> createState() => _SubtitlePanelState();
}

/// One row: an option the video offers, or a track already in the player.
typedef _Choice = ({
  String key,
  String label,
  String? detail,
  SubtitleOption? option,
  SubtitleTrack? track,
});

class _SubtitlePanelState extends State<_SubtitlePanel> {
  String _query = '';
  bool _allLanguages = false;

  /// Active tab when narrow screens or large text scales stack the two columns.
  bool _editingSecondary = false;

  /// The row being applied, per side.
  String? _busyMain;
  String? _busySecondary;

  /// The options shown, by row key, for swapping the two sides.
  var _options = <String, SubtitleOption>{};
  final _subscriptions = <StreamSubscription<Object?>>[];

  void _changed() {
    if (mounted) setState(() {});
  }

  @override
  void initState() {
    super.initState();
    _subscriptions.addAll(<StreamSubscription<Object?>>[
      widget.player.stream.track.listen((_) => _changed()),
      widget.player.stream.tracks.listen((_) => _changed()),
    ]);
    widget.controller.addListener(_changed);
    // The subtitle mpv chose by itself shows as chosen here too.
    unawaited(widget.controller.syncMainSubtitle());
  }

  @override
  void dispose() {
    for (final s in _subscriptions) {
      unawaited(s.cancel());
    }
    widget.controller.removeListener(_changed);
    super.dispose();
  }

  static bool _real(SubtitleTrack t) => t.id != 'auto' && t.id != 'no';

  _Choice _ofOption(SubtitleOption o) =>
      (key: 'o:${o.label}', label: o.label, detail: o.language, option: o, track: null);

  bool _matches(String text) => _query.isEmpty || text.toLowerCase().contains(_query);

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    final player = widget.player;
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final offered = controller.details?.subtitles ?? const <SubtitleOption>[];

    // The video's own language sits at the top, followed by interface, configured,
    // and system languages, each listed once.
    final spoken = originalSubtitle(offered, language: controller.details?.language);
    final chosen = controller.settings.subtitleLanguage;
    final second = controller.settings.secondaryTarget;
    final near = languageRows(offered, spoken, [
      (tr('Interface language'), interfaceTranslationLanguage),
      if (!controller.settings.subtitleOriginal && chosen != SubtitleLanguage.auto)
        (tr('First subtitle language'), chosen.translation),
      if (second != null) (tr('Second subtitle language'), second),
      (tr('System language'), SubtitleLanguage.systemTranslation),
    ]);
    final nearOptions = [for (final r in near) r.option];
    final labels = {for (final o in offered) o.label};
    final nearLabels = {for (final o in nearOptions) o.label};

    // libmpv's ytdl_hook names YouTube's automatic captions "xx-orig", which
    // correspond to the automatic subtitle listed in that language.
    SubtitleOption? listedAs(SubtitleTrack t) {
      final language = t.language ?? '';
      if (!language.endsWith('-orig')) return null;
      final code = language.substring(0, language.length - 5);
      return offered
          .where((o) => o.kind == SubtitleKind.automatic && o.language == code)
          .firstOrNull;
    }

    final others = <_Choice>[
      for (final t in player.state.tracks.subtitle)
        if (_real(t) &&
            !widget.controller.isSubtitleCopy(t.id) &&
            !labels.contains(t.title) &&
            !nearLabels.contains(t.title) &&
            listedAs(t) == null)
          (key: 't:${t.id}', label: _trackLabel(t), detail: null, option: null, track: t),
    ];

    final main = player.state.track.subtitle;
    final mainKey = !_real(main)
        ? 'off'
        : labels.contains(main.title) || nearLabels.contains(main.title)
            ? 'o:${main.title}'
            : listedAs(main) != null
                ? 'o:${listedAs(main)!.label}'
                : 't:${main.id}';
    final secondary = controller.secondarySubtitle;
    final loading = controller.secondaryLoading;
    final secondaryKey = secondary == null
        ? (loading == null ? 'off' : 'o:${loading.label}')
        : 'o:${secondary.label}';
    _options = <String, SubtitleOption>{
      for (final o in [...nearOptions, ...offered]) 'o:${o.label}': o,
    };

    bool listedAbove(SubtitleOption o) =>
        identical(o, spoken) || nearOptions.any((n) => identical(n, o));

    final searching = _query.isNotEmpty;
    final groups = <(String, List<_Choice>)>[
      if (others.isNotEmpty) (tr('Loaded'), others),
      (
        tr('From the video'),
        [
          for (final o in offered)
            if (o.kind == SubtitleKind.uploaded && (searching || !listedAbove(o))) _ofOption(o),
        ],
      ),
      (
        tr('Auto-generated'),
        [
          for (final o in offered)
            if (o.kind == SubtitleKind.automatic && (searching || !listedAbove(o))) _ofOption(o),
        ],
      ),
      (
        tr('Speech recognition'),
        [
          for (final o in offered)
            if (o.kind == SubtitleKind.speech && (searching || !listedAbove(o))) _ofOption(o),
        ],
      ),
    ];
    final translated = <_Choice>[
      for (final o in offered)
        if (o.kind == SubtitleKind.translated) _ofOption(o),
    ];

    Widget buildColumn({required bool primary, required bool showHeading}) {
      final busy =
          primary ? _busyMain : _busySecondary ?? (loading == null ? null : 'o:${loading.label}');
      final selected = busy ?? (primary ? mainKey : secondaryKey);
      final mine = primary ? mainKey : secondaryKey;
      final other = (primary ? _busySecondary : _busyMain) ?? (primary ? secondaryKey : mainKey);
      final sideTitle = primary ? tr('First subtitle') : tr('Second subtitle (above)');

      Widget row(_Choice choice, {IconData? icon}) {
        final isSelected = choice.key == selected;
        final swap = choice.key != 'off' && choice.key == other;
        final disabled = isSelected || _busyMain != null || _busySecondary != null;
        final otherSide = primary ? tr('Second subtitle') : tr('First subtitle');
        final semanticLabel = swap ? '${choice.label} ($sideTitle ↔ $otherSide)' : choice.label;

        return Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xs / 2),
          child: LearningFocusFrame(
            radius: context.controlRadius,
            child: Semantics(
              button: true,
              selected: isSelected,
              label: semanticLabel,
              child: Material(
                color: isSelected ? colors.secondaryContainer : Colors.transparent,
                shape: RoundedRectangleBorder(
                  borderRadius: context.controlRadius,
                  side: isSelected ? BorderSide(color: colors.outlineVariant) : BorderSide.none,
                ),
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: disabled
                      ? null
                      : () => swap
                          ? unawaited(_swap(choice, primary: primary, mine: mine))
                          : unawaited(_choose(choice, primary: primary)),
                  child: ConstrainedBox(
                    constraints: BoxConstraints(minHeight: tv ? 48 : 38),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
                      child: Row(
                        children: [
                          if (icon != null) ...[
                            Icon(
                              icon,
                              size: tv ? 20 : 16,
                              color: isSelected
                                  ? colors.primary
                                  : swap
                                      ? colors.onSurfaceVariant
                                      : colors.onSurfaceVariant,
                            ),
                            const SizedBox(width: Space.s),
                          ],
                          Expanded(
                            child: Text(
                              choice.label,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style:
                                  (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
                                color: isSelected
                                    ? colors.onSecondaryContainer
                                    : swap
                                        ? colors.onSurfaceVariant
                                        : colors.onSurface,
                                fontWeight: isSelected ? FontWeight.w600 : FontWeight.w400,
                              ),
                            ),
                          ),
                          const SizedBox(width: Space.s),
                          if (busy == choice.key)
                            const SizedBox(
                              width: 16,
                              height: 16,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          else if (isSelected)
                            Icon(AppIcons.check, size: tv ? 20 : 18, color: colors.primary)
                          else if (swap)
                            Icon(
                              AppIcons.arrowsLeftRight,
                              size: tv ? 18 : 15,
                              color: colors.onSurfaceVariant,
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      }

      Widget heading(String text) => Padding(
            padding: const EdgeInsets.fromLTRB(Space.l, Space.m, Space.l, Space.xs),
            child: Semantics(
              header: true,
              child: Text(
                text,
                style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant),
              ),
            ),
          );

      final visible = <(String, List<_Choice>)>[
        // mpv's own tracks are not offered as the secondary subtitle.
        for (final (title, rows)
            in primary ? groups : groups.where((g) => !identical(g.$2, others)))
          if (rows.where((c) => _matches('${c.label} ${c.detail ?? ''}')).toList() case final shown
              when shown.isNotEmpty)
            (title, shown),
      ];
      final shownTranslated =
          translated.where((c) => _matches('${c.label} ${c.detail ?? ''}')).toList();

      return FocusTraversalGroup(
        policy: ReadingOrderTraversalPolicy(),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (showHeading)
              Padding(
                padding: const EdgeInsets.fromLTRB(Space.l, Space.xs, Space.l, Space.s),
                child: Semantics(
                  header: true,
                  child: Text(
                    sideTitle,
                    style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
              ),
            Expanded(
              child: ListView(
                padding: const EdgeInsets.only(bottom: Space.m),
                children: [
                  row(
                    (key: 'off', label: tr('Close'), detail: null, option: null, track: null),
                    icon: AppIcons.prohibitFill,
                  ),
                  if (spoken != null && !searching)
                    row(
                      (
                        key: 'o:${spoken.label}',
                        label: tr('Original: {0}', [spoken.label]),
                        detail: null,
                        option: spoken,
                        track: null,
                      ),
                      icon: AppIcons.userSound,
                    ),
                  if (!searching)
                    for (final r in near)
                      row(
                        (
                          key: 'o:${r.option.label}',
                          label: r.option.kind != SubtitleKind.translated
                              ? tr('{0}: {1}', [r.name, r.option.label])
                              : switch (controller.subtitleTranslatorName(r.option)) {
                                  final service? =>
                                    tr('{0}: {1} ({2})', [r.name, r.language.label, service]),
                                  null => tr(
                                      '{0}: {1} (YouTube translation)', [r.name, r.language.label]),
                                },
                          detail: null,
                          option: r.option,
                          track: null,
                        ),
                        icon: r.option.kind == SubtitleKind.translated
                            ? AppIcons.translate
                            : AppIcons.subtitles,
                      ),
                  for (final (title, rows) in visible) ...[
                    heading(title),
                    for (final c in rows) row(c),
                  ],
                  if (shownTranslated.isNotEmpty) ...[
                    if (searching || _allLanguages) ...[
                      heading(
                        switch (controller.subtitleTranslatorName(shownTranslated.first.option!)) {
                          final service? => tr('{0}: {1}', [tr('Auto-translated'), service]),
                          null => tr('YouTube auto-translate'),
                        },
                      ),
                      for (final c in shownTranslated) row(c),
                    ] else
                      Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: Space.l,
                          vertical: Space.xs,
                        ),
                        child: LearningFocusFrame(
                          child: OutlinedButton.icon(
                            style: tv
                                ? OutlinedButton.styleFrom(minimumSize: const Size(0, 48))
                                : null,
                            onPressed: () {
                              Haptics.select();
                              setState(() => _allLanguages = true);
                            },
                            icon: Icon(AppIcons.caretDown, size: 18),
                            label: Text(tr('More languages ({0})', [shownTranslated.length])),
                          ),
                        ),
                      ),
                  ],
                  if (searching && visible.isEmpty && shownTranslated.isEmpty)
                    Padding(
                      padding: const EdgeInsets.all(Space.xl),
                      child: Center(
                        child: Text(
                          tr('No matching languages'),
                          style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      );
    }

    final pad = tv ? Space.l : Space.m;
    return FocusTraversalGroup(
      policy: ReadingOrderTraversalPolicy(),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (offered.length > 6)
            Padding(
              padding: EdgeInsets.fromLTRB(pad, 0, pad, Space.s),
              child: LeavesByKeys(
                child: TextField(
                  decoration: InputDecoration(
                    isDense: !tv,
                    prefixIcon: Icon(AppIcons.magnifyingGlass, size: 20),
                    hintText: tr('Search language, e.g. Chinese, ja'),
                  ),
                  onChanged: (v) => setState(() => _query = v.trim().toLowerCase()),
                ),
              ),
            ),
          if (offered.isEmpty && others.isEmpty)
            Expanded(
              child: Center(
                child: controller.loadingDetails
                    ? Text(
                        tr('Reading the subtitle list…'),
                        style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant),
                      )
                    : SpeechOffer(controller: controller, onDone: () => setState(() {})),
              ),
            )
          else
            Expanded(
              child: LayoutBuilder(
                builder: (context, constraints) {
                  final singleColumn =
                      phone || constraints.maxWidth < 460 * math.min(textGrowth(context), 1.35);
                  if (singleColumn) {
                    return Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Padding(
                          padding: EdgeInsets.fromLTRB(pad, 0, pad, Space.s),
                          child: _PanelSideTabs(
                            secondary: _editingSecondary,
                            onChanged: (value) {
                              Haptics.select();
                              setState(() => _editingSecondary = value);
                            },
                          ),
                        ),
                        Expanded(
                          child: buildColumn(primary: !_editingSecondary, showHeading: false),
                        ),
                      ],
                    );
                  }
                  return Row(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Expanded(child: buildColumn(primary: true, showHeading: true)),
                      VerticalDivider(width: 1, color: colors.outlineVariant),
                      Expanded(child: buildColumn(primary: false, showHeading: true)),
                    ],
                  );
                },
              ),
            ),
          if (offered.isNotEmpty || others.isNotEmpty) ...[
            Divider(height: 1, color: colors.outlineVariant),
            LearningSwitches(controller: controller),
          ],
        ],
      ),
    );
  }

  Future<void> _choose(_Choice choice, {required bool primary}) async {
    Haptics.select();
    setState(() => primary ? _busyMain = choice.key : _busySecondary = choice.key);
    try {
      final controller = widget.controller;
      if (primary) {
        if (choice.key == 'off') {
          await widget.player.setSubtitleTrack(SubtitleTrack.no());
        } else if (choice.track != null) {
          await widget.player.setSubtitleTrack(choice.track!);
        } else {
          await controller.showSubtitle(choice.option!);
        }
      } else {
        await controller.setSecondarySubtitle(choice.option);
      }
      // A track mpv loaded itself has no option to remember by.
      if (choice.key == 'off' || choice.option != null) {
        await controller.rememberSubtitleChoice(primary: primary, option: choice.option);
      }
    } finally {
      if (mounted) setState(() => primary ? _busyMain = null : _busySecondary = null);
    }
  }

  /// Puts [choice], the other side's subtitle, on this side and this side's
  /// subtitle ([mine]) on the other. mpv shows a track on one side only, so
  /// the second subtitle is cleared first.
  Future<void> _swap(_Choice choice, {required bool primary, required String mine}) async {
    Haptics.select();
    final controller = widget.controller;
    final player = widget.player;
    final current = _options[mine];
    setState(() {
      _busyMain = primary ? choice.key : mine;
      _busySecondary = primary ? mine : choice.key;
    });
    try {
      await controller.setSecondarySubtitle(null);
      final main = primary ? choice.option : current;
      if (main == null) {
        await player.setSubtitleTrack(SubtitleTrack.no());
      } else {
        await controller.showSubtitle(main);
      }
      final second = primary ? current : choice.option;
      if (second != null) await controller.setSecondarySubtitle(second);
    } finally {
      if (mounted) setState(() => _busyMain = _busySecondary = null);
    }
  }

  static String _trackLabel(SubtitleTrack t) {
    final parts = <String>[
      if (t.title != null && t.title!.isNotEmpty) t.title!,
      if (t.language != null && t.language!.isNotEmpty) t.language!,
    ];
    return parts.isEmpty ? tr('Track {0}', [t.id]) : parts.join(' · ');
  }
}

/// Switches between primary and secondary track lists on narrow screens or
/// enlarged text sizes where two columns would squeeze language labels.
class _PanelSideTabs extends StatelessWidget {
  const _PanelSideTabs({required this.secondary, required this.onChanged});

  final bool secondary;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;

    Widget tab({required bool value, required String label}) {
      final selected = secondary == value;
      return Expanded(
        child: LearningFocusFrame(
          radius: context.controlRadius,
          child: Semantics(
            button: true,
            selected: selected,
            label: label,
            child: Material(
              color: selected ? colors.onSurface : colors.surfaceContainerLow,
              shape: RoundedRectangleBorder(
                borderRadius: context.controlRadius,
                side: BorderSide(color: selected ? colors.onSurface : colors.outlineVariant),
              ),
              clipBehavior: Clip.antiAlias,
              child: InkWell(
                onTap: () => onChanged(value),
                child: ConstrainedBox(
                  constraints: BoxConstraints(minHeight: tv ? 48 : 38),
                  child: Center(
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xs),
                      child: Text(
                        label,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        textAlign: TextAlign.center,
                        style: (tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
                          color: selected ? colors.surface : colors.onSurface,
                          fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    }

    return Row(
      children: [
        tab(value: false, label: tr('First subtitle')),
        const SizedBox(width: Space.s),
        tab(value: true, label: tr('Second subtitle (above)')),
      ],
    );
  }
}

/// 这个视频没有字幕, with 语音识别 to make some: progress while it runs, and
/// the way to its settings when it is not set up.
class SpeechOffer extends StatefulWidget {
  const SpeechOffer({super.key, required this.controller, this.onDone, this.message});

  final AppController controller;
  final VoidCallback? onDone;

  /// What is said above the button; 这个视频没有字幕 when null.
  final String? message;

  @override
  State<SpeechOffer> createState() => _SpeechOfferState();
}

class _SpeechOfferState extends State<SpeechOffer> {
  String? _error;

  Future<void> _run() async {
    setState(() => _error = null);
    try {
      await widget.controller.recognizeSpeech();
      widget.onDone?.call();
    } catch (e) {
      if (mounted) {
        setState(() => _error = e is TranslationException ? e.message : '$e');
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    final colors = context.colors;
    final tv = Device.tv;
    return Padding(
      padding: const EdgeInsets.all(Space.xl),
      child: ValueListenableBuilder(
        valueListenable: controller.speechJob,
        builder: (context, job, _) {
          final mine = job != null && job.videoId == controller.playing?.id;
          return Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                widget.message ?? tr('This video has no subtitles'),
                textAlign: TextAlign.center,
                style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
                  color: colors.onSurfaceVariant,
                ),
              ),
              const SizedBox(height: Space.m),
              if (mine) ...[
                ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 240),
                  child: LinearProgressIndicator(
                    value: job.total == 0 ? null : job.done / job.total,
                  ),
                ),
                const SizedBox(height: Space.s),
                Text(
                  job.total > 1 ? '${job.stage} ${job.done} / ${job.total}' : job.stage,
                  style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                ),
              ] else if (controller.canRecognizeSpeech)
                LearningFocusFrame(
                  child: FilledButton.tonalIcon(
                    style: tv ? FilledButton.styleFrom(minimumSize: const Size(0, 50)) : null,
                    onPressed: job == null ? () => unawaited(_run()) : null,
                    icon: Icon(AppIcons.waveform, size: 18),
                    label: Text(tr('Make subtitles with speech recognition')),
                  ),
                )
              else ...[
                Text(
                  tr(
                    "Speech recognition sends this video's audio to the service you set up under Translation & AI (such as Groq or OpenAI) and makes timed subtitles.",
                  ),
                  textAlign: TextAlign.center,
                  style: context.text.bodySmall?.copyWith(
                    color: colors.onSurfaceVariant,
                    height: 1.5,
                  ),
                ),
                const SizedBox(height: Space.s),
                LearningFocusFrame(
                  child: TextButton.icon(
                    style: tv ? TextButton.styleFrom(minimumSize: const Size(0, 48)) : null,
                    onPressed: () async {
                      await openTranslationSettings(context, controller);
                      if (mounted) setState(() {});
                    },
                    icon: Icon(AppIcons.gear, size: 18),
                    label: Text(tr('Set up speech recognition')),
                  ),
                ),
              ],
              if (_error case final error? when !mine) ...[
                const SizedBox(height: Space.m),
                ErrorBanner(error, onRetry: controller.canRecognizeSpeech ? _run : null),
              ],
            ],
          );
        },
      ),
    );
  }
}

/// 学外语 in the subtitle panel: 每句说完暂停, 模糊翻译, and active dictionary
/// toggles, adapting between two columns and one column on phones or large text.
class LearningSwitches extends StatelessWidget {
  const LearningSwitches({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final settings = controller.settings;
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);

    Widget toggle(String title, String detail, bool value, ValueChanged<bool> onChanged) =>
        LearningFocusFrame(
          child: SwitchListTile(
            dense: !tv,
            contentPadding: const EdgeInsets.symmetric(horizontal: Space.m),
            title: Text(title, maxLines: 2, overflow: TextOverflow.ellipsis),
            subtitle: Text(
              detail,
              maxLines: 3,
              overflow: TextOverflow.ellipsis,
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
            value: value,
            onChanged: (on) {
              Haptics.select();
              onChanged(on);
            },
          ),
        );

    return LayoutBuilder(
      builder: (context, constraints) {
        final twoColumns =
            !phone && constraints.maxWidth >= 460 * math.min(textGrowth(context), 1.3);

        Widget pair(Widget a, Widget b) => twoColumns
            ? Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(child: a),
                  Expanded(child: b),
                ],
              )
            : Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [a, b],
              );

        return Padding(
          padding: const EdgeInsets.only(bottom: Space.xs),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(Space.m, Space.s, Space.m, Space.xs),
                child: Semantics(
                  header: true,
                  child: Text(
                    tr('Language learning'),
                    style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant),
                  ),
                ),
              ),
              pair(
                toggle(
                  tr('Pause after each line'),
                  tr('Playback pauses as each subtitle line ends.'),
                  settings.pauseEachLine,
                  (on) => unawaited(
                    controller.saveSettings(controller.settings.copyWith(pauseEachLine: on)),
                  ),
                ),
                toggle(
                  tr('Blur the translation'),
                  tr('Hover over the second subtitle or tap it to see it.'),
                  settings.blurSecondary,
                  (on) => unawaited(controller.setBlurSecondary(on)),
                ),
              ),
              if (controller.learningOn)
                ListenableBuilder(
                  listenable: controller.learning,
                  builder: (context, _) {
                    final learning = controller.learning;
                    if (learning.anyDictionary) {
                      final hardOnly = toggle(
                        tr('Hard words only'),
                        tr(
                          'Only the words you may miss by ear are shown; the others wait as gaps you can tap.',
                        ),
                        learning.hardWordsOnly,
                        (on) => unawaited(learning.setHardWordsOnly(on)),
                      );
                      return Column(
                        mainAxisSize: MainAxisSize.min,
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          if (learning.unlocked) hardOnly,
                          pair(
                            toggle(
                              tr('Pinyin and kana'),
                              tr('Above each Chinese or Japanese word. Tap any word to look it up.'),
                              learning.showPinyin,
                              (on) => unawaited(learning.setShowPinyin(on)),
                            ),
                            LearningFocusFrame(
                              child: ListTile(
                                dense: !tv,
                                contentPadding: const EdgeInsets.symmetric(horizontal: Space.m),
                                leading: Icon(AppIcons.bookOpenText, size: tv ? 22 : 20),
                                title: Text(tr('Vocabulary book')),
                                subtitle: Text(
                                  tr('{0} words', [learning.book?.wordCount ?? 0]),
                                  style: context.text.bodySmall?.copyWith(
                                    color: colors.onSurfaceVariant,
                                  ),
                                ),
                                onTap: () => unawaited(openVocabularyBook(context, controller)),
                              ),
                            ),
                          ),
                        ],
                      );
                    }
                    return LearningFocusFrame(
                      child: ListTile(
                        dense: !tv,
                        contentPadding: const EdgeInsets.symmetric(horizontal: Space.m),
                        leading: Icon(AppIcons.bookOpenText, size: tv ? 22 : 20),
                        title: Text(tr('Download a dictionary')),
                        subtitle: Text(
                          learning.licensed
                              ? tr('Nine languages, a few MB each, then everything works offline.')
                              : learningTrialOffer(),
                          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                        ),
                        onTap: () => unawaited(openLearningPage(context, controller)),
                      ),
                    );
                  },
                ),
            ],
          ),
        );
      },
    );
  }
}
