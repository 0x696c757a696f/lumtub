import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
import '../../thumbnail_cache.dart';
import '../../translation.dart';
import '../../wander/wander_controller.dart';
import '../../wander/wander_models.dart';
import '../app_icons.dart';
import '../common.dart';
import '../haptics.dart';
import '../pages/channel_page.dart' show ChannelAvatar;
import '../theme.dart';
import '../video_card.dart' show DurationBadge, WithVideoFacts;
import 'wander_collections_page.dart';
import 'wander_postcard.dart';

/// Wander (漫游) on the Explore page: one video at a time from collections
/// people made, picked at random by public rules, and only when asked.
/// There is no feed to scroll, nothing plays by itself, and a wander has an
/// end (docs/WANDER-REQUIREMENTS.md).
class WanderView extends StatefulWidget {
  const WanderView({super.key, required this.controller, required this.header});

  final AppController controller;

  /// The Explore page's heading, with the switch between its halves.
  final Widget header;

  /// The widest the Wander stage grows on desktop windows.
  static const maxWidth = 1160.0;

  @override
  State<WanderView> createState() => _WanderViewState();
}

class _WanderViewState extends State<WanderView> {
  WanderController? get wander => widget.controller.wander;

  WanderController? _watched;
  bool _wasLoaded = false;

  @override
  void initState() {
    super.initState();
    _watch();
  }

  /// The page below is built only once the collections are loaded, so it
  /// has to hear when that happens. Wander exists once the data folder is
  /// known, which may be after the page first shows.
  void _watch() {
    final wander = this.wander;
    if (wander == null || identical(wander, _watched)) return;
    _watched?.removeListener(_loadedChanged);
    _watched = wander..addListener(_loadedChanged);
    _wasLoaded = wander.loaded;
    if (!wander.loaded) unawaited(wander.load());
  }

  void _loadedChanged() {
    final loaded = _watched?.loaded ?? false;
    if (loaded == _wasLoaded || !mounted) return;
    setState(() => _wasLoaded = loaded);
    if (loaded && Device.tv) Device.focusFirstOnTv();
  }

  @override
  void dispose() {
    _watched?.removeListener(_loadedChanged);
    // Leaving the page ends the wander and forgets what came (W-N04).
    wander?.leave();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    _watch();
    final wander = this.wander;
    final tv = Device.tv;
    final horizontal = tv ? Space.xxl : AppStyle.pagePadding;
    return CustomScrollView(
      key: const PageStorageKey('wander'),
      slivers: [
        SliverToBoxAdapter(child: widget.header),
        if (wander == null || !wander.loaded)
          const SliverFillRemaining(
            hasScrollBody: false,
            child: Center(child: CircularProgressIndicator()),
          )
        else
          SliverToBoxAdapter(
            child: ListenableBuilder(
              listenable: wander,
              builder: (context, _) => Align(
                alignment: AlignmentDirectional.topCenter,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: WanderView.maxWidth),
                  child: Padding(
                    padding: EdgeInsets.fromLTRB(
                      horizontal,
                      0,
                      horizontal,
                      tv ? Space.huge : Space.xxxl,
                    ),
                    child: _WanderBody(controller: widget.controller, wander: wander),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

class _WanderBody extends StatelessWidget {
  const _WanderBody({required this.controller, required this.wander});

  final AppController controller;
  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final way = wander.way;
    final tv = Device.tv;
    final showFilters = way != WanderWay.daily && way != WanderWay.cinema;
    final stageKey = ValueKey(
      '${way.name}:${wander.state.name}:${wander.candidate?.videoId ?? ''}',
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (!tv) ...[
          Text(
            tr('Find good things you would never have searched for.'),
            style: context.text.bodyLarge?.copyWith(color: context.colors.onSurfaceVariant),
          ),
          const SizedBox(height: Space.l),
        ],
        FocusTraversalGroup(child: _WayBar(wander: wander)),
        SizedBox(height: tv ? Space.l : Space.m),
        FocusTraversalGroup(
          child: _ContextStrip(
            wander: wander,
            showFilters: showFilters,
          ),
        ),
        SizedBox(height: tv ? Space.xl : Space.l),
        FocusTraversalGroup(
          child: AnimatedSwitcher(
            duration: _motionDuration(context, 240),
            switchInCurve: Curves.easeOutCubic,
            switchOutCurve: Curves.easeInCubic,
            child: KeyedSubtree(
              key: stageKey,
              child: switch (way) {
                WanderWay.daily => _DailyStage(controller: controller, wander: wander),
                WanderWay.cinema => _CinemaStage(controller: controller, wander: wander),
                _ => _EncounterStage(controller: controller, wander: wander),
              },
            ),
          ),
        ),
        SizedBox(height: tv ? Space.xxl : Space.xl),
        FocusTraversalGroup(child: _FooterShelf(controller: controller)),
      ],
    );
  }
}

/// Destination pills for each [WanderWay]. Scrolls horizontally on phones and
/// TVs so the stage stays high on screen; wraps gently on desktop and tablets.
class _WayBar extends StatelessWidget {
  const _WayBar({required this.wander});

  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final horizontal = Device.tv || Device.phone(context);
    final items = [
      for (final w in WanderWay.values)
        _WayPill(
          way: w,
          selected: w == wander.way,
          onTap: () {
            Haptics.select();
            wander.setWay(w);
          },
        ),
    ];
    if (horizontal) {
      return SingleChildScrollView(
        key: const PageStorageKey('wander-ways'),
        scrollDirection: Axis.horizontal,
        padding: const EdgeInsets.symmetric(vertical: Space.xxs),
        child: Row(
          children: [
            for (final (i, item) in items.indexed) ...[
              if (i > 0) SizedBox(width: Device.tv ? Space.m : Space.s),
              item,
            ],
          ],
        ),
      );
    }
    return Wrap(spacing: Space.s, runSpacing: Space.s, children: items);
  }
}

class _WayPill extends StatelessWidget {
  const _WayPill({required this.way, required this.selected, required this.onTap});

  final WanderWay way;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final background = selected ? colors.onSurface : colors.surfaceContainerLow;
    final foreground = selected ? colors.surface : colors.onSurface;
    final borderColor = selected ? colors.onSurface : colors.outlineVariant;
    final labelStyle = (tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
      color: foreground,
      fontWeight: selected ? FontWeight.w700 : FontWeight.w600,
    );
    return _FocusFrame(
      borderRadius: context.controlRadius,
      onTap: onTap,
      semanticLabel: way.label,
      selected: selected,
      child: AnimatedContainer(
        duration: _motionDuration(context, 180),
        padding: EdgeInsets.symmetric(
          horizontal: tv ? Space.l : Space.m,
          vertical: tv ? Space.m : Space.s,
        ),
        decoration: BoxDecoration(
          color: background,
          borderRadius: context.controlRadius,
          border: Border.all(color: borderColor),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(_wayIcon(way), size: tv ? 22 : 18, color: foreground),
            const SizedBox(width: Space.s),
            Text(way.label, style: labelStyle),
          ],
        ),
      ),
    );
  }
}

/// Pairs the active way's one-line description with the explicit filters so
/// desktop keeps controls on a single quiet row instead of a tall stack.
class _ContextStrip extends StatelessWidget {
  const _ContextStrip({required this.wander, required this.showFilters});

  final WanderController wander;
  final bool showFilters;

  @override
  Widget build(BuildContext context) {
    final description = Text(
      wander.way.description,
      style: (Device.tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
        color: context.colors.onSurfaceVariant,
      ),
    );
    if (!showFilters) return description;
    final filters = _FilterBar(wander: wander);
    return LayoutBuilder(
      builder: (context, box) {
        final sideBySide =
            !Device.tv && !Device.phone(context) && box.maxWidth >= 880 * textGrowth(context);
        if (!sideBySide) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              description,
              const SizedBox(height: Space.m),
              filters,
            ],
          );
        }
        return Row(
          children: [
            Expanded(flex: 2, child: description),
            const SizedBox(width: Space.l),
            Flexible(
              flex: 3,
              child: Align(alignment: AlignmentDirectional.centerEnd, child: filters),
            ),
          ],
        );
      },
    );
  }
}

class _FilterBar extends StatelessWidget {
  const _FilterBar({required this.wander});

  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final topics = <String?>[null, ...wander.topics];
    final languages = <String?>[
      null,
      ...wander.languages,
      if (!wander.languages.contains('und')) 'und',
    ];
    final sources = <String?>[
      null,
      for (final id in WanderController.builtIn)
        if (!wander.disabledOfficial.contains(id) && wander.official[id] != null) id,
      for (final s in wander.sources)
        if (s.enabled) s.id,
    ];
    String sourceName(String id) =>
        wander.official[id]?.title ??
        wander.sources.where((s) => s.id == id).firstOrNull?.collection.title ??
        id;
    final fixedSource = switch (wander.way) {
      WanderWay.window || WanderWay.radio || WanderWay.bottles => true,
      _ => false,
    };
    return FilterFlow(
      spacing: Device.tv ? Space.m : Space.s,
      children: [
        OptionChip<String?>(
          icon: AppIcons.shapes,
          value: wander.topic,
          values: topics,
          label: (v) => v == null ? tr('All topics') : wanderTopicLabel(v),
          item: (v) => v == null ? tr('All topics') : wanderTopicLabel(v),
          changed: wander.topic != null,
          onSelected: wander.setTopic,
        ),
        OptionChip<String?>(
          icon: AppIcons.translate,
          value: wander.language,
          values: languages,
          label: (v) => v == null ? tr('All languages') : _languageName(v),
          item: (v) => v == null ? tr('All languages') : _languageName(v),
          changed: wander.language != null,
          onSelected: wander.setLanguage,
        ),
        if (!fixedSource)
          OptionChip<String?>(
            icon: AppIcons.stack,
            value: wander.source,
            values: sources,
            label: (v) => v == null ? tr('All collections') : sourceName(v),
            item: (v) => v == null ? tr('All collections') : sourceName(v),
            changed: wander.source != null,
            onSelected: wander.setSource,
          ),
        ActionChip(
          avatar: Icon(AppIcons.shuffle, size: 18),
          label: Text(wander.mode.label),
          tooltip: wander.mode.rule,
          onPressed: () => unawaited(_openModePanel(context, wander)),
        ),
      ],
    );
  }
}

Future<void> _openModePanel(BuildContext context, WanderController wander) {
  if (Device.tv) {
    return showDialog<void>(
      context: context,
      builder: (context) => _ModePanel(wander: wander),
    );
  }
  return showPanel<void>(context, (context) => _ModePanel(wander: wander));
}

class _EncounterStage extends StatelessWidget {
  const _EncounterStage({required this.controller, required this.wander});

  final AppController controller;
  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final candidate = wander.candidate;
    return switch (wander.state) {
      WanderState.idle => _StartStage(
          way: wander.way,
          mode: wander.mode,
          onStart: () => unawaited(wander.begin()),
        ),
      WanderState.loading => const _LoadingStage(),
      WanderState.ready when candidate != null => _CandidateCard(
          controller: controller,
          candidate: candidate,
          another: wander.way == WanderWay.radio || wander.mayChange
              ? () => unawaited(wander.another())
              : null,
          anotherLabel: wander.way == WanderWay.radio ? tr('Turn the dial') : tr('Meet another'),
          autofocusPlay: Device.tv,
        ),
      WanderState.exhausted => _NoteStage(
          icon: AppIcons.checkCircle,
          title: tr('You have met every video here once'),
          body: tr(
            'That was the whole pool for these choices. You can start again, or leave it here.',
          ),
          action: tr('Start again'),
          onAction: () => unawaited(wander.restart()),
        ),
      WanderState.empty => _NoteStage(
          icon: AppIcons.compass,
          title: tr('Nothing matches these choices'),
          body: wander.way == WanderWay.bottles
              ? tr(
                  'No drift bottles yet. Anyone can send one in on GitHub; it is added after a review.',
                )
              : tr('Nothing is loosened behind your back: change a filter, or add a collection.'),
          action: wander.way == WanderWay.bottles ? tr('Send a bottle') : null,
          onAction: wander.way == WanderWay.bottles
              ? () => unawaited(
                    openExternal(
                      'https://github.com/0x696c757a696f/lumtub/issues/new?template=wander_bottle.yml',
                    ),
                  )
              : null,
        ),
      _ => _NoteStage(
          icon: AppIcons.warningCircle,
          title: tr('Could not pick a video'),
          body: wander.error ?? '',
          action: tr('Try again'),
          onAction: () => unawaited(wander.restart()),
        ),
    };
  }
}

/// Before the first pick: a calm, framed invitation canvas so desktop feels
/// purposeful rather than empty, while keeping one explicit trigger (W-F02).
class _StartStage extends StatelessWidget {
  const _StartStage({required this.way, required this.mode, required this.onStart});

  final WanderWay way;
  final WanderMode mode;
  final VoidCallback onStart;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final actionLabel =
        way == WanderWay.radio ? tr('Switch on the radio') : tr('Take me somewhere');
    final button = FilledButton.icon(
      autofocus: tv,
      style: _primaryActionStyle(context),
      icon: Icon(way == WanderWay.radio ? AppIcons.radio : AppIcons.compass, size: tv ? 22 : 18),
      label: Text(actionLabel),
      onPressed: () {
        Haptics.select();
        onStart();
      },
    );
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: ClipRRect(
        borderRadius: context.cardRadius,
        child: LayoutBuilder(
          builder: (context, box) {
            final wide = !phone && box.maxWidth >= 720 * textGrowth(context);
            final emblem = _StageEmblem(way: way, compact: !wide);
            final copy = Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: wide ? CrossAxisAlignment.start : CrossAxisAlignment.center,
              children: [
                _TonalBadge(
                  icon: AppIcons.shuffle,
                  label: mode.label,
                ),
                const SizedBox(height: Space.m),
                Text(
                  way.label,
                  textAlign: wide ? TextAlign.start : TextAlign.center,
                  style: (tv ? context.text.displaySmall : context.text.headlineMedium)?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(height: Space.s),
                Text(
                  tr('There are still many good things in the world, waiting to meet you by chance.'),
                  textAlign: wide ? TextAlign.start : TextAlign.center,
                  style: (tv ? context.text.titleMedium : context.text.bodyLarge)?.copyWith(
                    color: colors.onSurfaceVariant,
                  ),
                ),
                SizedBox(height: tv ? Space.xl : Space.l),
                if (phone) SizedBox(width: double.infinity, child: button) else button,
              ],
            );
            if (!wide) {
              return Padding(
                padding: EdgeInsets.all(phone ? Space.l : Space.xl),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    emblem,
                    const SizedBox(height: Space.l),
                    copy,
                  ],
                ),
              );
            }
            return IntrinsicHeight(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(
                    flex: 5,
                    child: Container(
                      padding: EdgeInsets.all(tv ? Space.xxl : Space.xl),
                      decoration: BoxDecoration(
                        border: BorderDirectional(
                          end: BorderSide(color: colors.outlineVariant),
                        ),
                      ),
                      child: Center(child: emblem),
                    ),
                  ),
                  Expanded(
                    flex: 6,
                    child: Padding(
                      padding: EdgeInsets.all(tv ? Space.xxl : Space.xl),
                      child: Align(
                        alignment: AlignmentDirectional.centerStart,
                        child: copy,
                      ),
                    ),
                  ),
                ],
              ),
            );
          },
        ),
      ),
    );
  }
}

/// Decorative geometric emblem for the start stage. Uses only theme colours so
/// it adapts to every light, dark, high-contrast and skin palette.
class _StageEmblem extends StatelessWidget {
  const _StageEmblem({required this.way, required this.compact});

  final WanderWay way;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final size = compact ? 132.0 : (Device.tv ? 220.0 : 196.0);
    return ExcludeSemantics(
      child: SizedBox(
        width: size,
        height: size,
        child: Stack(
          alignment: Alignment.center,
          children: [
            Positioned.fill(
              child: CustomPaint(
                painter: _EmblemPainter(
                  accent: colors.primary,
                  line: colors.outlineVariant,
                  way: way,
                ),
              ),
            ),
            Container(
              width: size * 0.42,
              height: size * 0.42,
              decoration: BoxDecoration(
                color: colors.primaryContainer,
                shape: BoxShape.circle,
                border: Border.all(color: colors.primary.withValues(alpha: 0.35)),
              ),
              child: Icon(
                _wayIcon(way),
                size: size * 0.21,
                color: colors.onPrimaryContainer,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _EmblemPainter extends CustomPainter {
  const _EmblemPainter({required this.accent, required this.line, required this.way});

  final Color accent;
  final Color line;
  final WanderWay way;

  @override
  void paint(Canvas canvas, Size size) {
    final center = size.center(Offset.zero);
    final radius = size.shortestSide / 2;
    final ringPaint = Paint()
      ..color = line
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.2;
    final accentRing = Paint()
      ..color = accent.withValues(alpha: 0.25)
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.5;

    // Subtle concentric frame rings.
    canvas.drawCircle(center, radius * 0.94, ringPaint);
    canvas.drawCircle(center, radius * 0.72, accentRing);

    // Directional tick marks or radio arcs to give each way a quiet silhouette.
    final tickPaint = Paint()
      ..color = accent.withValues(alpha: 0.45)
      ..strokeWidth = 1.6
      ..strokeCap = StrokeCap.round;
    final count = way == WanderWay.radio ? 12 : 4;
    for (var i = 0; i < count; i++) {
      final angle = (math.pi * 2 / count) * i - math.pi / 2;
      final inner = radius * (way == WanderWay.radio ? 0.79 : 0.80);
      final outer = radius * 0.94;
      canvas.drawLine(
        center + Offset(math.cos(angle) * inner, math.sin(angle) * inner),
        center + Offset(math.cos(angle) * outer, math.sin(angle) * outer),
        tickPaint,
      );
    }
  }

  @override
  bool shouldRepaint(_EmblemPainter old) =>
      old.accent != accent || old.line != line || old.way != way;
}

class _LoadingStage extends StatelessWidget {
  const _LoadingStage();

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: const SizedBox(
        height: 280,
        child: Center(child: CircularProgressIndicator()),
      ),
    );
  }
}

class _NoteStage extends StatelessWidget {
  const _NoteStage({
    required this.icon,
    required this.title,
    required this.body,
    this.action,
    this.onAction,
  });

  final IconData icon;
  final String title;
  final String body;
  final String? action;
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Padding(
        padding: EdgeInsets.symmetric(
          horizontal: tv ? Space.xxl : Space.xl,
          vertical: tv ? Space.xxxl : Space.xxl,
        ),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 520),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Container(
                  width: tv ? 72 : 56,
                  height: tv ? 72 : 56,
                  decoration: BoxDecoration(
                    color: colors.secondaryContainer,
                    shape: BoxShape.circle,
                  ),
                  child: Icon(
                    icon,
                    size: tv ? 34 : 26,
                    color: colors.onSecondaryContainer,
                  ),
                ),
                const SizedBox(height: Space.l),
                Semantics(
                  header: true,
                  liveRegion: true,
                  child: Text(
                    title,
                    textAlign: TextAlign.center,
                    style: (tv ? context.text.headlineSmall : context.text.titleLarge)?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
                if (body.isNotEmpty) ...[
                  const SizedBox(height: Space.s),
                  Text(
                    body,
                    textAlign: TextAlign.center,
                    style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
                      color: colors.onSurfaceVariant,
                    ),
                  ),
                ],
                if (action != null && onAction != null) ...[
                  const SizedBox(height: Space.l),
                  FilledButton(
                    autofocus: tv,
                    style: _primaryActionStyle(context),
                    onPressed: onAction,
                    child: Text(action!),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// One video and why it is here: who chose it, from which collection, and
/// what they wrote (W-F04). Nothing plays until the user presses Play.
class _CandidateCard extends StatelessWidget {
  const _CandidateCard({
    required this.controller,
    required this.candidate,
    this.another,
    this.anotherLabel,
    this.autofocusPlay = false,
  });

  final AppController controller;
  final WanderCandidate candidate;
  final VoidCallback? another;
  final String? anotherLabel;
  final bool autofocusPlay;

  /// Narrower than this (scaled by text growth), the postcard stacks cleanly.
  static const _sideBySide = 780.0;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final entry = candidate.entry;
    final item = entry.item;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final tags = [
      ...candidate.languages.map(_languageName),
      ...candidate.topics.take(2).map(wanderTopicLabel),
      if (entry.publishedAt case final published?) '${published.year}',
    ];
    final note = candidate.note;
    // Only this video: the queue holds nothing after it, so the wander
    // does not roll on by itself (W-F02).
    void play() {
      Haptics.select();
      unawaited(controller.play(item, from: [item]));
    }

    final picture = _PostcardPicture(item: item, live: entry.live, onPlay: play);
    final details = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (entry.channel.isNotEmpty) ...[
          Row(
            children: [
              ChannelAvatar(
                name: entry.channel,
                radius: tv ? 18 : 14,
                channelId: entry.channelId.isEmpty ? null : entry.channelId,
              ),
              const SizedBox(width: Space.s),
              Expanded(
                child: Text(
                  entry.channel,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.m),
        ],
        Text(
          entry.title,
          style: (tv ? context.text.headlineMedium : context.text.headlineSmall)?.copyWith(
            fontWeight: FontWeight.w700,
          ),
        ),
        if (tags.isNotEmpty) ...[
          const SizedBox(height: Space.s),
          Wrap(
            spacing: Space.xs,
            runSpacing: Space.xs,
            children: [
              for (final tag in tags) _MetaTag(label: tag),
            ],
          ),
        ],
        if (note.isNotEmpty) ...[
          const SizedBox(height: Space.l),
          _CuratorNote(note: note),
        ],
        const SizedBox(height: Space.l),
        _ProvenanceList(references: candidate.references),
        SizedBox(height: tv ? Space.xl : Space.l),
        _CardActions(
          controller: controller,
          item: item,
          onPlay: play,
          another: another,
          anotherLabel: anotherLabel,
          autofocusPlay: autofocusPlay,
          phone: phone,
        ),
      ],
    );

    return Semantics(
      container: true,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: colors.surfaceContainerLow,
          borderRadius: context.cardRadius,
          border: Border.all(color: colors.outlineVariant),
        ),
        child: Padding(
          padding: EdgeInsets.all(tv ? Space.xl : (phone ? Space.m : Space.l)),
          child: LayoutBuilder(
            builder: (context, box) {
              final wide = !phone && box.maxWidth >= _sideBySide * textGrowth(context);
              if (wide) {
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(flex: 11, child: picture),
                    SizedBox(width: tv ? Space.xxl : Space.xl),
                    Expanded(flex: 9, child: details),
                  ],
                );
              }
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  picture,
                  SizedBox(height: phone ? Space.m : Space.l),
                  details,
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}

class _PostcardPicture extends StatefulWidget {
  const _PostcardPicture({required this.item, required this.live, required this.onPlay});

  final VideoItem item;
  final bool live;
  final VoidCallback onPlay;

  @override
  State<_PostcardPicture> createState() => _PostcardPictureState();
}

class _PostcardPictureState extends State<_PostcardPicture> {
  bool _hovered = false;
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final radius = context.thumbnailRadius;
    final warmth = context.pictureWarmth;
    final tv = Device.tv;
    final active = _hovered || _focused;
    final focusColor = focusRingColor(colors);
    return Semantics(
      button: true,
      label: tr('Play'),
      onTap: widget.onPlay,
      child: AnimatedScale(
        scale: tv && _focused ? 1.02 : 1.0,
        duration: _motionDuration(context, 180),
        child: DecoratedBox(
          decoration: BoxDecoration(
            borderRadius: radius,
            border: _focused
                ? Border.all(color: focusColor, width: tv ? 3 : 2)
                : Border.all(color: colors.outlineVariant.withValues(alpha: 0.6)),
          ),
          child: ClipRRect(
            borderRadius: radius,
            child: AspectRatio(
              aspectRatio: 16 / 9,
              child: Stack(
                fit: StackFit.expand,
                children: [
                  ColoredBox(color: colors.surfaceContainerHighest),
                  Image(
                    image: CachedThumbnail(widget.item.thumbnail, null),
                    fit: BoxFit.cover,
                    excludeFromSemantics: true,
                    color: warmth,
                    colorBlendMode: warmth == null ? null : BlendMode.modulate,
                    errorBuilder: (_, __, ___) => Center(
                      child: Icon(
                        AppIcons.filmSlate,
                        size: 40,
                        color: colors.onSurfaceVariant,
                      ),
                    ),
                  ),
                  // Gentle dark scrim at edges so badges and the play disc stay readable.
                  const IgnorePointer(
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: LinearGradient(
                          begin: Alignment.topCenter,
                          end: Alignment.bottomCenter,
                          stops: [0, 0.45, 1],
                          colors: [
                            Color(0x33000000),
                            Color(0x00000000),
                            Color(0x66000000),
                          ],
                        ),
                      ),
                    ),
                  ),
                  if (widget.live)
                    PositionedDirectional(
                      start: Space.m,
                      top: Space.m,
                      child: IgnorePointer(
                        child: DecoratedBox(
                          decoration: BoxDecoration(
                            color: const Color(0xCC000000),
                            borderRadius: context.controlRadius,
                          ),
                          child: Padding(
                            padding: const EdgeInsets.symmetric(
                              horizontal: Space.s,
                              vertical: Space.xs,
                            ),
                            child: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Icon(AppIcons.broadcast, size: 14, color: Colors.white),
                                const SizedBox(width: Space.xs),
                                Text(
                                  tr('Live now'),
                                  style: context.text.labelMedium?.copyWith(color: Colors.white),
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                  Center(
                    child: AnimatedScale(
                      scale: active ? 1.08 : 1.0,
                      duration: _motionDuration(context, 180),
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: active ? const Color(0xB3000000) : const Color(0x8A000000),
                          shape: BoxShape.circle,
                          border: Border.all(
                            color: Colors.white.withValues(alpha: active ? 0.9 : 0.45),
                            width: 1.5,
                          ),
                        ),
                        child: Padding(
                          padding: EdgeInsets.all(tv ? Space.l : Space.m),
                          child: Icon(
                            AppIcons.playFill,
                            size: tv ? 40 : 32,
                            color: Colors.white,
                          ),
                        ),
                      ),
                    ),
                  ),
                  // Its length, once the video's facts have come.
                  PositionedDirectional(
                    end: Space.s,
                    bottom: Space.s,
                    child: IgnorePointer(
                      child: WithVideoFacts(
                        widget.item,
                        builder: (context, item) => item.durationLabel.isEmpty
                            ? const SizedBox.shrink()
                            : DurationBadge(item.durationLabel),
                      ),
                    ),
                  ),
                  Positioned.fill(
                    child: ExcludeSemantics(
                      child: Material(
                        type: MaterialType.transparency,
                        child: InkWell(
                          key: const ValueKey('wander-thumbnail'),
                          onTap: widget.onPlay,
                          onHover: (v) => setState(() => _hovered = v),
                          onFocusChange: (v) => setState(() => _focused = v),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _MetaTag extends StatelessWidget {
  const _MetaTag({required this.label});

  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerHigh,
        borderRadius: context.controlRadius,
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xs),
        child: Text(
          label,
          style: (Device.tv ? context.text.bodyMedium : context.text.labelMedium)?.copyWith(
            color: colors.onSurfaceVariant,
            fontWeight: FontWeight.w500,
          ),
        ),
      ),
    );
  }
}

/// What the person who chose the video wrote, set apart like a postcard note.
class _CuratorNote extends StatelessWidget {
  const _CuratorNote({required this.note});

  final String note;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surface,
        borderRadius: context.controlRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Padding(
        padding: EdgeInsets.all(tv ? Space.l : Space.m),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            DecoratedBox(
              decoration: BoxDecoration(
                border: BorderDirectional(
                  start: BorderSide(color: colors.primary, width: 3),
                ),
              ),
              child: Padding(
                padding: const EdgeInsetsDirectional.only(start: Space.m),
                child: Text(
                  note,
                  style: (tv ? context.text.titleMedium : context.text.bodyLarge)?.copyWith(
                    fontStyle: FontStyle.italic,
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _ProvenanceList extends StatelessWidget {
  const _ProvenanceList({required this.references});

  final List<WanderReference> references;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final style = (Device.tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
      color: colors.onSurfaceVariant,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final r in references.take(3))
          Padding(
            padding: const EdgeInsets.only(bottom: Space.xs),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Padding(
                  padding: const EdgeInsets.only(top: Space.xxs),
                  child: Icon(
                    r.official ? AppIcons.sealCheck : (found(r) ? AppIcons.compass : AppIcons.link),
                    size: Device.tv ? 20 : 16,
                    color: r.official ? colors.primary : colors.onSurfaceVariant,
                  ),
                ),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Text(
                    r.official
                        ? tr(
                            'From the collection “{0}” · reviewed in Lumtub’s repository',
                            [r.sourceTitle],
                          )
                        : found(r)
                            ? tr('Found by Lumtub’s own search, not chosen by a person')
                            : tr(
                                'From “{0}” by {1} · added by you, not reviewed by Lumtub',
                                [r.sourceTitle, r.author],
                              ),
                    style: style,
                  ),
                ),
              ],
            ),
          ),
        if (references.length > 3)
          Text(
            tr('{0} more collections chose it too', ['${references.length - 3}']),
            style: style,
          ),
      ],
    );
  }
}

class _CardActions extends StatelessWidget {
  const _CardActions({
    required this.controller,
    required this.item,
    required this.onPlay,
    required this.autofocusPlay,
    required this.phone,
    this.another,
    this.anotherLabel,
  });

  final AppController controller;
  final VideoItem item;
  final VoidCallback onPlay;
  final VoidCallback? another;
  final String? anotherLabel;
  final bool autofocusPlay;
  final bool phone;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final playButton = FilledButton.icon(
      autofocus: autofocusPlay,
      style: _primaryActionStyle(context),
      icon: Icon(AppIcons.playCircle, size: tv ? 22 : 18),
      label: Text(tr('Play')),
      onPressed: onPlay,
    );
    final anotherButton = another == null
        ? null
        : OutlinedButton.icon(
            style: _secondaryActionStyle(context),
            icon: Icon(AppIcons.shuffle, size: tv ? 22 : 18),
            label: Text(anotherLabel ?? tr('Meet another')),
            onPressed: () {
              Haptics.select();
              another!();
            },
          );
    final favoriteButton =
        controller.library == null ? null : _FavoriteButton(controller: controller, item: item);
    final postcardButton = OutlinedButton.icon(
      style: _secondaryActionStyle(context),
      icon: Icon(AppIcons.paperPlaneRight, size: tv ? 22 : 18),
      label: Text(tr('Postcard')),
      onPressed: () => unawaited(writePostcard(context, item, Duration.zero)),
    );

    // On phones, anchor Play at full width so one-handed use hits it easily.
    if (phone) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          playButton,
          const SizedBox(height: Space.s),
          Wrap(
            spacing: Space.s,
            runSpacing: Space.s,
            children: [
              if (anotherButton != null) anotherButton,
              if (favoriteButton != null) favoriteButton,
              postcardButton,
            ],
          ),
        ],
      );
    }
    return Wrap(
      spacing: tv ? Space.m : Space.s,
      runSpacing: tv ? Space.m : Space.s,
      children: [
        playButton,
        if (anotherButton != null) anotherButton,
        if (favoriteButton != null) favoriteButton,
        postcardButton,
      ],
    );
  }
}

class _FavoriteButton extends StatefulWidget {
  const _FavoriteButton({required this.controller, required this.item});

  final AppController controller;
  final VideoItem item;

  @override
  State<_FavoriteButton> createState() => _FavoriteButtonState();
}

class _FavoriteButtonState extends State<_FavoriteButton> {
  @override
  Widget build(BuildContext context) {
    final library = widget.controller.library;
    if (library == null) return const SizedBox.shrink();
    final favorite = library.isFavorite(widget.item.id);
    final tv = Device.tv;
    return OutlinedButton.icon(
      style: _secondaryActionStyle(context),
      icon: Icon(
        favorite ? AppIcons.checkCircle : AppIcons.heart,
        size: tv ? 22 : 18,
      ),
      label: Text(favorite ? tr('In favorites') : tr('Add to favorites')),
      onPressed: () {
        Haptics.select();
        library.toggleFavorite(widget.item);
        setState(() {});
      },
    );
  }
}

/// Today's three picks: a poem, some music, and something worth knowing,
/// the same for everyone today, and then a calm ending (W-F12).
class _DailyStage extends StatelessWidget {
  const _DailyStage({required this.controller, required this.wander});

  final AppController controller;
  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final picks = [
      ('01', AppIcons.bookOpenText, tr('A poem'), wander.today('poem')),
      ('02', AppIcons.musicNote, tr('Some music'), wander.today('music')),
      ('03', AppIcons.sparkle, tr('Something worth knowing'), wander.today('curiosity')),
    ];
    if (wander.isChecking) return const _LoadingStage();
    final colors = context.colors;
    var focusedFirst = false;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (number, icon, heading, pick) in picks)
          if (pick != null) ...[
            _ChapterHeading(number: number, icon: icon, title: heading),
            const SizedBox(height: Space.m),
            _CandidateCard(
              controller: controller,
              candidate: pick,
              autofocusPlay: Device.tv && !focusedFirst && (focusedFirst = true),
            ),
            const SizedBox(height: Space.xxl),
          ],
        Padding(
          padding: const EdgeInsets.symmetric(vertical: Space.m),
          child: Row(
            children: [
              const Expanded(child: Divider()),
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: Space.l),
                child: Text(
                  tr('That is all for today. There will be more tomorrow.'),
                  textAlign: TextAlign.center,
                  style: (Device.tv ? context.text.titleMedium : context.text.bodyMedium)?.copyWith(
                    color: colors.onSurfaceVariant,
                  ),
                ),
              ),
              const Expanded(child: Divider()),
            ],
          ),
        ),
      ],
    );
  }
}

class _CinemaStage extends StatelessWidget {
  const _CinemaStage({required this.controller, required this.wander});

  final AppController controller;
  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final candidate = wander.today('cinema');
    if (candidate == null && wander.isChecking) return const _LoadingStage();
    if (candidate == null) {
      return _NoteStage(
        icon: AppIcons.filmSlate,
        title: tr('No film this week: the cinema collection is empty or turned off.'),
        body: '',
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _ChapterHeading(
          icon: AppIcons.filmSlate,
          title: tr('This week’s film'),
        ),
        const SizedBox(height: Space.m),
        _CandidateCard(
          controller: controller,
          candidate: candidate,
          autofocusPlay: Device.tv,
        ),
      ],
    );
  }
}

class _ChapterHeading extends StatelessWidget {
  const _ChapterHeading({required this.icon, required this.title, this.number});

  final IconData icon;
  final String title;
  final String? number;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      header: true,
      child: Row(
        children: [
          if (number != null) ...[
            DecoratedBox(
              decoration: BoxDecoration(
                color: colors.primaryContainer,
                borderRadius: context.controlRadius,
              ),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xs),
                child: Text(
                  number!,
                  style: context.text.labelMedium?.copyWith(
                    color: colors.onPrimaryContainer,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ),
            ),
            const SizedBox(width: Space.s),
          ],
          Icon(icon, size: Device.tv ? 24 : 18, color: colors.primary),
          const SizedBox(width: Space.s),
          Expanded(
            child: Text(
              title,
              style: (Device.tv ? context.text.headlineSmall : context.text.titleLarge)?.copyWith(
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Quiet bottom shelf for collection management, pool statistics and postcards.
class _FooterShelf extends StatelessWidget {
  const _FooterShelf({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final items = [
      (
        AppIcons.stack,
        tr('Manage my collections'),
        tr('Subscribe, import or share collections'),
        () => unawaited(openWanderCollections(context, controller)),
      ),
      (
        AppIcons.chartBar,
        tr('Pool and rules'),
        tr('See what is in the pool and exact chances'),
        () => unawaited(openWanderPool(context, controller)),
      ),
      (
        AppIcons.paperPlaneRight,
        tr('Open a postcard'),
        tr('Read a link someone sent you'),
        () => unawaited(openPostcardLink(context, controller)),
      ),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const Divider(),
        const SizedBox(height: Space.l),
        LayoutBuilder(
          builder: (context, box) {
            final threeAcross = !Device.phone(context) && box.maxWidth >= 720 * textGrowth(context);
            final tiles = [
              for (final (icon, title, subtitle, onTap) in items)
                _UtilityTile(
                  icon: icon,
                  title: title,
                  subtitle: subtitle,
                  onTap: onTap,
                ),
            ];
            if (threeAcross) {
              return IntrinsicHeight(
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    for (final (i, tile) in tiles.indexed) ...[
                      if (i > 0) const SizedBox(width: Space.m),
                      Expanded(child: tile),
                    ],
                  ],
                ),
              );
            }
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (i, tile) in tiles.indexed) ...[
                  if (i > 0) const SizedBox(height: Space.s),
                  tile,
                ],
              ],
            );
          },
        ),
        const SizedBox(height: Space.l),
        Text(
          tr('No trending · No rankings · No endless scrolling'),
          textAlign: TextAlign.center,
          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
        ),
      ],
    );
  }
}

class _UtilityTile extends StatelessWidget {
  const _UtilityTile({
    required this.icon,
    required this.title,
    required this.subtitle,
    required this.onTap,
  });

  final IconData icon;
  final String title;
  final String subtitle;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    return _FocusFrame(
      borderRadius: context.cardRadius,
      onTap: onTap,
      semanticLabel: '$title. $subtitle',
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: colors.surfaceContainerLow,
          borderRadius: context.cardRadius,
          border: Border.all(color: colors.outlineVariant),
        ),
        child: Padding(
          padding: EdgeInsets.all(tv ? Space.l : Space.m),
          child: Row(
            children: [
              Container(
                width: tv ? 44 : 36,
                height: tv ? 44 : 36,
                decoration: BoxDecoration(
                  color: colors.surfaceContainerHigh,
                  borderRadius: context.controlRadius,
                ),
                child: Icon(icon, size: tv ? 22 : 18, color: colors.onSurface),
              ),
              const SizedBox(width: Space.m),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(
                      title,
                      style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: Space.xxs),
                    Text(
                      subtitle,
                      style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
                        color: colors.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: Space.s),
              Icon(AppIcons.caretRight, size: tv ? 20 : 16, color: colors.onSurfaceVariant),
            ],
          ),
        ),
      ),
    );
  }
}

class _TonalBadge extends StatelessWidget {
  const _TonalBadge({required this.icon, required this.label});

  final IconData icon;
  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.secondaryContainer,
        borderRadius: context.controlRadius,
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.xs),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: Device.tv ? 18 : 14, color: colors.onSecondaryContainer),
            const SizedBox(width: Space.xs),
            Flexible(
              child: Text(
                label,
                style: (Device.tv ? context.text.labelLarge : context.text.labelMedium)?.copyWith(
                  color: colors.onSecondaryContainer,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Interactive wrapper that gives keyboard and TV remote focus an unmistakable
/// ring and gentle scale cue without breaking mouse or touch taps.
class _FocusFrame extends StatefulWidget {
  const _FocusFrame({
    required this.borderRadius,
    required this.onTap,
    required this.semanticLabel,
    required this.child,
    this.selected,
  });

  final BorderRadius borderRadius;
  final VoidCallback onTap;
  final String semanticLabel;
  final Widget child;
  final bool? selected;

  @override
  State<_FocusFrame> createState() => _FocusFrameState();
}

class _FocusFrameState extends State<_FocusFrame> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final focusColor = focusRingColor(context.colors);
    return Semantics(
      button: true,
      selected: widget.selected,
      label: widget.semanticLabel,
      onTap: widget.onTap,
      child: AnimatedScale(
        scale: tv && _focused ? 1.03 : 1.0,
        duration: _motionDuration(context, 160),
        child: DecoratedBox(
          position: DecorationPosition.foreground,
          decoration: BoxDecoration(
            borderRadius: widget.borderRadius,
            border: _focused ? Border.all(color: focusColor, width: tv ? 3 : 2) : null,
          ),
          child: ClipRRect(
            borderRadius: widget.borderRadius,
            child: Material(
              type: MaterialType.transparency,
              child: InkWell(
                borderRadius: widget.borderRadius,
                onTap: widget.onTap,
                onFocusChange: (focused) => setState(() => _focused = focused),
                child: ExcludeSemantics(child: widget.child),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// The three rules, each as it is written in the code, and the dimensions
/// Free wander balances.
class _ModePanel extends StatefulWidget {
  const _ModePanel({required this.wander});

  final WanderController wander;

  @override
  State<_ModePanel> createState() => _ModePanelState();
}

class _ModePanelState extends State<_ModePanel> {
  late WanderMode _mode = widget.wander.mode;
  late final List<WanderDimension> _balance = [...widget.wander.balance];

  @override
  Widget build(BuildContext context) => PanelDialog(
        title: Text(tr('How the next video is picked')),
        scrollable: true,
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
            onPressed: () {
              unawaited(widget.wander.setMode(_mode, dimensions: _balance));
              Navigator.pop(context);
            },
            child: Text(tr('Use this rule')),
          ),
        ],
        content: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            RadioGroup<WanderMode>(
              groupValue: _mode,
              onChanged: (v) => setState(() => _mode = v ?? _mode),
              child: Column(
                children: [
                  for (final m in WanderMode.values)
                    RadioListTile<WanderMode>(
                      value: m,
                      title: Text(m.label),
                      subtitle: Text(m.rule),
                    ),
                ],
              ),
            ),
            if (_mode == WanderMode.free) ...[
              const SizedBox(height: Space.s),
              Text(tr('Balance, in this order:'), style: context.text.titleSmall),
              const SizedBox(height: Space.s),
              Wrap(
                spacing: Space.s,
                runSpacing: Space.s,
                children: [
                  for (final d in WanderDimension.values)
                    FilterChip(
                      label: Text(
                        _balance.contains(d) ? '${_balance.indexOf(d) + 1}. ${d.label}' : d.label,
                      ),
                      selected: _balance.contains(d),
                      onSelected: (on) => setState(() => on ? _balance.add(d) : _balance.remove(d)),
                    ),
                ],
              ),
            ],
            const SizedBox(height: Space.m),
            Text(
              tr(
                'Picks use your system’s secure random numbers, on this device. Nothing you watched, no view counts and no paid placement change the chances.',
              ),
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
            ),
          ],
        ),
      );
}

IconData _wayIcon(WanderWay way) => switch (way) {
      WanderWay.surprise => AppIcons.compass,
      WanderWay.daily => AppIcons.sunHorizon,
      WanderWay.timeCapsule => AppIcons.hourglassMedium,
      WanderWay.window => AppIcons.globe,
      WanderWay.radio => AppIcons.radio,
      WanderWay.cinema => AppIcons.filmSlate,
      WanderWay.bottles => AppIcons.scroll,
    };

ButtonStyle _primaryActionStyle(BuildContext context) {
  final tv = Device.tv;
  final phone = Device.phone(context);
  final minHeight = tv ? 56.0 : (phone ? 48.0 : 44.0);
  return ButtonStyle(
    minimumSize: WidgetStatePropertyAll(Size(0, minHeight)),
    padding: WidgetStatePropertyAll(
      EdgeInsets.symmetric(
        horizontal: tv ? Space.xl : Space.l,
        vertical: tv ? Space.m : Space.s,
      ),
    ),
    side: tv
        ? WidgetStateProperty.resolveWith<BorderSide?>(
            (states) => states.contains(WidgetState.focused)
                ? BorderSide(color: focusRingColor(context.colors), width: 3)
                : null,
          )
        : null,
  );
}

ButtonStyle _secondaryActionStyle(BuildContext context) {
  final tv = Device.tv;
  final phone = Device.phone(context);
  final minHeight = tv ? 56.0 : (phone ? 48.0 : 44.0);
  return ButtonStyle(
    minimumSize: WidgetStatePropertyAll(Size(0, minHeight)),
    padding: WidgetStatePropertyAll(
      EdgeInsets.symmetric(
        horizontal: tv ? Space.l : Space.m,
        vertical: tv ? Space.m : Space.s,
      ),
    ),
    side: tv
        ? WidgetStateProperty.resolveWith<BorderSide>(
            (states) => states.contains(WidgetState.focused)
                ? BorderSide(color: focusRingColor(context.colors), width: 3)
                : BorderSide(color: context.colors.outlineVariant),
          )
        : null,
  );
}

Duration _motionDuration(BuildContext context, int milliseconds) =>
    MediaQuery.disableAnimationsOf(context) ? Duration.zero : Duration(milliseconds: milliseconds);

/// A language's name in the interface language, never its bare code when
/// Lumtub knows it.
String _languageName(String code) {
  if (code == 'und') return tr('Language not known');
  final named = SubtitleOption.languageName(code);
  if (named != code) return named;
  return TranslationLanguage.ofTag(code)?.label ?? code;
}

bool found(WanderReference r) => r.source == 'found';
