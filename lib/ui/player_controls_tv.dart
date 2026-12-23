part of 'player_controls.dart';

/// The bars of the player on a TV, read from across the room and worked
/// with a remote: the title large at the top with nothing to press there,
/// and one row of large round buttons under the progress bar. A remote has
/// its own volume, Back and power keys, so the bars drop those buttons,
/// along with the window's (fullscreen, fill, theatre, picture in picture).
extension _TvBars on _PlayerControlsState {
  Widget _tvTopBar(BuildContext context) {
    final details = _c.details;
    final item = _c.playing;
    final title = details != null && details.title.isNotEmpty ? details.title : item?.title ?? '';
    final channel =
        details != null && details.channel.isNotEmpty ? details.channel : item?.channel ?? '';
    final text = context.text;
    return Padding(
      padding: TvLayout.safeArea.copyWith(bottom: Space.xl),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(title,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: text.headlineMedium?.copyWith(color: Colors.white)),
        if (channel.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: Space.xs),
            child: Text(channel,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: text.titleMedium?.copyWith(color: Colors.white70)),
          ),
      ]),
    );
  }

  Widget _tvBottomBar(BuildContext context, Color color, Gradient? gradient) {
    final c = _c;
    final live = c.playing?.isLive ?? false;
    final danmaku = c.preferences.danmaku;
    return Padding(
      padding: TvLayout.safeArea.copyWith(top: Space.xl),
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        _ProgressSection(host: this, color: color, gradient: gradient),
        Row(children: [
          if (live) _LiveButton(host: this) else _TimeText(host: this),
          const Spacer(),
        ]),
        const SizedBox(height: Space.s),
        Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          StreamBuilder<bool>(
            stream: _player.stream.playing,
            initialData: _player.state.playing,
            builder: (context, snapshot) {
              final playing = snapshot.data ?? false;
              return _TvButton(
                icon: playing ? AppIcons.pauseFill : AppIcons.playFill,
                label: playing ? tr('Pause') : tr('Play'),
                onTap: () {
                  _showBars();
                  unawaited(_player.playOrPause());
                },
              );
            },
          ),
          if (c.hasNext)
            _TvButton(
              icon: AppIcons.skipForwardFill,
              label: tr('Next'),
              onTap: () {
                _showBars();
                unawaited(c.playNext());
              },
            ),
          _TvButton(
            icon: AppIcons.closedCaptioningFill,
            label: tr('Subtitles'),
            onTap: () => _openSubtitles(context),
          ),
          if (c.hasDanmaku)
            _TvButton(
              icon: danmaku.enabled ? AppIcons.chatsFill : AppIcons.chatCircleSlash,
              label: danmaku.enabled ? tr('Turn off bullet chat') : tr('Turn on bullet chat'),
              onTap: () {
                _showBars();
                unawaited(c.setDanmaku(danmaku.copyWith(enabled: !danmaku.enabled)));
              },
            ),
          Builder(
            builder: (anchor) => _TvButton(
              icon: AppIcons.speedometer,
              label: tr('Speed'),
              onTap: () {
                _showBars();
                final speed = _speedChoice();
                unawaited(_pick<double>(anchor,
                    title: tr('Speed'),
                    rows: speed.rows,
                    current: speed.current,
                    onSelected: (rate) => unawaited(_player.setRate(rate))));
              },
            ),
          ),
          if (!live)
            Builder(
              builder: (anchor) => _TvButton(
                icon: AppIcons.highDefinition,
                label: tr('Quality'),
                onTap: () {
                  _showBars();
                  final quality = _qualityChoice();
                  unawaited(_pick<int>(anchor,
                      title: tr('Quality'),
                      rows: quality.rows,
                      current: quality.current,
                      onSelected: (h) => unawaited(c.setMaxHeight(h))));
                },
              ),
            ),
          _TvButton(
            icon: AppIcons.slidersHorizontal,
            label: tr('More settings'),
            onTap: () => _openMore(context),
          ),
        ]),
      ]),
    );
  }
}

/// A round button of the TV player bar. Focus fills it white and names it
/// underneath, as the remote has no pointer to show a tooltip.
class _TvButton extends StatefulWidget {
  const _TvButton({required this.icon, required this.label, required this.onTap});
  final IconData icon;
  final String label;
  final VoidCallback onTap;

  @override
  State<_TvButton> createState() => _TvButtonState();
}

class _TvButtonState extends State<_TvButton> {
  bool _focused = false;

  /// OK is down on this button: it sinks until the key is let go.
  bool _pressed = false;

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    if (!isTvOk(event.logicalKey)) return KeyEventResult.ignored;
    if (event is KeyUpEvent) {
      if (_pressed) setState(() => _pressed = false);
      return KeyEventResult.handled;
    }
    if (event is! KeyDownEvent) return KeyEventResult.ignored;
    setState(() => _pressed = true);
    widget.onTap();
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    const size = TvLayout.focusMin;
    final duration = Motion.of(Ease.press);
    // The name sits under the button, in a box as wide as the button and
    // its gap, so a long name may spill into the gap but not push the row.
    return SizedBox(
      width: size + Space.l,
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        Semantics(
          button: true,
          label: widget.label,
          onTap: widget.onTap,
          excludeSemantics: true,
          child: Focus(
            onFocusChange: (focused) => setState(() {
              _focused = focused;
              if (!focused) _pressed = false;
            }),
            onKeyEvent: _onKey,
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: widget.onTap,
              child: AnimatedScale(
                scale: _pressed
                    ? TvLayout.pressScale
                    : _focused
                        ? TvLayout.focusScale
                        : 1,
                duration: duration,
                curve: Ease.curve,
                child: AnimatedContainer(
                  duration: duration,
                  width: size,
                  height: size,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: _pressed
                        ? const Color(0xCCFFFFFF)
                        : _focused
                            ? Colors.white
                            : const Color(0x33FFFFFF),
                  ),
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
              textAlign: TextAlign.center,
              style: context.text.labelMedium?.copyWith(color: Colors.white)),
        ),
      ]),
    );
  }
}
