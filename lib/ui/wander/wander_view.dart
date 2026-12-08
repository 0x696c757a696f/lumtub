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
import '../dialog_growth.dart';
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

  /// The widest the Wander editorial canvas grows on desktop and TV.
  static const maxWidth = 1160.0;

  @override
  State<WanderView> createState() => _WanderViewState();
}

class _WanderViewState extends State<WanderView> {
  WanderController? get wander => widget.controller.wander;

  WanderController? _watched;
  bool _wasLoaded = false;
  bool _tvFocusedOnce = false;
  final FocusNode _primaryActionFocus = FocusNode(debugLabel: 'wander-primary-action');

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
    if (!wander.loaded) {
      unawaited(wander.load());
    } else {
      _scheduleTvFocus();
    }
  }

  void _loadedChanged() {
    final loaded = _watched?.loaded ?? false;
    if (loaded == _wasLoaded || !mounted) return;
    setState(() => _wasLoaded = loaded);
    if (loaded) _scheduleTvFocus();
  }

  /// Places initial focus on the main button on TV once content is ready,
  /// without stealing focus while a candidate is still loading.
  void _scheduleTvFocus() {
    if (!Device.tv || _tvFocusedOnce) return;
    _tvFocusedOnce = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final current = wander;
      if (current == null || current.state == WanderState.loading) return;
      if (_primaryActionFocus.canRequestFocus && _primaryActionFocus.context != null) {
        _primaryActionFocus.requestFocus();
      } else {
        Device.focusFirstOnTv();
      }
    });
  }

  @override
  void dispose() {
    _watched?.removeListener(_loadedChanged);
    _primaryActionFocus.dispose();
    // Leaving the page ends the wander and forgets what came (W-N04).
    wander?.leave();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    _watch();
    final wander = this.wander;
    final phone = Device.phone(context);
    final tv = Device.tv;
    final horizontalPadding = tv
        ? Space.xxl
        : phone
            ? Space.l
            : AppStyle.pagePadding;

    return CustomScrollView(
      key: const PageStorageKey('wander'),
      slivers: [
        SliverToBoxAdapter(child: widget.header),
        if (wander == null || !wander.loaded)
          SliverFillRemaining(
            hasScrollBody: false,
            child: Center(
              child: Semantics(
                liveRegion: true,
                label: tr('Checking…'),
                child: const CircularProgressIndicator(),
              ),
            ),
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
                      horizontalPadding,
                      tv ? Space.s : Space.xs,
                      horizontalPadding,
                      Space.huge,
                    ),
                    child: _WanderLayout(
                      controller: widget.controller,
                      wander: wander,
                      primaryFocusNode: _primaryActionFocus,
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

/// Adapts Wander's reading-desk composition to phone, tablet, desktop, and TV.
class _WanderLayout extends StatelessWidget {
  const _WanderLayout({
    required this.controller,
    required this.wander,
    required this.primaryFocusNode,
  });

  final AppController controller;
  final WanderController wander;
  final FocusNode primaryFocusNode;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final phone = Device.phone(context);
    final growth = textGrowth(context);

    return LayoutBuilder(
      builder: (context, box) {
        // Wide desktop and landscape tablets pair a quiet itinerary rail with
        // the postcard stage so the canvas never feels bare or utilitarian.
        final useSideRail = !tv && !phone && box.maxWidth >= 900 * math.min(growth, 1.35);
        final stage = _StageColumn(
          controller: controller,
          wander: wander,
          primaryFocusNode: primaryFocusNode,
          showWayHeading: useSideRail,
        );

        if (useSideRail) {
          final railWidth = (box.maxWidth * 0.25).clamp(236.0, 276.0);
          return FocusTraversalGroup(
            policy: ReadingOrderTraversalPolicy(),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                SizedBox(
                  width: railWidth,
                  child: _WayRail(controller: controller, wander: wander),
                ),
                const SizedBox(width: Space.xxl),
                Expanded(child: stage),
              ],
            ),
          );
        }

        // Portrait tablets receive wider margins than phones while staying in
        // a calm single column.
        final tabletPortraitInset = !tv && !phone && box.maxWidth >= 640 ? Space.l : 0.0;

        return Padding(
          padding: EdgeInsets.symmetric(horizontal: tabletPortraitInset),
          child: FocusTraversalGroup(
            policy: ReadingOrderTraversalPolicy(),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (!tv) ...[
                  Text(
                    tr('Find good things you would never have searched for.'),
                    style: context.text.bodyLarge?.copyWith(
                      color: context.colors.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: Space.m),
                ],
                FocusTraversalGroup(
                  policy: ReadingOrderTraversalPolicy(),
                  child: _WayRibbon(wander: wander),
                ),
                SizedBox(height: tv ? Space.l : Space.m),
                FocusTraversalGroup(
                  policy: ReadingOrderTraversalPolicy(),
                  child: stage,
                ),
                SizedBox(height: tv ? Space.xxl : Space.xl),
                Divider(color: context.colors.outlineVariant),
                SizedBox(height: tv ? Space.l : Space.m),
                FocusTraversalGroup(
                  policy: ReadingOrderTraversalPolicy(),
                  child: _UtilityBar(controller: controller),
                ),
                const SizedBox(height: Space.m),
                Text(
                  tr('No trending · No rankings · No endless scrolling'),
                  style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
                    color: context.colors.onSurfaceVariant,
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Left itinerary rail on desktop and landscape tablets: the seven ways to
/// wander, followed by collection management, pool statistics, and postcards.
class _WayRail extends StatelessWidget {
  const _WayRail({required this.controller, required this.wander});

  final AppController controller;
  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              tr('Find good things you would never have searched for.'),
              style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant),
            ),
            const SizedBox(height: Space.l),
            Semantics(
              header: true,
              child: Text(
                tr('Ways to wander'),
                style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant),
              ),
            ),
            const SizedBox(height: Space.s),
            for (final way in WanderWay.values) ...[
              _WayRailTile(
                way: way,
                selected: wander.way == way,
                onTap: () {
                  Haptics.select();
                  wander.setWay(way);
                },
              ),
              if (way != WanderWay.values.last) const SizedBox(height: Space.xs),
            ],
            const SizedBox(height: Space.l),
            Divider(color: colors.outlineVariant),
            const SizedBox(height: Space.m),
            _RailLink(
              icon: AppIcons.stack,
              label: tr('Manage my collections'),
              onTap: () => unawaited(openWanderCollections(context, controller)),
            ),
            const SizedBox(height: Space.xs),
            _RailLink(
              icon: AppIcons.chartBar,
              label: tr('Pool and rules'),
              onTap: () => unawaited(openWanderPool(context, controller)),
            ),
            const SizedBox(height: Space.xs),
            _RailLink(
              icon: AppIcons.paperPlaneRight,
              label: tr('Open a postcard'),
              onTap: () => unawaited(openPostcardLink(context, controller)),
            ),
            const SizedBox(height: Space.l),
            Text(
              tr('No trending · No rankings · No endless scrolling'),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
          ],
        ),
      ),
    );
  }
}

class _WayRailTile extends StatefulWidget {
  const _WayRailTile({
    required this.way,
    required this.selected,
    required this.onTap,
  });

  final WanderWay way;
  final bool selected;
  final VoidCallback onTap;

  @override
  State<_WayRailTile> createState() => _WayRailTileState();
}

class _WayRailTileState extends State<_WayRailTile> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final selected = widget.selected;
    final foreground = selected ? colors.onSecondaryContainer : colors.onSurface;
    final iconColor = selected ? colors.primary : colors.onSurfaceVariant;
    final ring = focusRingColor(colors);

    return Semantics(
      button: true,
      selected: selected,
      label: widget.way.label,
      child: Material(
        color: selected ? colors.secondaryContainer : Colors.transparent,
        shape: RoundedRectangleBorder(
          borderRadius: context.controlRadius,
          side: _focused
              ? BorderSide(color: ring, width: 2)
              : selected
                  ? BorderSide(color: colors.outlineVariant)
                  : BorderSide.none,
        ),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: widget.onTap,
          onFocusChange: (focused) => setState(() => _focused = focused),
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 42),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
              child: Row(
                children: [
                  Icon(_wayIcon(widget.way), size: 18, color: iconColor),
                  const SizedBox(width: Space.m),
                  Expanded(
                    child: Text(
                      widget.way.label,
                      style: context.text.labelLarge?.copyWith(
                        color: foreground,
                        fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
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

class _RailLink extends StatefulWidget {
  const _RailLink({required this.icon, required this.label, required this.onTap});

  final IconData icon;
  final String label;
  final VoidCallback onTap;

  @override
  State<_RailLink> createState() => _RailLinkState();
}

class _RailLinkState extends State<_RailLink> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      button: true,
      label: widget.label,
      child: Material(
        color: Colors.transparent,
        shape: RoundedRectangleBorder(
          borderRadius: context.controlRadius,
          side: _focused ? BorderSide(color: focusRingColor(colors), width: 2) : BorderSide.none,
        ),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: widget.onTap,
          onFocusChange: (focused) => setState(() => _focused = focused),
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 40),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
              child: Row(
                children: [
                  Icon(widget.icon, size: 18, color: colors.onSurfaceVariant),
                  const SizedBox(width: Space.m),
                  Expanded(
                    child: Text(
                      widget.label,
                      style: context.text.bodyMedium?.copyWith(color: colors.onSurface),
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

/// Single-row horizontal destination strip for phones, portrait tablets, and TV.
class _WayRibbon extends StatelessWidget {
  const _WayRibbon({required this.wander});

  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    return Semantics(
      label: tr('Ways to wander'),
      child: SingleChildScrollView(
        key: const PageStorageKey('wander-ways'),
        scrollDirection: Axis.horizontal,
        child: Row(
          children: [
            for (final (index, way) in WanderWay.values.indexed) ...[
              if (index > 0) SizedBox(width: tv ? Space.m : Space.s),
              _WayPill(
                way: way,
                selected: wander.way == way,
                onTap: () {
                  Haptics.select();
                  wander.setWay(way);
                },
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _WayPill extends StatefulWidget {
  const _WayPill({
    required this.way,
    required this.selected,
    required this.onTap,
  });

  final WanderWay way;
  final bool selected;
  final VoidCallback onTap;

  @override
  State<_WayPill> createState() => _WayPillState();
}

class _WayPillState extends State<_WayPill> {
  bool _focused = false;

  void _onFocusChange(bool focused) {
    setState(() => _focused = focused);
    if (focused && mounted) {
      unawaited(
        Scrollable.ensureVisible(
          context,
          duration: _motionDuration(context, 200),
          alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final selected = widget.selected;
    final bg = selected ? colors.onSurface : colors.surfaceContainerLow;
    final fg = selected ? colors.surface : colors.onSurface;
    final ring = focusRingColor(colors);

    return AnimatedScale(
      scale: tv && _focused ? 1.04 : 1.0,
      duration: _motionDuration(context, 200),
      curve: Curves.easeOutCubic,
      child: Semantics(
        button: true,
        selected: selected,
        label: widget.way.label,
        child: Material(
          color: bg,
          shape: RoundedRectangleBorder(
            borderRadius: context.controlRadius,
            side: _focused
                ? BorderSide(color: ring, width: tv ? 3 : 2)
                : BorderSide(color: selected ? colors.onSurface : colors.outlineVariant),
          ),
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: widget.onTap,
            onFocusChange: _onFocusChange,
            child: ConstrainedBox(
              constraints: BoxConstraints(minHeight: tv ? 52 : 42),
              child: Padding(
                padding: EdgeInsets.symmetric(
                  horizontal: tv ? Space.l : Space.m,
                  vertical: tv ? Space.m : Space.s,
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(_wayIcon(widget.way), size: tv ? 22 : 18, color: fg),
                    const SizedBox(width: Space.s),
                    Text(
                      widget.way.label,
                      style: (tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
                        color: fg,
                        fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Main postcard stage: way masthead, restrained filters, and current encounter.
class _StageColumn extends StatelessWidget {
  const _StageColumn({
    required this.controller,
    required this.wander,
    required this.primaryFocusNode,
    required this.showWayHeading,
  });

  final AppController controller;
  final WanderController wander;
  final FocusNode primaryFocusNode;
  final bool showWayHeading;

  @override
  Widget build(BuildContext context) {
    final way = wander.way;
    final tv = Device.tv;
    final colors = context.colors;
    final showsFilters = way != WanderWay.daily && way != WanderWay.cinema;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (showWayHeading) ...[
          Row(
            children: [
              Icon(_wayIcon(way), size: 22, color: colors.primary),
              const SizedBox(width: Space.s),
              Expanded(
                child: Semantics(
                  header: true,
                  child: Text(
                    way.label,
                    style: context.text.headlineSmall?.copyWith(fontWeight: FontWeight.w700),
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.xs),
        ],
        Text(
          way.description,
          style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
            color: colors.onSurfaceVariant,
          ),
        ),
        if (showsFilters) ...[
          SizedBox(height: tv ? Space.l : Space.m),
          _FilterBar(wander: wander),
        ],
        SizedBox(height: tv ? Space.xl : Space.l),
        AnimatedSwitcher(
          duration: _motionDuration(context, 240),
          switchInCurve: Curves.easeOutCubic,
          switchOutCurve: Curves.easeInCubic,
          child: KeyedSubtree(
            key: ValueKey('${way.name}-${wander.state.name}-${wander.candidate?.videoId ?? ''}'),
            child: switch (way) {
              WanderWay.daily => _Daily(
                  controller: controller,
                  wander: wander,
                  primaryFocusNode: primaryFocusNode,
                ),
              WanderWay.cinema => _SingleEncounter(
                  controller: controller,
                  wander: wander,
                  candidate: wander.today('cinema'),
                  empty: tr('No film this week: the cinema collection is empty or turned off.'),
                  heading: tr('This week’s film'),
                  icon: AppIcons.filmSlate,
                  primaryFocusNode: primaryFocusNode,
                ),
              _ => _Encounter(
                  controller: controller,
                  wander: wander,
                  primaryFocusNode: primaryFocusNode,
                ),
            },
          ),
        ),
      ],
    );
  }
}

/// Restrained filter and sampling-rule bar: uses menus on desktop/tablet,
/// thumb-friendly bottom sheets on phones, and D-pad dialogs on TV.
class _FilterBar extends StatelessWidget {
  const _FilterBar({required this.wander});

  final WanderController wander;

  bool get _fixedSource => switch (wander.way) {
        WanderWay.window || WanderWay.radio || WanderWay.bottles => true,
        _ => false,
      };

  bool get _hasActiveFilters =>
      wander.topic != null || wander.language != null || (!_fixedSource && wander.source != null);

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final phone = Device.phone(context);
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

    Widget picker({
      required IconData icon,
      required String title,
      required String? value,
      required List<String?> values,
      required String Function(String?) label,
      required ValueChanged<String?> onSelected,
    }) {
      final changed = value != null;
      if (!phone && !tv) {
        return OptionChip<String?>(
          icon: icon,
          value: value,
          values: values,
          label: label,
          item: label,
          changed: changed,
          onSelected: onSelected,
        );
      }
      return _ModalFilterPill(
        icon: icon,
        label: label(value),
        selected: changed,
        onTap: () => unawaited(
          _openPicker(
            context,
            title: title,
            value: value,
            values: values,
            label: label,
            onSelected: onSelected,
          ),
        ),
      );
    }

    final controls = <Widget>[
      picker(
        icon: AppIcons.shapes,
        title: tr('All topics'),
        value: wander.topic,
        values: topics,
        label: (v) => v == null ? tr('All topics') : wanderTopicLabel(v),
        onSelected: wander.setTopic,
      ),
      picker(
        icon: AppIcons.translate,
        title: tr('All languages'),
        value: wander.language,
        values: languages,
        label: (v) => v == null ? tr('All languages') : _languageName(v),
        onSelected: wander.setLanguage,
      ),
      if (!_fixedSource)
        picker(
          icon: AppIcons.stack,
          title: tr('All collections'),
          value: wander.source,
          values: sources,
          label: (v) => v == null ? tr('All collections') : sourceName(v),
          onSelected: wander.setSource,
        ),
      if (tv || phone)
        _ModalFilterPill(
          icon: AppIcons.shuffle,
          label: wander.mode.label,
          selected: false,
          showCaret: false,
          onTap: () => unawaited(_pickMode(context, wander)),
        )
      else
        ActionChip(
          avatar: Icon(AppIcons.shuffle, size: 18, color: context.colors.onSurfaceVariant),
          label: Text(wander.mode.label),
          tooltip: wander.mode.rule,
          onPressed: () => unawaited(_pickMode(context, wander)),
        ),
      if (_hasActiveFilters)
        _ClearFiltersButton(
          onPressed: () {
            Haptics.select();
            wander.setTopic(null);
            wander.setLanguage(null);
            if (!_fixedSource) wander.setSource(null);
          },
        ),
    ];

    return Semantics(
      label: tr('Filters'),
      child: tv
          ? SingleChildScrollView(
              key: const PageStorageKey('wander-filters-tv'),
              scrollDirection: Axis.horizontal,
              child: Row(
                children: [
                  for (final (index, child) in controls.indexed) ...[
                    if (index > 0) const SizedBox(width: Space.m),
                    child,
                  ],
                ],
              ),
            )
          : Wrap(
              spacing: Space.s,
              runSpacing: Space.s,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: controls,
            ),
    );
  }
}

/// Wraps a nullable selection so dismissing a sheet returns null without
/// clearing the current filter.
class _PickOption<T> {
  const _PickOption(this.value);
  final T value;
}

Future<void> _openPicker(
  BuildContext context, {
  required String title,
  required String? value,
  required List<String?> values,
  required String Function(String?) label,
  required ValueChanged<String?> onSelected,
}) async {
  if (Device.tv) {
    final picked = await showAppDialog<_PickOption<String?>>(
      context: context,
      builder: (context) => _TvOptionDialog(
        title: title,
        current: value,
        values: values,
        label: label,
      ),
    );
    if (picked != null && picked.value != value) onSelected(picked.value);
    return;
  }

  final picked = await pickFromSheet<_PickOption<String?>>(
    context,
    [
      for (final v in values)
        (
          value: _PickOption<String?>(v),
          icon: null,
          label: label(v),
          selected: v == value,
        ),
    ],
    title: title,
  );
  if (picked != null && picked.value != value) {
    Haptics.select();
    onSelected(picked.value);
  }
}

class _ModalFilterPill extends StatefulWidget {
  const _ModalFilterPill({
    required this.icon,
    required this.label,
    required this.selected,
    required this.onTap,
    this.showCaret = true,
  });

  final IconData icon;
  final String label;
  final bool selected;
  final VoidCallback onTap;
  final bool showCaret;

  @override
  State<_ModalFilterPill> createState() => _ModalFilterPillState();
}

class _ModalFilterPillState extends State<_ModalFilterPill> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final fg = widget.selected ? colors.surface : colors.onSurface;
    final bg = widget.selected ? colors.onSurface : colors.surface;
    final ring = focusRingColor(colors);

    return AnimatedScale(
      scale: tv && _focused ? 1.04 : 1.0,
      duration: _motionDuration(context, 200),
      curve: Curves.easeOutCubic,
      child: Semantics(
        button: true,
        selected: widget.selected,
        label: widget.label,
        child: Material(
          color: bg,
          shape: RoundedRectangleBorder(
            borderRadius: context.controlRadius,
            side: _focused
                ? BorderSide(color: ring, width: tv ? 3 : 2)
                : BorderSide(color: widget.selected ? colors.onSurface : colors.outlineVariant),
          ),
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: widget.onTap,
            onFocusChange: (focused) => setState(() => _focused = focused),
            child: ConstrainedBox(
              constraints: BoxConstraints(minHeight: tv ? 48 : 38),
              child: Padding(
                padding: EdgeInsets.symmetric(
                  horizontal: tv ? Space.l : Space.m,
                  vertical: Space.s,
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(widget.icon, size: tv ? 20 : 18, color: fg),
                    const SizedBox(width: Space.s),
                    Flexible(
                      child: Text(
                        widget.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: (tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
                          color: fg,
                        ),
                      ),
                    ),
                    if (widget.showCaret) ...[
                      const SizedBox(width: Space.xs),
                      Icon(AppIcons.caretDown, size: tv ? 18 : 16, color: fg),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _ClearFiltersButton extends StatelessWidget {
  const _ClearFiltersButton({required this.onPressed});

  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    return TextButton.icon(
      style: tv
          ? TextButton.styleFrom(
              minimumSize: const Size(0, 48),
              padding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.s),
            )
          : null,
      icon: Icon(AppIcons.x, size: tv ? 18 : 16),
      label: Text(tr('Reset')),
      onPressed: onPressed,
    );
  }
}

/// D-pad friendly selection dialog used on TV instead of tiny dropdown menus.
class _TvOptionDialog extends StatelessWidget {
  const _TvOptionDialog({
    required this.title,
    required this.current,
    required this.values,
    required this.label,
  });

  final String title;
  final String? current;
  final List<String?> values;
  final String Function(String?) label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return AlertDialog(
      title: Text(title),
      content: SizedBox(
        width: dialogWidth(context, 480),
        height: math.min(440, MediaQuery.sizeOf(context).height * 0.6),
        child: ListView.separated(
          itemCount: values.length,
          separatorBuilder: (_, __) => const SizedBox(height: Space.xs),
          itemBuilder: (context, index) {
            final value = values[index];
            final selected = value == current;
            return ListTile(
              autofocus: selected || (current == null && index == 0),
              minTileHeight: 54,
              selected: selected,
              leading: Icon(selected ? AppIcons.check : null, size: 20),
              title: Text(label(value), style: context.text.titleSmall),
              shape: RoundedRectangleBorder(
                borderRadius: context.controlRadius,
                side: BorderSide(
                  color: selected ? colors.primary : colors.outlineVariant,
                ),
              ),
              onTap: () => Navigator.pop(context, _PickOption<String?>(value)),
            );
          },
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
      ],
    );
  }
}

Future<void> _pickMode(BuildContext context, WanderController wander) => showPanel<void>(
      context,
      (context) => _ModePanel(wander: wander),
    );

class _Encounter extends StatelessWidget {
  const _Encounter({
    required this.controller,
    required this.wander,
    required this.primaryFocusNode,
  });

  final AppController controller;
  final WanderController wander;
  final FocusNode primaryFocusNode;

  @override
  Widget build(BuildContext context) {
    final candidate = wander.candidate;
    final hasFilters = wander.topic != null || wander.language != null || wander.source != null;

    return switch (wander.state) {
      WanderState.idle => _Start(
          way: wander.way,
          mode: wander.mode,
          primaryFocusNode: primaryFocusNode,
          onStart: () => unawaited(wander.begin()),
          onPickMode: () => unawaited(_pickMode(context, wander)),
        ),
      WanderState.loading => _LoadingCard(way: wander.way),
      WanderState.ready when candidate != null => _CandidateCard(
          controller: controller,
          candidate: candidate,
          primaryFocusNode: primaryFocusNode,
          another: wander.way == WanderWay.radio || wander.mayChange
              ? () => unawaited(wander.another())
              : null,
          anotherLabel: wander.way == WanderWay.radio ? tr('Turn the dial') : tr('Meet another'),
        ),
      WanderState.exhausted => _NoteCard(
          icon: AppIcons.checkCircle,
          title: tr('You have met every video here once'),
          body: tr(
            'That was the whole pool for these choices. You can start again, or leave it here.',
          ),
          action: tr('Start again'),
          primaryFocusNode: primaryFocusNode,
          onAction: () => unawaited(wander.restart()),
        ),
      WanderState.empty => _NoteCard(
          icon: AppIcons.compass,
          title: tr('Nothing matches these choices'),
          body: wander.way == WanderWay.bottles
              ? tr(
                  'No drift bottles yet. Anyone can send one in on GitHub; it is added after a review.',
                )
              : tr('Nothing is loosened behind your back: change a filter, or add a collection.'),
          action: wander.way == WanderWay.bottles
              ? tr('Send a bottle')
              : hasFilters
                  ? tr('Reset')
                  : null,
          primaryFocusNode: primaryFocusNode,
          onAction: wander.way == WanderWay.bottles
              ? () => unawaited(
                    openExternal(
                      'https://github.com/0x696c757a696f/lumtub/issues/new?template=wander_bottle.yml',
                    ),
                  )
              : hasFilters
                  ? () {
                      wander.setTopic(null);
                      wander.setLanguage(null);
                      wander.setSource(null);
                    }
                  : null,
        ),
      _ => _NoteCard(
          icon: AppIcons.warningCircle,
          title: tr('Could not pick a video'),
          body: wander.error ?? '',
          action: tr('Try again'),
          primaryFocusNode: primaryFocusNode,
          onAction: () => unawaited(wander.restart()),
        ),
    };
  }
}

class _SingleEncounter extends StatelessWidget {
  const _SingleEncounter({
    required this.controller,
    required this.wander,
    required this.candidate,
    required this.empty,
    required this.heading,
    required this.icon,
    required this.primaryFocusNode,
  });

  final AppController controller;
  final WanderController wander;
  final WanderCandidate? candidate;
  final String empty;
  final String heading;
  final IconData icon;
  final FocusNode primaryFocusNode;

  @override
  Widget build(BuildContext context) {
    if (candidate == null && wander.isChecking) {
      return _LoadingCard(way: wander.way);
    }
    if (candidate == null) {
      return _NoteCard(icon: icon, title: empty, body: '');
    }
    return _CandidateCard(
      controller: controller,
      candidate: candidate!,
      kicker: heading,
      kickerIcon: icon,
      primaryFocusNode: primaryFocusNode,
    );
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

/// Before the first pick: a calm postcard invitation with one primary button,
/// honouring W-F02 (nothing is fetched or played until asked).
class _Start extends StatelessWidget {
  const _Start({
    required this.way,
    required this.mode,
    required this.primaryFocusNode,
    required this.onStart,
    required this.onPickMode,
  });

  final WanderWay way;
  final WanderMode mode;
  final FocusNode primaryFocusNode;
  final VoidCallback onStart;
  final VoidCallback onPickMode;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final growth = textGrowth(context);
    final buttonLabel =
        way == WanderWay.radio ? tr('Switch on the radio') : tr('Take me somewhere');
    final emblemIcon = _wayIcon(way);

    final emblem = Container(
      width: tv ? 132 : 108,
      height: tv ? 132 : 108,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: colors.primary.withValues(alpha: 0.10),
        border: Border.all(color: colors.outlineVariant),
      ),
      alignment: Alignment.center,
      child: Container(
        width: tv ? 88 : 72,
        height: tv ? 88 : 72,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: colors.surface,
          border: Border.all(color: colors.outlineVariant),
        ),
        alignment: Alignment.center,
        child: Icon(emblemIcon, size: tv ? 42 : 34, color: colors.primary),
      ),
    );

    final primaryButton = _TvFocusButton(
      focusNode: primaryFocusNode,
      child: FilledButton.icon(
        focusNode: primaryFocusNode,
        style: FilledButton.styleFrom(
          minimumSize: Size(phone ? double.infinity : 0, tv ? 56 : 48),
          padding: EdgeInsets.symmetric(
            horizontal: tv ? Space.xxl : Space.xl,
            vertical: Space.m,
          ),
        ),
        icon: Icon(way == WanderWay.radio ? AppIcons.radio : AppIcons.compass, size: tv ? 22 : 18),
        label: Text(
          buttonLabel,
          style: tv ? context.text.titleMedium?.copyWith(color: colors.surface) : null,
        ),
        onPressed: onStart,
      ),
    );

    final ruleLink = TextButton.icon(
      style: tv
          ? TextButton.styleFrom(
              minimumSize: const Size(0, 48),
              padding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.s),
            )
          : null,
      icon: Icon(AppIcons.shuffle, size: tv ? 20 : 16, color: colors.onSurfaceVariant),
      label: Text(
        mode.label,
        style: (tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
          color: colors.onSurfaceVariant,
        ),
      ),
      onPressed: onPickMode,
    );

    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: LayoutBuilder(
        builder: (context, box) {
          final wide = box.maxWidth >= 620 * math.min(growth, 1.35);
          if (wide) {
            return Padding(
              padding: EdgeInsets.symmetric(
                horizontal: tv ? Space.xxxl : Space.xxl,
                vertical: tv ? Space.huge : Space.xxxl,
              ),
              child: Row(
                children: [
                  Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      emblem,
                      const SizedBox(height: Space.m),
                      Text(
                        way.label,
                        style: context.text.labelMedium?.copyWith(
                          color: colors.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                  SizedBox(width: tv ? Space.xxxl : Space.xxl),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(
                          tr(
                            'There are still many good things in the world, waiting to meet you by chance.',
                          ),
                          style: (tv ? context.text.headlineMedium : context.text.headlineSmall)
                              ?.copyWith(fontWeight: FontWeight.w600),
                        ),
                        const SizedBox(height: Space.m),
                        Text(
                          mode.rule,
                          style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
                            color: colors.onSurfaceVariant,
                          ),
                        ),
                        SizedBox(height: tv ? Space.xxl : Space.xl),
                        Wrap(
                          spacing: Space.m,
                          runSpacing: Space.s,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [primaryButton, ruleLink],
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            );
          }

          return Padding(
            padding: EdgeInsets.symmetric(
              horizontal: phone ? Space.l : Space.xl,
              vertical: Space.xxl,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                emblem,
                const SizedBox(height: Space.l),
                Text(
                  tr(
                    'There are still many good things in the world, waiting to meet you by chance.',
                  ),
                  textAlign: TextAlign.center,
                  style: context.text.titleLarge?.copyWith(fontWeight: FontWeight.w600),
                ),
                const SizedBox(height: Space.xl),
                primaryButton,
                const SizedBox(height: Space.s),
                ruleLink,
              ],
            ),
          );
        },
      ),
    );
  }
}

class _LoadingCard extends StatelessWidget {
  const _LoadingCard({required this.way});

  final WanderWay way;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: Space.xl, vertical: Space.huge),
        child: Center(
          child: Semantics(
            liveRegion: true,
            label: tr('Checking…'),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                const CircularProgressIndicator(),
                const SizedBox(height: Space.l),
                Text(
                  tr('Checking…'),
                  style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _NoteCard extends StatelessWidget {
  const _NoteCard({
    required this.icon,
    required this.title,
    required this.body,
    this.action,
    this.onAction,
    this.primaryFocusNode,
  });

  final IconData icon;
  final String title;
  final String body;
  final String? action;
  final VoidCallback? onAction;
  final FocusNode? primaryFocusNode;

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
        padding: const EdgeInsets.symmetric(horizontal: Space.xl, vertical: Space.xxxl),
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
                    shape: BoxShape.circle,
                    color: colors.surfaceContainerHigh,
                  ),
                  alignment: Alignment.center,
                  child: Icon(icon, size: tv ? 34 : 28, color: colors.onSurfaceVariant),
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
                  const SizedBox(height: Space.xl),
                  _TvFocusButton(
                    focusNode: primaryFocusNode,
                    child: OutlinedButton(
                      focusNode: primaryFocusNode,
                      style: OutlinedButton.styleFrom(
                        minimumSize: Size(0, tv ? 52 : 44),
                        padding: EdgeInsets.symmetric(
                          horizontal: tv ? Space.xxl : Space.xl,
                          vertical: Space.m,
                        ),
                      ),
                      onPressed: onAction,
                      child: Text(action!),
                    ),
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
class _CandidateCard extends StatefulWidget {
  const _CandidateCard({
    required this.controller,
    required this.candidate,
    this.another,
    this.anotherLabel,
    this.kicker,
    this.kickerIcon,
    this.primaryFocusNode,
  });

  final AppController controller;
  final WanderCandidate candidate;
  final VoidCallback? another;
  final String? anotherLabel;
  final String? kicker;
  final IconData? kickerIcon;
  final FocusNode? primaryFocusNode;

  /// The narrowest width at which the picture and details sit side by side.
  static const sideBySide = 680.0;

  @override
  State<_CandidateCard> createState() => _CandidateCardState();
}

class _CandidateCardState extends State<_CandidateCard> {
  void _play() {
    final item = widget.candidate.entry.item;
    // Only this video: the queue holds nothing after it, so the wander does
    // not roll on by itself (W-F02).
    unawaited(widget.controller.play(item, from: [item]));
  }

  void _toggleFavorite() {
    final library = widget.controller.library;
    if (library == null) return;
    Haptics.select();
    setState(() => library.toggleFavorite(widget.candidate.entry.item));
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final growth = textGrowth(context);
    final candidate = widget.candidate;
    final entry = candidate.entry;
    final item = entry.item;
    final library = widget.controller.library;
    final favorite = library?.isFavorite(item.id) ?? false;

    final picture = _PostcardPicture(
      item: item,
      live: entry.live,
      onPlay: _play,
    );

    final details = _PostcardDetails(
      candidate: candidate,
      kicker: widget.kicker,
      kickerIcon: widget.kickerIcon,
      favorite: favorite,
      hasLibrary: library != null,
      anotherLabel: widget.anotherLabel,
      primaryFocusNode: widget.primaryFocusNode,
      onPlay: _play,
      onAnother: widget.another,
      onToggleFavorite: _toggleFavorite,
      onWritePostcard: () => unawaited(writePostcard(context, item, Duration.zero)),
    );

    return Semantics(
      container: true,
      child: LayoutBuilder(
        builder: (context, box) {
          final split =
              tv ? box.maxWidth >= 680 : box.maxWidth >= _CandidateCard.sideBySide * growth;

          return DecoratedBox(
            decoration: BoxDecoration(
              color: colors.surfaceContainerLow,
              borderRadius: context.cardRadius,
              border: Border.all(color: colors.outlineVariant),
            ),
            child: Padding(
              padding: EdgeInsets.all(
                tv
                    ? Space.xl
                    : phone
                        ? Space.m
                        : Space.l,
              ),
              child: split
                  ? Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Expanded(flex: 11, child: picture),
                        SizedBox(width: tv ? Space.xxl : Space.xl),
                        Expanded(flex: 9, child: details),
                      ],
                    )
                  : Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        picture,
                        SizedBox(height: phone ? Space.m : Space.l),
                        details,
                      ],
                    ),
            ),
          );
        },
      ),
    );
  }
}

/// The postcard's visual window: 16:9 thumbnail, gentle hover response, live
/// marker, and duration badge. Tapping plays immediately.
class _PostcardPicture extends StatefulWidget {
  const _PostcardPicture({
    required this.item,
    required this.live,
    required this.onPlay,
  });

  final VideoItem item;
  final bool live;
  final VoidCallback onPlay;

  @override
  State<_PostcardPicture> createState() => _PostcardPictureState();
}

class _PostcardPictureState extends State<_PostcardPicture> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final duration = _motionDuration(context, 220);

    return ClipRRect(
      borderRadius: context.thumbnailRadius,
      child: AspectRatio(
        aspectRatio: 16 / 9,
        child: ColoredBox(
          color: colors.surfaceContainerHighest,
          // A tap on the picture plays, as Play below does (which screen
          // readers and TV D-pad focus use).
          child: ExcludeSemantics(
            child: MouseRegion(
              onEnter: (_) => setState(() => _hovered = true),
              onExit: (_) => setState(() => _hovered = false),
              child: Stack(
                fit: StackFit.expand,
                children: [
                  Image(
                    image: CachedThumbnail(widget.item.thumbnail, null),
                    fit: BoxFit.cover,
                    excludeFromSemantics: true,
                    errorBuilder: (_, __, ___) => Center(
                      child: Icon(
                        AppIcons.filmSlate,
                        size: 40,
                        color: colors.onSurfaceVariant,
                      ),
                    ),
                  ),
                  // Soft edge scrim so the duration and live pills remain
                  // legible over bright frames in every theme.
                  const DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        stops: [0.55, 1.0],
                        colors: [Color(0x00000000), Color(0x8A000000)],
                      ),
                    ),
                  ),
                  Center(
                    child: AnimatedScale(
                      scale: _hovered ? 1.08 : 1.0,
                      duration: duration,
                      curve: Curves.easeOutCubic,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: _hovered ? const Color(0xB3000000) : const Color(0x78000000),
                          shape: BoxShape.circle,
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
                  if (widget.live)
                    PositionedDirectional(
                      start: Space.s,
                      top: Space.s,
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
                                style: context.text.labelSmall?.copyWith(color: Colors.white),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  PositionedDirectional(
                    end: Space.s,
                    bottom: Space.s,
                    child: WithVideoFacts(
                      widget.item,
                      builder: (context, item) => item.durationLabel.isEmpty
                          ? const SizedBox.shrink()
                          : DurationBadge(item.durationLabel),
                    ),
                  ),
                  Positioned.fill(
                    child: Material(
                      type: MaterialType.transparency,
                      child: InkWell(
                        key: const ValueKey('wander-thumbnail'),
                        canRequestFocus: false,
                        onTap: widget.onPlay,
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

/// The postcard's written side: channel, title, metadata, curator's words,
/// provenance, and actions.
class _PostcardDetails extends StatelessWidget {
  const _PostcardDetails({
    required this.candidate,
    required this.favorite,
    required this.hasLibrary,
    required this.onPlay,
    required this.onToggleFavorite,
    required this.onWritePostcard,
    this.kicker,
    this.kickerIcon,
    this.anotherLabel,
    this.primaryFocusNode,
    this.onAnother,
  });

  final WanderCandidate candidate;
  final bool favorite;
  final bool hasLibrary;
  final VoidCallback onPlay;
  final VoidCallback onToggleFavorite;
  final VoidCallback onWritePostcard;
  final String? kicker;
  final IconData? kickerIcon;
  final String? anotherLabel;
  final FocusNode? primaryFocusNode;
  final VoidCallback? onAnother;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final entry = candidate.entry;
    final note = candidate.note;
    final meta = [
      if (entry.live) tr('Live now'),
      ...candidate.languages.map(_languageName),
      ...candidate.topics.take(2).map(wanderTopicLabel),
      if (entry.publishedAt case final published?) '${published.year}',
    ].join(' · ');

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (kicker case final kickerText?) ...[
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (kickerIcon case final icon?) ...[
                Icon(icon, size: tv ? 18 : 16, color: colors.primary),
                const SizedBox(width: Space.xs),
              ],
              Flexible(
                child: Text(
                  kickerText,
                  style: (tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
                    color: colors.primary,
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.s),
        ],
        if (entry.channel.isNotEmpty) ...[
          Row(
            children: [
              ExcludeSemantics(
                child: ChannelAvatar(
                  name: entry.channel,
                  radius: tv ? 16 : 13,
                  channelId: entry.channelId.isEmpty ? null : entry.channelId,
                ),
              ),
              const SizedBox(width: Space.s),
              Expanded(
                child: Text(
                  entry.channel,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                    fontWeight: FontWeight.w600,
                    color: colors.onSurfaceVariant,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.s),
        ],
        Text(
          entry.title,
          style: (tv
                  ? context.text.headlineMedium
                  : phone
                      ? context.text.titleLarge
                      : context.text.headlineSmall)
              ?.copyWith(fontWeight: FontWeight.w700),
        ),
        if (meta.isNotEmpty) ...[
          const SizedBox(height: Space.xs),
          Text(
            meta,
            style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
              color: colors.onSurfaceVariant,
            ),
          ),
        ],
        if (note.isNotEmpty) ...[
          const SizedBox(height: Space.l),
          // What the person who chose it wrote, framed as a postcard note.
          // Clipped rather than given a radius: a border on one side only
          // cannot be rounded, and skins with square corners would assert.
          ClipRRect(
            borderRadius: context.controlRadius,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: colors.surfaceContainer,
                border: BorderDirectional(
                  start: BorderSide(color: colors.primary, width: 3),
                ),
              ),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.m),
                child: Text(
                  note,
                  style: (tv ? context.text.titleMedium : context.text.bodyLarge)?.copyWith(
                    fontStyle: FontStyle.italic,
                    fontWeight: FontWeight.w400,
                    color: colors.onSurface,
                  ),
                ),
              ),
            ),
          ),
        ],
        const SizedBox(height: Space.l),
        for (final r in candidate.references.take(3))
          Padding(
            padding: const EdgeInsets.only(bottom: Space.xs),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Padding(
                  padding: const EdgeInsets.only(top: Space.xs / 2),
                  child: Icon(
                    r.official ? AppIcons.sealCheck : (found(r) ? AppIcons.compass : AppIcons.link),
                    size: tv ? 18 : 15,
                    color: colors.onSurfaceVariant,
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
                    style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
                      color: colors.onSurfaceVariant,
                    ),
                  ),
                ),
              ],
            ),
          ),
        if (candidate.references.length > 3)
          Padding(
            padding: const EdgeInsets.only(top: Space.xs),
            child: Text(
              tr('{0} more collections chose it too', ['${candidate.references.length - 3}']),
              style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
                color: colors.onSurfaceVariant,
              ),
            ),
          ),
        const SizedBox(height: Space.xl),
        _ActionBar(
          favorite: favorite,
          hasLibrary: hasLibrary,
          anotherLabel: anotherLabel,
          primaryFocusNode: primaryFocusNode,
          onPlay: onPlay,
          onAnother: onAnother,
          onToggleFavorite: onToggleFavorite,
          onWritePostcard: onWritePostcard,
        ),
      ],
    );
  }
}

/// Primary and secondary postcard actions, laid out for thumb reach on phones,
/// crisp inline grouping on desktop, and bold focus frames on TV.
class _ActionBar extends StatelessWidget {
  const _ActionBar({
    required this.favorite,
    required this.hasLibrary,
    required this.onPlay,
    required this.onToggleFavorite,
    required this.onWritePostcard,
    this.anotherLabel,
    this.primaryFocusNode,
    this.onAnother,
  });

  final bool favorite;
  final bool hasLibrary;
  final VoidCallback onPlay;
  final VoidCallback onToggleFavorite;
  final VoidCallback onWritePostcard;
  final String? anotherLabel;
  final FocusNode? primaryFocusNode;
  final VoidCallback? onAnother;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final phone = Device.phone(context);
    final growth = textGrowth(context);
    final minHeight = tv ? 54.0 : (phone ? 48.0 : 42.0);
    final iconSize = tv ? 22.0 : 18.0;

    final playButton = _TvFocusButton(
      focusNode: primaryFocusNode,
      child: FilledButton.icon(
        focusNode: primaryFocusNode,
        style: FilledButton.styleFrom(
          minimumSize: Size(0, minHeight),
          padding: EdgeInsets.symmetric(horizontal: tv ? Space.xl : Space.l, vertical: Space.s),
        ),
        icon: Icon(AppIcons.playCircle, size: iconSize),
        label: Text(tr('Play')),
        onPressed: onPlay,
      ),
    );

    final anotherButton = onAnother == null
        ? null
        : _TvFocusButton(
            child: OutlinedButton.icon(
              style: OutlinedButton.styleFrom(
                minimumSize: Size(0, minHeight),
                padding:
                    EdgeInsets.symmetric(horizontal: tv ? Space.xl : Space.l, vertical: Space.s),
              ),
              icon: Icon(AppIcons.shuffle, size: iconSize),
              label: Text(anotherLabel ?? tr('Meet another')),
              onPressed: onAnother,
            ),
          );

    final favoriteButton = !hasLibrary
        ? null
        : _TvFocusButton(
            child: OutlinedButton.icon(
              style: OutlinedButton.styleFrom(
                minimumSize: Size(0, minHeight),
                padding:
                    EdgeInsets.symmetric(horizontal: tv ? Space.l : Space.m, vertical: Space.s),
              ),
              icon: Icon(
                favorite ? AppIcons.heartFill : AppIcons.heart,
                size: iconSize,
                color: favorite ? context.colors.primary : null,
              ),
              label: Text(favorite ? tr('In favorites') : tr('Add to favorites')),
              onPressed: onToggleFavorite,
            ),
          );

    final postcardButton = _TvFocusButton(
      child: OutlinedButton.icon(
        style: OutlinedButton.styleFrom(
          minimumSize: Size(0, minHeight),
          padding: EdgeInsets.symmetric(horizontal: tv ? Space.l : Space.m, vertical: Space.s),
        ),
        icon: Icon(AppIcons.paperPlaneRight, size: iconSize),
        label: Text(tr('Postcard')),
        onPressed: onWritePostcard,
      ),
    );

    if (phone && growth <= 1.35) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(flex: 5, child: playButton),
              if (anotherButton != null) ...[
                const SizedBox(width: Space.s),
                Expanded(flex: 5, child: anotherButton),
              ],
            ],
          ),
          const SizedBox(height: Space.s),
          Wrap(
            spacing: Space.s,
            runSpacing: Space.s,
            children: [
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

/// 每日一遇: a poem, a piece of music, and something worth knowing, the
/// same for everyone today, and then the end (W-F12). Nothing counts days.
class _Daily extends StatelessWidget {
  const _Daily({
    required this.controller,
    required this.wander,
    required this.primaryFocusNode,
  });

  final AppController controller;
  final WanderController wander;
  final FocusNode primaryFocusNode;

  @override
  Widget build(BuildContext context) {
    final picks = [
      (tr('A poem'), AppIcons.bookOpen, wander.today('poem')),
      (tr('Some music'), AppIcons.musicNote, wander.today('music')),
      (tr('Something worth knowing'), AppIcons.lightbulb, wander.today('curiosity')),
    ];
    if (wander.isChecking) {
      return _LoadingCard(way: wander.way);
    }

    var focusedFirst = false;
    final cards = <Widget>[];
    for (final (heading, icon, pick) in picks) {
      if (pick == null) continue;
      final node = !focusedFirst ? primaryFocusNode : null;
      focusedFirst = true;
      cards.add(
        _CandidateCard(
          controller: controller,
          candidate: pick,
          kicker: heading,
          kickerIcon: icon,
          primaryFocusNode: node,
        ),
      );
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (index, card) in cards.indexed) ...[
          if (index > 0) const SizedBox(height: Space.xl),
          card,
        ],
        const SizedBox(height: Space.xxl),
        Center(
          child: Text(
            tr('That is all for today. There will be more tomorrow.'),
            textAlign: TextAlign.center,
            style: context.text.bodyLarge?.copyWith(color: context.colors.onSurfaceVariant),
          ),
        ),
      ],
    );
  }
}

/// Secondary tools below the stage on phone, portrait tablet, and TV.
class _UtilityBar extends StatelessWidget {
  const _UtilityBar({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final tv = Device.tv;
    final buttonStyle = tv
        ? OutlinedButton.styleFrom(
            minimumSize: const Size(0, 50),
            padding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.s),
          )
        : null;

    Widget action(IconData icon, String label, VoidCallback onPressed) {
      if (tv) {
        return _TvFocusButton(
          child: OutlinedButton.icon(
            style: buttonStyle,
            icon: Icon(icon, size: 20),
            label: Text(label),
            onPressed: onPressed,
          ),
        );
      }
      return TextButton.icon(
        icon: Icon(icon, size: 18),
        label: Text(label),
        onPressed: onPressed,
      );
    }

    return Wrap(
      spacing: tv ? Space.m : Space.s,
      runSpacing: tv ? Space.m : Space.xs,
      children: [
        action(
          AppIcons.stack,
          tr('Manage my collections'),
          () => unawaited(openWanderCollections(context, controller)),
        ),
        action(
          AppIcons.chartBar,
          tr('Pool and rules'),
          () => unawaited(openWanderPool(context, controller)),
        ),
        action(
          AppIcons.paperPlaneRight,
          tr('Open a postcard'),
          () => unawaited(openPostcardLink(context, controller)),
        ),
      ],
    );
  }
}

/// Gives TV buttons an unmistakable focus scale and ring from 3 meters away,
/// while staying invisible on touch and pointer devices.
class _TvFocusButton extends StatefulWidget {
  const _TvFocusButton({required this.child, this.focusNode});

  final Widget child;
  final FocusNode? focusNode;

  @override
  State<_TvFocusButton> createState() => _TvFocusButtonState();
}

class _TvFocusButtonState extends State<_TvFocusButton> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    if (!Device.tv) return widget.child;
    final ring = focusRingColor(context.colors);
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onFocusChange: (focused) => setState(() => _focused = focused),
      child: AnimatedScale(
        scale: _focused ? 1.04 : 1.0,
        duration: _motionDuration(context, 200),
        curve: Curves.easeOutCubic,
        child: DecoratedBox(
          position: DecorationPosition.foreground,
          decoration: BoxDecoration(
            borderRadius: context.controlRadius,
            border: _focused ? Border.all(color: ring, width: 3) : null,
          ),
          child: widget.child,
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
  late WanderHeat _heat = widget.wander.heat;
  late bool _beforeAi = widget.wander.beforeAi;
  bool _forgot = false;

  bool get _allZero => _heat.hot == 0 && _heat.cold == 0 && _heat.other == 0;

  Widget _weight(String label, String help, int value, ValueChanged<int> onChanged) {
    final max = widget.wander.maxWeight;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Expanded(child: Text(label, style: context.text.bodyMedium)),
            Text('$value', style: context.text.labelLarge),
          ],
        ),
        Slider(
          value: value.clamp(0, max).toDouble(),
          max: max.toDouble(),
          divisions: max,
          label: '$value',
          semanticFormatterCallback: (v) => '$label ${v.round()}',
          onChanged: (v) => setState(() => onChanged(v.round())),
        ),
        Text(
          help,
          style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
        ),
        const SizedBox(height: Space.s),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return PanelDialog(
      title: Text(tr('How the next video is picked')),
      scrollable: true,
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
        FilledButton(
          onPressed: _allZero
              ? null
              : () {
                  unawaited(widget.wander.setMode(_mode, dimensions: _balance));
                  if (_heat != widget.wander.heat || _beforeAi != widget.wander.beforeAi) {
                    unawaited(widget.wander.setPicking(heat: _heat, beforeAi: _beforeAi));
                  }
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
                  Padding(
                    padding: const EdgeInsets.only(bottom: Space.xs),
                    // A Material of its own, so the tile's ink shows on
                    // the highlighted background.
                    child: Material(
                      color: m == _mode ? colors.surfaceContainer : Colors.transparent,
                      clipBehavior: Clip.antiAlias,
                      shape: RoundedRectangleBorder(
                        borderRadius: context.controlRadius,
                        side: BorderSide(
                          color: m == _mode ? colors.outline : colors.outlineVariant,
                        ),
                      ),
                      child: RadioListTile<WanderMode>(
                        value: m,
                        title: Text(m.label),
                        subtitle: Text(m.rule),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          if (_mode == WanderMode.free) ...[
            const SizedBox(height: Space.m),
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
          const SizedBox(height: Space.l),
          Text(tr('Popularity'), style: context.text.titleSmall),
          const SizedBox(height: Space.xs),
          Text(
            tr('How likely each kind is at every pick. Equal weights pick as if there were none; 0 leaves a kind out.'),
            style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
          ),
          const SizedBox(height: Space.s),
          _weight(
            tr('Popular of all time'),
            tr('Found by Wander’s own searches, sorted by views of all time: at least 100K views.'),
            _heat.hot,
            (v) => _heat = _heat.copyWith(hot: v),
          ),
          _weight(
            tr('Little known'),
            tr('Found by Wander’s own searches: 1K to 50K views, at least 4 minutes, a month old or more.'),
            _heat.cold,
            (v) => _heat = _heat.copyWith(cold: v),
          ),
          _weight(
            tr('Everything else'),
            tr('Videos people chose, new uploads of the channels they follow, and the live cameras and old videos Wander found.'),
            _heat.other,
            (v) => _heat = _heat.copyWith(other: v),
          ),
          if (_allZero)
            Text(
              tr('At least one kind needs a weight above 0.'),
              style: context.text.bodySmall?.copyWith(color: colors.error),
            ),
          const SizedBox(height: Space.s),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            value: _beforeAi,
            onChanged: (v) => setState(() => _beforeAi = v),
            title: Text(tr('Only from before generative AI')),
            subtitle: Text(tr(
                'Only videos published before 30 November 2022, when ChatGPT came out. Live cameras are not affected.')),
          ),
          const SizedBox(height: Space.s),
          Text(
            tr('Videos Wander showed lately wait while others are left, so a wander rarely repeats. Only their IDs are kept, on this device.'),
            style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
          ),
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: TextButton(
              onPressed: _forgot
                  ? null
                  : () {
                      unawaited(widget.wander.forgetShown());
                      setState(() => _forgot = true);
                    },
              child: Text(
                  _forgot ? tr('Every video may come again') : tr('Let shown videos come again')),
            ),
          ),
          const SizedBox(height: Space.l),
          DecoratedBox(
            decoration: BoxDecoration(
              color: colors.surfaceContainerLow,
              borderRadius: context.controlRadius,
              border: Border.all(color: colors.outlineVariant),
            ),
            child: Padding(
              padding: const EdgeInsets.all(Space.m),
              child: Text(
                tr(
                  'Picks use your system’s secure random numbers, on this device. Nothing you watched and no paid placement change the chances; view counts count only through the weights above.',
                ),
                style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
              ),
            ),
          ),
        ],
      ),
    );
  }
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

Duration _motionDuration(BuildContext context, int milliseconds) =>
    MediaQuery.disableAnimationsOf(context) ? Duration.zero : Duration(milliseconds: milliseconds);

bool found(WanderReference r) => r.source == 'found';
