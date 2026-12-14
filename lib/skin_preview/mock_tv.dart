import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../skins/skin.dart';
import '../ui/app_icons.dart';
import '../ui/motion.dart';
import '../ui/skin_paint.dart';
import '../ui/theme.dart';
import '../ui/tv/tv_layout.dart';
import '../ui/tv/tv_nav.dart';

/// A made-up video: title, channel, length and two colours for its picture.
typedef MockVideo = (String, String, String, int, int);

/// Lumtub on a TV, as docs/TV.md lays it out: the app's own side menu,
/// the focused video's details at the top, rows of large cards that grow
/// and take a ring when the remote (or here the mouse) is on them, and the
/// player's bars. The arrow keys move the focus as a remote would.
class MockTv extends StatefulWidget {
  const MockTv({super.key, required this.skin, required this.videos, this.watching = false});
  final Skin skin;
  final List<MockVideo> videos;
  final bool watching;

  @override
  State<MockTv> createState() => _MockTvState();
}

class _MockTvState extends State<MockTv> {
  final _menu = FocusNode(debugLabel: 'preview tv menu');
  var _place = 0;
  late var _watching = widget.watching;
  late MockVideo _focused = widget.videos.first;

  @override
  void didUpdateWidget(MockTv old) {
    super.didUpdateWidget(old);
    if (old.watching != widget.watching) _watching = widget.watching;
  }

  @override
  void dispose() {
    _menu.dispose();
    super.dispose();
  }

  static final _pages = <(IconData, IconData, String)>[
    (AppIcons.house, AppIcons.houseFill, 'Home'),
    (AppIcons.compass, AppIcons.compassFill, 'Explore'),
    (AppIcons.stack, AppIcons.stackFill, 'Subscriptions'),
    (AppIcons.clockCounterClockwise, AppIcons.clockCounterClockwiseFill, 'History'),
    (AppIcons.filmReel, AppIcons.filmReelFill, 'Playlists'),
    (AppIcons.arrowCircleDown, AppIcons.arrowCircleDownFill, 'Downloads'),
  ];

  TvNavEntry _entry(int i) => TvNavEntry(
        icon: _pages[i].$1,
        selectedIcon: _pages[i].$2,
        label: _pages[i].$3,
        selected: i == _place,
        onSelect: () => setState(() {
          _place = i;
          _watching = false;
        }),
      );

  @override
  Widget build(BuildContext context) {
    if (_watching) {
      return CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.escape): () => setState(() => _watching = false),
        },
        child: _Player(video: _focused, onBack: () => setState(() => _watching = false)),
      );
    }
    return SkinBackdrop(
      skin: widget.skin,
      child: Padding(
        padding: TvLayout.safeArea,
        child: Stack(children: [
          Padding(
            padding: const EdgeInsetsDirectional.only(start: TvLayout.navClosed),
            child: FocusTraversalGroup(
              child: _Home(
                videos: widget.videos,
                focused: _focused,
                onFocus: (v) => setState(() => _focused = v),
                onOpen: (v) => setState(() {
                  _focused = v;
                  _watching = true;
                }),
              ),
            ),
          ),
          TvNav(
            focusNode: _menu,
            top: [
              TvNavEntry(
                  icon: AppIcons.magnifyingGlass,
                  selectedIcon: AppIcons.magnifyingGlass,
                  label: 'Search',
                  onSelect: () {}),
            ],
            pages: [for (var i = 0; i < _pages.length; i++) _entry(i)],
            bottom: [
              TvNavEntry(
                  icon: AppIcons.gear,
                  selectedIcon: AppIcons.gearFill,
                  label: 'Settings',
                  onSelect: () {}),
            ],
          ),
        ]),
      ),
    );
  }
}

class _Home extends StatelessWidget {
  const _Home(
      {required this.videos, required this.focused, required this.onFocus, required this.onOpen});
  final List<MockVideo> videos;
  final MockVideo focused;
  final ValueChanged<MockVideo> onFocus;
  final ValueChanged<MockVideo> onOpen;

  @override
  Widget build(BuildContext context) {
    final text = context.text;
    final colors = context.colors;
    Widget row(String title, Iterable<MockVideo> items, {bool first = false}) =>
        Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(AppStyle.pagePadding, Space.l, 0, Space.s),
            child: Text(title, style: text.titleLarge?.copyWith(color: colors.onSurface)),
          ),
          SizedBox(
            height: _Card.heightFor(context) + Space.l * 2,
            child: ListView(
              scrollDirection: Axis.horizontal,
              padding:
                  const EdgeInsets.symmetric(horizontal: AppStyle.pagePadding, vertical: Space.l),
              children: [
                for (final (i, v) in items.indexed) ...[
                  if (i > 0) const SizedBox(width: TvLayout.gap),
                  _Card(
                      video: v,
                      autofocus: first && i == 0,
                      onFocus: () => onFocus(v),
                      onOpen: () => onOpen(v)),
                ],
              ],
            ),
          ),
        ]);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      SizedBox(
        height: TvLayout.heroHeight,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(AppStyle.pagePadding, Space.l, Space.xl, Space.s),
          child: Column(
              mainAxisAlignment: MainAxisAlignment.end,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(focused.$2, style: text.titleSmall?.copyWith(color: colors.onSurfaceVariant)),
                const SizedBox(height: Space.xs),
                Text(focused.$1,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: text.headlineMedium?.copyWith(color: colors.onSurface)),
                const SizedBox(height: Space.s),
                Text('86K views · 3 days ago · ${focused.$3}',
                    style: text.bodyMedium?.copyWith(color: colors.onSurfaceVariant)),
              ]),
        ),
      ),
      Expanded(
        child: ListView(children: [
          row('Continue watching', videos.take(6), first: true),
          row('Recommended', videos.skip(6)),
        ]),
      ),
    ]);
  }
}

class _Card extends StatefulWidget {
  const _Card(
      {required this.video, required this.onFocus, required this.onOpen, this.autofocus = false});
  final MockVideo video;
  final VoidCallback onFocus;
  final VoidCallback onOpen;
  final bool autofocus;

  /// The picture, two lines of title (bodyMedium) and the channel
  /// (bodySmall), and the room a skin leaves round the card.
  static double heightFor(BuildContext context) {
    final scaler = MediaQuery.textScalerOf(context);
    final padding = _padding(context);
    return (TvLayout.cardWidth - 2 * padding) * 9 / 16 +
        Space.s +
        scaler.scale(14) * 20 / 14 * 2 +
        scaler.scale(12) * 16 / 12 +
        Space.xs +
        2 * padding;
  }

  static double _padding(BuildContext context) =>
      context.skin?.videoCard == null ? 0 : context.skin!.videoCardPadding;

  @override
  State<_Card> createState() => _CardState();
}

class _CardState extends State<_Card> {
  final _node = FocusNode(debugLabel: 'preview tv card');
  var _focused = false;

  @override
  void dispose() {
    _node.dispose();
    super.dispose();
  }

  void _changed(bool focused) {
    setState(() => _focused = focused);
    if (focused) {
      widget.onFocus();
      Scrollable.ensureVisible(context,
          alignment: 0.05, duration: Motion.of(Ease.move), curve: Ease.curve);
    }
  }

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    final key = event.logicalKey;
    if (event is KeyUpEvent &&
        (key == LogicalKeyboardKey.enter ||
            key == LogicalKeyboardKey.select ||
            key == LogicalKeyboardKey.numpadEnter)) {
      widget.onOpen();
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final skin = context.skin;
    final colors = context.colors;
    final text = context.text;
    final video = widget.video;
    final card = Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      AspectRatio(
        aspectRatio: 16 / 9,
        child: DecoratedBox(
          position: DecorationPosition.foreground,
          decoration: BoxDecoration(
            borderRadius: context.thumbnailRadius,
            border:
                _focused ? Border.all(color: colors.onSurface, width: TvLayout.focusBorder) : null,
          ),
          child: ClipRRect(
            borderRadius: context.thumbnailRadius,
            child: Stack(fit: StackFit.expand, children: [
              DecoratedBox(
                  decoration: BoxDecoration(
                      gradient: LinearGradient(
                          begin: Alignment.topLeft,
                          end: Alignment.bottomRight,
                          colors: [Color(video.$4), Color(video.$5)]))),
              PositionedDirectional(
                end: Space.s,
                bottom: Space.s,
                child: SkinBox(
                  surface: skin?.durationBadge,
                  radius: 4,
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 2),
                    decoration: skin?.durationBadge == null
                        ? BoxDecoration(
                            color: Colors.black.withValues(alpha: 0.75),
                            borderRadius: BorderRadius.circular(4))
                        : null,
                    child: Text(video.$3,
                        style: text.labelMedium?.copyWith(
                            color: skin?.durationText ?? Colors.white, fontFamily: skin?.monoFont)),
                  ),
                ),
              ),
            ]),
          ),
        ),
      ),
      const SizedBox(height: Space.s),
      Text(video.$1,
          maxLines: 2,
          overflow: TextOverflow.ellipsis,
          style: text.bodyMedium?.copyWith(
              height: 20 / 14,
              fontWeight: _focused ? FontWeight.w600 : FontWeight.w500,
              color: colors.onSurface)),
      Text(video.$2,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
    ]);
    return SizedBox(
      width: TvLayout.cardWidth,
      child: Focus(
        focusNode: _node,
        autofocus: widget.autofocus,
        onFocusChange: _changed,
        onKeyEvent: _onKey,
        child: MouseRegion(
          cursor: SystemMouseCursors.click,
          onEnter: (_) => _node.requestFocus(),
          child: GestureDetector(
            onTap: widget.onOpen,
            child: AnimatedScale(
              scale: _focused ? TvLayout.focusScale : 1,
              duration: Motion.of(Ease.press),
              curve: Ease.out,
              child: SkinBox(
                surface: skin?.videoCard?.forState(focused: _focused),
                radius: context.cardRadius.topLeft.x,
                padding: EdgeInsets.all(_Card._padding(context)),
                child: card,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// The player's bars over a full-screen picture: the title large at the
/// top, the progress bar and one row of round buttons named on focus.
class _Player extends StatelessWidget {
  const _Player({required this.video, required this.onBack});
  final MockVideo video;
  final VoidCallback onBack;

  @override
  Widget build(BuildContext context) {
    final text = context.text;
    final accent = context.colors.inversePrimary;
    return Stack(fit: StackFit.expand, children: [
      DecoratedBox(
          decoration: BoxDecoration(
              gradient: LinearGradient(
                  begin: Alignment.topLeft,
                  end: Alignment.bottomRight,
                  colors: [Color(video.$4), Color(video.$5)]))),
      const DecoratedBox(
          decoration: BoxDecoration(
              gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [Color(0xBF000000), Colors.transparent, Color(0xBF000000)],
                  stops: [0, 0.4, 1]))),
      Padding(
        padding: TvLayout.safeArea,
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(video.$1,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: text.headlineMedium?.copyWith(color: Colors.white)),
          const SizedBox(height: Space.xs),
          Text(video.$2, style: text.titleMedium?.copyWith(color: Colors.white70)),
          const Spacer(),
          ClipRRect(
            borderRadius: BorderRadius.circular(2),
            child: LinearProgressIndicator(
                value: 0.36, minHeight: 4, color: accent, backgroundColor: Colors.white24),
          ),
          const SizedBox(height: Space.xs),
          Text('15:12 / ${video.$3}', style: text.bodyMedium?.copyWith(color: Colors.white)),
          const SizedBox(height: Space.s),
          FocusTraversalGroup(
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              _RoundButton(icon: AppIcons.pauseFill, label: 'Pause', autofocus: true, onTap: () {}),
              _RoundButton(icon: AppIcons.closedCaptioningFill, label: 'Subtitles', onTap: () {}),
              _RoundButton(icon: AppIcons.speedometer, label: 'Speed', onTap: () {}),
              _RoundButton(icon: AppIcons.highDefinition, label: 'Quality', onTap: () {}),
              _RoundButton(icon: AppIcons.slidersHorizontal, label: 'More settings', onTap: () {}),
              _RoundButton(icon: AppIcons.arrowLeft, label: 'Back', onTap: onBack),
            ]),
          ),
        ]),
      ),
    ]);
  }
}

class _RoundButton extends StatefulWidget {
  const _RoundButton(
      {required this.icon, required this.label, required this.onTap, this.autofocus = false});
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  final bool autofocus;

  @override
  State<_RoundButton> createState() => _RoundButtonState();
}

class _RoundButtonState extends State<_RoundButton> {
  final _node = FocusNode(debugLabel: 'preview tv button');
  var _focused = false;

  @override
  void dispose() {
    _node.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    const size = TvLayout.focusMin;
    final duration = Motion.of(Ease.press);
    return SizedBox(
      width: size + Space.l,
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        Focus(
          focusNode: _node,
          autofocus: widget.autofocus,
          onFocusChange: (f) => setState(() => _focused = f),
          onKeyEvent: (node, event) {
            if (event is KeyDownEvent &&
                (event.logicalKey == LogicalKeyboardKey.enter ||
                    event.logicalKey == LogicalKeyboardKey.select)) {
              widget.onTap();
              return KeyEventResult.handled;
            }
            return KeyEventResult.ignored;
          },
          child: MouseRegion(
            cursor: SystemMouseCursors.click,
            onEnter: (_) => _node.requestFocus(),
            child: GestureDetector(
              onTap: widget.onTap,
              child: AnimatedScale(
                scale: _focused ? TvLayout.focusScale : 1,
                duration: duration,
                child: AnimatedContainer(
                  duration: duration,
                  width: size,
                  height: size,
                  decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: _focused ? Colors.white : const Color(0x33FFFFFF)),
                  child: Icon(widget.icon, size: 26, color: _focused ? Colors.black : Colors.white),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(height: Space.xs),
        AnimatedOpacity(
          opacity: _focused ? 1 : 0,
          duration: duration,
          child: Text(widget.label,
              maxLines: 1,
              softWrap: false,
              overflow: TextOverflow.visible,
              style: context.text.labelMedium?.copyWith(color: Colors.white)),
        ),
      ]),
    );
  }
}
