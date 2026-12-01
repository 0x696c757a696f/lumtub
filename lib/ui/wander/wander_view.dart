import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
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

  /// The widest the card and its text grow.
  static const maxWidth = 1040.0;

  @override
  State<WanderView> createState() => _WanderViewState();
}

class _WanderViewState extends State<WanderView> {
  WanderController? get wander => widget.controller.wander;

  WanderController? _watched;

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

  bool _wasLoaded = false;

  void _loadedChanged() {
    final loaded = _watched?.loaded ?? false;
    if (loaded == _wasLoaded || !mounted) return;
    setState(() => _wasLoaded = loaded);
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
    return CustomScrollView(key: const PageStorageKey('wander'), slivers: [
      SliverToBoxAdapter(child: widget.header),
      if (wander == null || !wander.loaded)
        const SliverFillRemaining(
            hasScrollBody: false, child: Center(child: CircularProgressIndicator()))
      else
        SliverToBoxAdapter(
          child: ListenableBuilder(
            listenable: wander,
            builder: (context, _) => Align(
              alignment: AlignmentDirectional.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: WanderView.maxWidth),
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(
                      AppStyle.pagePadding, 0, AppStyle.pagePadding, Space.huge),
                  child: _body(context, wander),
                ),
              ),
            ),
          ),
        ),
    ]);
  }

  Widget _body(BuildContext context, WanderController wander) {
    final way = wander.way;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(tr('Find good things you would never have searched for.'),
          style: context.text.bodyLarge?.copyWith(color: context.colors.onSurfaceVariant)),
      const SizedBox(height: Space.l),
      Wrap(spacing: Space.s, runSpacing: Space.s, children: [
        for (final w in WanderWay.values)
          ChoiceChip(
            label: Text(w.label),
            selected: w == way,
            onSelected: (_) {
              Haptics.select();
              wander.setWay(w);
            },
          ),
      ]),
      const SizedBox(height: Space.m),
      Text(way.description,
          style: context.text.bodyMedium?.copyWith(color: context.colors.onSurfaceVariant)),
      const SizedBox(height: Space.l),
      if (way != WanderWay.daily && way != WanderWay.cinema) ...[
        Wrap(spacing: Space.s, runSpacing: Space.s, children: _filters(context, wander)),
        const SizedBox(height: Space.l),
      ],
      switch (way) {
        WanderWay.daily => _Daily(controller: widget.controller, wander: wander),
        WanderWay.cinema => _single(context, wander.today('cinema'),
            empty: tr('No film this week: the cinema collection is empty or turned off.'),
            heading: tr('This week’s film')),
        _ => _encounter(context, wander),
      },
      const SizedBox(height: Space.xl),
      Wrap(spacing: Space.s, runSpacing: Space.xs, children: [
        TextButton.icon(
          icon: Icon(AppIcons.stack, size: 18),
          label: Text(tr('Manage my collections')),
          onPressed: () => openWanderCollections(context, widget.controller),
        ),
        TextButton.icon(
          icon: Icon(AppIcons.chartBar, size: 18),
          label: Text(tr('Pool and rules')),
          onPressed: () => openWanderPool(context, widget.controller),
        ),
        TextButton.icon(
          icon: Icon(AppIcons.paperPlaneRight, size: 18),
          label: Text(tr('Open a postcard')),
          onPressed: () => openPostcardLink(context, widget.controller),
        ),
      ]),
      const SizedBox(height: Space.s),
      Text(tr('No trending · No rankings · No endless scrolling'),
          style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
    ]);
  }

  List<Widget> _filters(BuildContext context, WanderController wander) {
    final topics = <String?>[null, ...wander.topics];
    final languages = <String?>[null, ...wander.languages];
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
    return [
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
        values: [...languages, if (!languages.contains('und')) 'und'],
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
        onPressed: () => _pickMode(context, wander),
      ),
    ];
  }

  Future<void> _pickMode(BuildContext context, WanderController wander) => showPanel<void>(
        context,
        (context) => _ModePanel(wander: wander),
      );

  Widget _encounter(BuildContext context, WanderController wander) {
    final candidate = wander.candidate;
    return switch (wander.state) {
      WanderState.idle => _Start(onStart: wander.begin, way: wander.way),
      WanderState.loading => const Padding(
          padding: EdgeInsets.all(Space.xxl), child: Center(child: CircularProgressIndicator())),
      WanderState.ready when candidate != null => _CandidateCard(
          controller: widget.controller,
          candidate: candidate,
          another: wander.way == WanderWay.radio || wander.mayChange ? wander.another : null,
          anotherLabel: wander.way == WanderWay.radio ? tr('Turn the dial') : tr('Meet another'),
        ),
      WanderState.exhausted => _Note(
          icon: AppIcons.checkCircle,
          title: tr('You have met every video here once'),
          body: tr(
              'That was the whole pool for these choices. You can start again, or leave it here.'),
          action: tr('Start again'),
          onAction: wander.restart,
        ),
      WanderState.empty => _Note(
          icon: AppIcons.compass,
          title: tr('Nothing matches these choices'),
          body: wander.way == WanderWay.bottles
              ? tr(
                  'No drift bottles yet. Anyone can send one in on GitHub; it is added after a review.')
              : tr('Nothing is loosened behind your back: change a filter, or add a collection.'),
          action: wander.way == WanderWay.bottles ? tr('Send a bottle') : null,
          onAction: wander.way == WanderWay.bottles
              ? () => openExternal(
                  'https://github.com/0x696c757a696f/lumtub/issues/new?template=wander_bottle.yml')
              : null,
        ),
      _ => _Note(
          icon: AppIcons.warningCircle,
          title: tr('Could not pick a video'),
          body: wander.error ?? '',
          action: tr('Try again'),
          onAction: wander.restart,
        ),
    };
  }

  Widget _single(BuildContext context, WanderCandidate? candidate,
      {required String empty, required String heading}) {
    if (candidate == null && (wander?.isChecking ?? false)) {
      return const Center(child: CircularProgressIndicator());
    }
    if (candidate == null) {
      return _Note(icon: AppIcons.filmSlate, title: empty, body: '');
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(heading, style: context.text.titleMedium),
      const SizedBox(height: Space.m),
      _CandidateCard(controller: widget.controller, candidate: candidate),
    ]);
  }
}

/// A language's name in the interface language, never its bare code when
/// Lumtub knows it.
String _languageName(String code) {
  if (code == 'und') return tr('Language not known');
  final named = SubtitleOption.languageName(code);
  if (named != code) return named;
  return TranslationLanguage.ofTag(code)?.label ?? code;
}

/// Before the first pick: one button, as the user asked (W-F02).
class _Start extends StatelessWidget {
  const _Start({required this.onStart, required this.way});
  final Future<void> Function() onStart;
  final WanderWay way;

  @override
  Widget build(BuildContext context) => DecoratedBox(
        decoration: BoxDecoration(
          border: Border.all(color: context.colors.outlineVariant),
          borderRadius: AppStyle.cardRadius,
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.xl, vertical: Space.xxl),
          child: Column(children: [
            Icon(way == WanderWay.radio ? AppIcons.radio : AppIcons.globe,
                size: 56, color: context.colors.primary),
            const SizedBox(height: Space.l),
            Text(
                tr('There are still many good things in the world, waiting to meet you by chance.'),
                textAlign: TextAlign.center,
                style: context.text.bodyLarge),
            const SizedBox(height: Space.xl),
            FilledButton.icon(
              icon: Icon(AppIcons.compass, size: 18),
              label: Text(
                  way == WanderWay.radio ? tr('Switch on the radio') : tr('Take me somewhere')),
              onPressed: onStart,
            ),
          ]),
        ),
      );
}

class _Note extends StatelessWidget {
  const _Note(
      {required this.icon, required this.title, required this.body, this.action, this.onAction});
  final IconData icon;
  final String title;
  final String body;
  final String? action;
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.symmetric(vertical: Space.xl),
        child: Center(
          child: Column(children: [
            Icon(icon, size: 40, color: context.colors.onSurfaceVariant),
            const SizedBox(height: Space.m),
            Text(title, textAlign: TextAlign.center, style: context.text.titleMedium),
            if (body.isNotEmpty) ...[
              const SizedBox(height: Space.s),
              Text(body,
                  textAlign: TextAlign.center,
                  style: context.text.bodyMedium?.copyWith(color: context.colors.onSurfaceVariant)),
            ],
            if (action != null && onAction != null) ...[
              const SizedBox(height: Space.l),
              OutlinedButton(onPressed: onAction, child: Text(action!)),
            ],
          ]),
        ),
      );
}

/// One video and why it is here: who chose it, from which collection, and
/// what they wrote (W-F04). Nothing plays until the user presses Play.
class _CandidateCard extends StatelessWidget {
  const _CandidateCard(
      {required this.controller, required this.candidate, this.another, this.anotherLabel});
  final AppController controller;
  final WanderCandidate candidate;
  final Future<void> Function()? another;
  final String? anotherLabel;

  /// The narrowest a card lays its picture and words side by side.
  static const sideBySide = 720.0;

  @override
  Widget build(BuildContext context) {
    final entry = candidate.entry;
    final item = entry.item;
    final library = controller.library;
    final favorite = library?.isFavorite(item.id) ?? false;
    final meta = [
      if (entry.live) tr('Live now'),
      ...candidate.languages.map(_languageName),
      ...candidate.topics.take(2).map(wanderTopicLabel),
      if (entry.publishedAt case final published?) '${published.year}',
    ].join(' · ');
    final note = candidate.note;
    // Only this video: the queue holds nothing after it, so the wander
    // does not roll on by itself (W-F02).
    void play() => unawaited(controller.play(item, from: [item]));
    final picture = ClipRRect(
      borderRadius: AppStyle.thumbnailRadius,
      child: AspectRatio(
        aspectRatio: 16 / 9,
        child: ColoredBox(
          color: context.colors.surfaceContainerHighest,
          // A tap on the picture plays, as Play below does (which
          // screen readers use).
          child: ExcludeSemantics(
            child: Material(
              type: MaterialType.transparency,
              child: InkWell(
                key: const ValueKey('wander-thumbnail'),
                onTap: play,
                child: Stack(fit: StackFit.expand, children: [
                  Ink.image(
                    image: CachedThumbnail(item.thumbnail, null),
                    fit: BoxFit.cover,
                    onImageError: (_, __) {},
                  ),
                  const Center(
                    child: DecoratedBox(
                      decoration: BoxDecoration(color: Color(0x73000000), shape: BoxShape.circle),
                      child: Padding(
                        padding: EdgeInsets.all(Space.m),
                        child: Icon(AppIcons.playFill, size: 32, color: Colors.white),
                      ),
                    ),
                  ),
                  // Its length, once the video's facts have come.
                  PositionedDirectional(
                    end: Space.s,
                    bottom: Space.s,
                    child: WithVideoFacts(item,
                        builder: (context, item) => item.durationLabel.isEmpty
                            ? const SizedBox.shrink()
                            : DurationBadge(item.durationLabel)),
                  ),
                ]),
              ),
            ),
          ),
        ),
      ),
    );
    final details = Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      if (entry.channel.isNotEmpty) ...[
        Row(children: [
          ChannelAvatar(
              name: entry.channel,
              radius: 14,
              channelId: entry.channelId.isEmpty ? null : entry.channelId),
          const SizedBox(width: Space.s),
          Flexible(
            child: Text(entry.channel,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600)),
          ),
        ]),
        const SizedBox(height: Space.m),
      ],
      Text(entry.title, style: context.text.titleLarge?.copyWith(fontWeight: FontWeight.w600)),
      if (meta.isNotEmpty) ...[
        const SizedBox(height: Space.xs),
        Text(meta,
            style: context.text.bodyMedium?.copyWith(color: context.colors.onSurfaceVariant)),
      ],
      if (note.isNotEmpty) ...[
        const SizedBox(height: Space.m),
        // What the person who chose it wrote, set apart as their words.
        DecoratedBox(
          decoration: BoxDecoration(
            border: BorderDirectional(
                start: BorderSide(color: context.colors.outlineVariant, width: 3)),
          ),
          child: Padding(
            padding: const EdgeInsetsDirectional.only(start: Space.m),
            child: Text(note, style: context.text.bodyLarge?.copyWith(fontStyle: FontStyle.italic)),
          ),
        ),
      ],
      const SizedBox(height: Space.m),
      for (final r in candidate.references.take(3))
        Padding(
          padding: const EdgeInsets.only(bottom: Space.xs),
          child: Row(children: [
            Icon(r.official ? AppIcons.sealCheck : (found(r) ? AppIcons.compass : AppIcons.link),
                size: 16, color: context.colors.onSurfaceVariant),
            const SizedBox(width: Space.xs),
            Flexible(
              child: Text(
                r.official
                    ? tr('From the collection “{0}” · reviewed in Lumtub’s repository',
                        [r.sourceTitle])
                    : found(r)
                        ? tr('Found by Lumtub’s own search, not chosen by a person')
                        : tr('From “{0}” by {1} · added by you, not reviewed by Lumtub',
                            [r.sourceTitle, r.author]),
                style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
              ),
            ),
          ]),
        ),
      if (candidate.references.length > 3)
        Text(tr('{0} more collections chose it too', ['${candidate.references.length - 3}']),
            style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
      const SizedBox(height: Space.l),
      Wrap(spacing: Space.s, runSpacing: Space.s, children: [
        FilledButton.icon(
          icon: Icon(AppIcons.playCircle, size: 18),
          label: Text(tr('Play')),
          onPressed: play,
        ),
        if (another != null)
          OutlinedButton.icon(
            icon: Icon(AppIcons.shuffle, size: 18),
            label: Text(anotherLabel ?? tr('Meet another')),
            onPressed: another,
          ),
        if (library != null)
          OutlinedButton.icon(
            icon: Icon(favorite ? AppIcons.checkCircle : AppIcons.heart, size: 18),
            label: Text(favorite ? tr('In favorites') : tr('Add to favorites')),
            onPressed: () {
              library.toggleFavorite(item);
              (context as Element).markNeedsBuild();
            },
          ),
        OutlinedButton.icon(
          icon: Icon(AppIcons.paperPlaneRight, size: 18),
          label: Text(tr('Postcard')),
          onPressed: () => writePostcard(context, item, Duration.zero),
        ),
      ]),
    ]);
    // Side by side where there is room, so the picture, what it is and
    // its buttons are seen at once on a desktop window.
    return Semantics(
      container: true,
      child: LayoutBuilder(
        builder: (context, box) => box.maxWidth >= _CandidateCard.sideBySide
            ? DecoratedBox(
                decoration: BoxDecoration(
                  color: context.colors.surfaceContainerLow,
                  borderRadius: AppStyle.cardRadius,
                  border: Border.all(color: context.colors.outlineVariant),
                ),
                child: Padding(
                  padding: const EdgeInsets.all(Space.l),
                  child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Expanded(flex: 3, child: picture),
                    const SizedBox(width: Space.xl),
                    Expanded(flex: 2, child: details),
                  ]),
                ),
              )
            : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                picture,
                const SizedBox(height: Space.m),
                details,
              ]),
      ),
    );
  }
}

/// 每日一遇: a poem, a piece of music and something worth knowing, the
/// same for everyone today, and then the end (W-F12). Nothing counts days.
class _Daily extends StatelessWidget {
  const _Daily({required this.controller, required this.wander});
  final AppController controller;
  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final picks = [
      (tr('A poem'), wander.today('poem')),
      (tr('Some music'), wander.today('music')),
      (tr('Something worth knowing'), wander.today('curiosity')),
    ];
    if (wander.isChecking) {
      return const Center(child: CircularProgressIndicator());
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      for (final (heading, pick) in picks)
        if (pick != null) ...[
          Text(heading, style: context.text.titleMedium),
          const SizedBox(height: Space.m),
          _CandidateCard(controller: controller, candidate: pick),
          const SizedBox(height: Space.xxl),
        ],
      Center(
        child: Text(tr('That is all for today. There will be more tomorrow.'),
            style: context.text.bodyLarge?.copyWith(color: context.colors.onSurfaceVariant)),
      ),
    ]);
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
        content: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          RadioGroup<WanderMode>(
            groupValue: _mode,
            onChanged: (v) => setState(() => _mode = v ?? _mode),
            child: Column(children: [
              for (final m in WanderMode.values)
                RadioListTile<WanderMode>(
                  value: m,
                  title: Text(m.label),
                  subtitle: Text(m.rule),
                ),
            ]),
          ),
          if (_mode == WanderMode.free) ...[
            const SizedBox(height: Space.s),
            Text(tr('Balance, in this order:'), style: context.text.titleSmall),
            const SizedBox(height: Space.s),
            Wrap(spacing: Space.s, runSpacing: Space.s, children: [
              for (final d in WanderDimension.values)
                FilterChip(
                  label: Text(
                      _balance.contains(d) ? '${_balance.indexOf(d) + 1}. ${d.label}' : d.label),
                  selected: _balance.contains(d),
                  onSelected: (on) => setState(() => on ? _balance.add(d) : _balance.remove(d)),
                ),
            ]),
          ],
          const SizedBox(height: Space.m),
          Text(
              tr('Picks use your system’s secure random numbers, on this device. Nothing you watched, no view counts and no paid placement change the chances.'),
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
        ]),
      );
}

bool found(WanderReference r) => r.source == 'found';
