import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
import '../accessibility.dart';
import '../app_icons.dart';
import '../motion.dart';
import '../skin_paint.dart';
import '../theme.dart';
import '../video_card.dart';
import '../video_morph.dart';
import 'tv_layout.dart';
import 'tv_press.dart';

/// A video card for the remote: the picture first, its title under it, and
/// nothing else to reach inside it. The focused card grows and gets a ring
/// in the text colour, which keeps 4.5:1 on every palette and skin; the
/// rest of what is known about the video shows above the rows
/// ([tvFocusedVideo]). OK opens the video; OK held, or the Menu key, opens
/// its menu.
class TvVideoCard extends StatefulWidget {
  const TvVideoCard(
      {super.key,
      required this.item,
      required this.onOpen,
      this.thumbnails,
      this.onRemove,
      this.removeLabel,
      this.reason,
      this.watched,
      this.focusNode,
      this.onFocused});
  final VideoItem item;
  final VoidCallback onOpen;
  final Directory? thumbnails;
  final VoidCallback? onRemove;
  final String? removeLabel;
  final String? reason;
  final String? watched;

  /// The card's own focus, for a row that gives focus back to the card the
  /// remote last left it on.
  final FocusNode? focusNode;
  final VoidCallback? onFocused;

  /// The height of a card [width] wide: the picture, two lines of title
  /// and one of channel, at [scaler]'s text size.
  /// The room round each card the current skin asks for.
  static double paddingOf(BuildContext context) =>
      context.skin?.videoCard == null ? 0 : context.skin!.videoCardPadding;

  static double heightFor(double width, TextScaler scaler, {double padding = 0}) =>
      _contentHeight(width - 2 * padding, scaler) + 2 * padding;

  static double _contentHeight(double width, TextScaler scaler) =>
      width * 9 / 16 +
      Space.s +
      scaler.scale(_titleSize) * _titleLine * 2 +
      scaler.scale(_metaSize) * _metaLine +
      Space.xs;

  // The theme's bodyMedium and bodySmall, so the grid can size a row
  // before any card is laid out.
  static const _titleSize = 14.0;
  static const _titleLine = 20 / 14;
  static const _metaSize = 12.0;
  static const _metaLine = 16 / 12;

  @override
  State<TvVideoCard> createState() => _TvVideoCardState();
}

class _TvVideoCardState extends State<TvVideoCard> {
  FocusNode? _ownNode;
  FocusNode get _node => widget.focusNode ?? (_ownNode ??= FocusNode());
  bool _focused = false;

  /// Running while OK is held: when it ends first, the menu opens.
  Timer? _hold;
  bool _menuShown = false;

  /// OK is down on this card: it sinks back from its focused size until
  /// the key is let go or the menu opens.
  bool _pressed = false;

  void _press(bool down) {
    if (down != _pressed && mounted) setState(() => _pressed = down);
  }

  @override
  void initState() {
    super.initState();
    if (ReturnFocus.video == widget.item.id) {
      ReturnFocus.video = null;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _node.requestFocus();
      });
    }
  }

  @override
  void dispose() {
    _hold?.cancel();
    _ownNode?.dispose();
    if (_focused && tvFocusedVideo.value == widget.item) tvFocusedVideo.value = null;
    super.dispose();
  }

  void _open() {
    ReturnFocus.video = widget.item.id;
    VideoStage.launchFromCard(context);
    widget.onOpen();
  }

  void _menu() {
    final box = context.findRenderObject() as RenderBox?;
    final at = box == null ? Offset.zero : box.localToGlobal(box.size.center(Offset.zero));
    unawaited(showVideoMenu(context, widget.item, at,
        onOpen: widget.onOpen, onRemove: widget.onRemove, removeLabel: widget.removeLabel));
  }

  void _focusChanged(bool focused) {
    if (focused == _focused) return;
    setState(() {
      _focused = focused;
      if (!focused) _pressed = false;
    });
    if (!focused) _hold?.cancel();
    if (focused) {
      tvFocusedVideo.value = widget.item;
      widget.onFocused?.call();
      _bringIntoView();
    }
  }

  /// A row scrolls so the focused card keeps to its start, where the eye
  /// already is, as TV apps keep it; the row itself is brought into view
  /// by [TvShelf], title and all. A card in a grid brings its own row up.
  void _bringIntoView() {
    final scrollable = Scrollable.maybeOf(context);
    final box = context.findRenderObject();
    if (scrollable == null || box == null) return;
    final duration = Motion.of(Ease.move);
    if (scrollable.position.axis == Axis.horizontal) {
      final room = AppStyle.pagePadding / scrollable.position.viewportDimension;
      unawaited(scrollable.position
          .ensureVisible(box, alignment: room, duration: duration, curve: Ease.curve));
    } else {
      unawaited(
          Scrollable.ensureVisible(context, alignment: 0.1, duration: duration, curve: Ease.curve));
    }
  }

  /// A skin that puts video cards on a surface gets it here too, lit in
  /// its own focused look.
  Widget _onSkin(BuildContext context, Widget card) {
    final skin = context.skin;
    final surface = skin?.videoCard;
    if (skin == null || surface == null) return card;
    return SkinBox(
      surface: surface.forState(focused: _focused),
      radius: context.cardRadius.topLeft.x,
      padding: EdgeInsets.all(skin.videoCardPadding),
      child: card,
    );
  }

  /// OK acts when it is let go, so holding it can open the menu instead.
  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.contextMenu || key == LogicalKeyboardKey.info) {
      if (event is KeyDownEvent) _menu();
      return KeyEventResult.handled;
    }
    if (!isTvOk(key)) return KeyEventResult.ignored;
    switch (event) {
      case KeyDownEvent():
        _menuShown = false;
        _press(true);
        _hold?.cancel();
        _hold = Timer(TvLayout.holdForMenu, () {
          _menuShown = true;
          _press(false);
          _menu();
        });
      case KeyUpEvent():
        final held = _hold?.isActive ?? false;
        _hold?.cancel();
        _hold = null;
        _press(false);
        if (held && !_menuShown) _open();
      case KeyRepeatEvent():
        break;
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final item = widget.item;
    final colors = context.colors;
    final radius = context.thumbnailRadius;
    final title = Text(titleFor(item),
        maxLines: 2,
        overflow: TextOverflow.ellipsis,
        style: context.text.bodyMedium?.copyWith(
            fontWeight: _focused ? FontWeight.w600 : FontWeight.w500, color: colors.onSurface));
    final channel = Text(item.channel.isEmpty ? tr('YouTube') : item.channel,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant));
    final picture = LayoutBuilder(
      builder: (context, box) => Image(
        color: context.pictureWarmth,
        colorBlendMode: BlendMode.multiply,
        image: thumbnailFor(item, widget.thumbnails,
            width: thumbnailDecodeWidth(box.maxWidth, MediaQuery.devicePixelRatioOf(context))),
        fit: BoxFit.cover,
        gaplessPlayback: true,
        frameBuilder: (context, child, frame, sync) => fadeInFrame(child, frame, sync,
            under: ColoredBox(color: colors.surfaceContainerHighest)),
        errorBuilder: (context, _, __) => ColoredBox(
            color: colors.surfaceContainerHighest,
            child: Icon(AppIcons.televisionSimple, size: 32, color: colors.outline)),
      ),
    );
    return TvContent(
        child: Focus(
      focusNode: _node,
      onFocusChange: _focusChanged,
      onKeyEvent: _onKey,
      child: GestureDetector(
        onTap: _open,
        onLongPress: _menu,
        child: SpokenAs(
          label: spokenVideo(context, item, reason: widget.reason, watched: widget.watched),
          actions: menuAction(_menu),
          child: AnimatedScale(
            scale: _focused && !_pressed ? TvLayout.focusScale : 1,
            duration: Motion.of(Ease.press),
            curve: Ease.out,
            child: AnimatedOpacity(
              opacity: _pressed ? TvLayout.pressOpacity : 1,
              duration: Motion.of(Ease.press),
              child: _onSkin(
                  context,
                  Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                    AspectRatio(
                      aspectRatio: 16 / 9,
                      child: DecoratedBox(
                        position: DecorationPosition.foreground,
                        decoration: BoxDecoration(
                          borderRadius: radius,
                          border: _focused
                              ? Border.all(color: colors.onSurface, width: TvLayout.focusBorder)
                              : null,
                        ),
                        child: ClipRRect(
                          borderRadius: radius,
                          child: Stack(fit: StackFit.expand, children: [
                            RepaintBoundary(child: picture),
                            if (item.isLive || item.isUpcoming)
                              PositionedDirectional(
                                  end: Space.s,
                                  bottom: Space.s,
                                  child: DurationBadge(
                                      item.isLive ? tr('Live now') : tr('Upcoming live'),
                                      color: item.isLive ? const Color(0xFFCC0000) : null))
                            else if (item.durationLabel.isNotEmpty)
                              PositionedDirectional(
                                  end: Space.s,
                                  bottom: Space.s,
                                  child: DurationBadge(item.durationLabel)),
                            if (item.membersOnly)
                              const PositionedDirectional(
                                  start: Space.s, top: Space.s, child: MembersOnlyBadge()),
                            WatchProgressBar(item: item),
                          ]),
                        ),
                      ),
                    ),
                    const SizedBox(height: Space.s),
                    title,
                    channel,
                  ])),
            ),
          ),
        ),
      ),
    ));
  }
}

/// The video whose card holds the remote's focus, for the details shown
/// above the rows. Set by the cards, read by the home page's header.
final tvFocusedVideo = ValueNotifier<VideoItem?>(null);
