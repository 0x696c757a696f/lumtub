import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../device.dart';
import '../l10n/l10n.dart';
import '../player_settings.dart';
import 'app_icons.dart';
import 'haptics.dart';
import 'learning/learning_style.dart';
import 'pages/settings_subpages.dart' show openSubtitleSettings;
import 'player_panel.dart';
import 'subtitle_style.dart';
import 'theme.dart';

/// The subtitle look as a side panel (desktop/tablet) or bottom sheet (phone)
/// over the player, so each change previews live on the video: sliders preview
/// as they move and save when released; colours and switches apply on tap.
Future<void> showSubtitleStylePanel(BuildContext context, AppController controller) =>
    showPlayerPanel(
      context,
      title: tr('Subtitle style'),
      width: Device.tv ? 480 : 420,
      actions: [
        PanelAction(
          icon: AppIcons.slidersHorizontal,
          label: tr('All subtitle settings'),
          onPressed: (panel) {
            Navigator.of(panel).pop();
            unawaited(openSubtitleSettings(context, controller));
          },
        ),
      ],
      builder: (context) => _StylePanel(controller: controller),
    );

class _StylePanel extends StatefulWidget {
  const _StylePanel({required this.controller});

  final AppController controller;

  @override
  State<_StylePanel> createState() => _StylePanelState();
}

class _StylePanelState extends State<_StylePanel> {
  bool _second = false;

  AppController get _controller => widget.controller;

  void _preview(PlayerSettings next) => _controller.previewSettings(next);

  void _save(PlayerSettings next) => unawaited(_controller.saveSettings(next));

  PlayerSettings _look(
    PlayerSettings from, {
    String? font,
    double? scale,
    int? color,
    double? opacity,
  }) =>
      _second
          ? from.copyWith(
              secondaryFont: font,
              secondaryScale: scale,
              secondaryColor: color,
              secondaryOpacity: opacity,
            )
          : from.copyWith(
              subtitleFont: font,
              subtitleScale: scale,
              subtitleColor: color,
              subtitleOpacity: opacity,
            );

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: _controller,
        builder: (context, _) => _buildContent(context),
      );

  Widget _buildContent(BuildContext context) {
    final s = _controller.settings;
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final second = _second;
    final font = second ? s.secondaryFont : s.subtitleFont;
    final scale = second ? s.secondaryScale : s.subtitleScale;
    final color = second ? s.secondaryColor : s.subtitleColor;
    final opacity = second ? s.secondaryOpacity : s.subtitleOpacity;
    final pad = tv ? Space.l : Space.m;

    return FocusTraversalGroup(
      policy: ReadingOrderTraversalPolicy(),
      child: ListView(
        padding: EdgeInsets.fromLTRB(pad, Space.xs, pad, Space.xl),
        children: [
          if (!tv) ...[
            // Live dark-frame preview helps especially on phones where the
            // bottom sheet covers the lower portion of the video.
            ClipRRect(
              borderRadius: context.cardRadius,
              child: SubtitlePreview(settings: s),
            ),
            const SizedBox(height: Space.m),
          ],
          _SubtitleTargetTabs(
            second: second,
            onChanged: (value) {
              Haptics.select();
              setState(() => _second = value);
            },
          ),
          const SizedBox(height: Space.m),
          LearningSurface(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                LearningFocusFrame(
                  child: ListTile(
                    minTileHeight: tv ? 56 : 48,
                    contentPadding: const EdgeInsets.symmetric(
                      horizontal: Space.l,
                      vertical: Space.xs,
                    ),
                    leading: Icon(AppIcons.textAa, size: tv ? 22 : 18),
                    title: Text(tr('Font')),
                    subtitle: Text(
                      subtitleFontLabel(font),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.bodySmall?.copyWith(color: colors.primary),
                    ),
                    trailing: Icon(AppIcons.caretRight, size: tv ? 18 : 16),
                    onTap: () => unawaited(
                      pickSubtitleFont(
                        context,
                        font,
                        (v) => _save(_look(_controller.settings, font: v)),
                      ),
                    ),
                  ),
                ),
                Divider(height: 1, color: colors.outlineVariant),
                _StyleSliderRow(
                  label: tr('Size'),
                  valueLabel: '${scale.toStringAsFixed(1)}×',
                  value: scale,
                  min: 0.5,
                  max: 3.0,
                  divisions: 25,
                  step: 0.1,
                  onPreview: (v) =>
                      _preview(_look(_controller.settings, scale: (v * 10).round() / 10)),
                  onSave: (v) => _save(_look(_controller.settings, scale: (v * 10).round() / 10)),
                ),
                Divider(height: 1, color: colors.outlineVariant),
                Padding(
                  padding: const EdgeInsets.fromLTRB(Space.l, Space.m, Space.l, Space.m),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              tr('Color'),
                              style: (tv ? context.text.titleMedium : context.text.titleSmall)
                                  ?.copyWith(fontWeight: FontWeight.w600),
                            ),
                          ),
                          const SizedBox(width: Space.s),
                          Text(
                            subtitleColorLabel(color),
                            style: context.text.bodySmall?.copyWith(
                              color: colors.onSurfaceVariant,
                              fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: Space.m),
                      Wrap(
                        spacing: tv ? Space.m : Space.s,
                        runSpacing: tv ? Space.m : Space.s,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          for (final c in subtitleColors)
                            _ColorSwatch(
                              colorValue: c,
                              selected: c == color,
                              tv: tv,
                              onTap: () {
                                Haptics.select();
                                _save(_look(_controller.settings, color: c));
                              },
                            ),
                          LearningFocusFrame(
                            child: OutlinedButton.icon(
                              style: OutlinedButton.styleFrom(
                                minimumSize: Size(0, tv ? 46 : 36),
                                padding: const EdgeInsets.symmetric(
                                  horizontal: Space.m,
                                  vertical: Space.xs,
                                ),
                              ),
                              icon: Icon(AppIcons.eyedropper, size: tv ? 18 : 16),
                              label: Text(tr('Custom')),
                              onPressed: () => unawaited(
                                pickSubtitleColor(
                                  context,
                                  color,
                                  (v) => _save(_look(_controller.settings, color: v)),
                                ),
                              ),
                            ),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
                Divider(height: 1, color: colors.outlineVariant),
                _StyleSliderRow(
                  label: tr('Opacity'),
                  valueLabel: '${(opacity * 100).round()}%',
                  value: opacity,
                  min: 0.1,
                  max: 1.0,
                  divisions: 18,
                  step: 0.05,
                  onPreview: (v) =>
                      _preview(_look(_controller.settings, opacity: (v * 20).round() / 20)),
                  onSave: (v) => _save(_look(_controller.settings, opacity: (v * 20).round() / 20)),
                ),
              ],
            ),
          ),
          const SizedBox(height: Space.m),
          LearningSurface(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _StyleSliderRow(
                  label: tr('Subtitle position'),
                  valueLabel: '${s.subtitlePosition}%',
                  value: s.subtitlePosition.toDouble(),
                  min: 0,
                  max: 100,
                  divisions: 100,
                  step: 5,
                  onPreview: (v) =>
                      _preview(_controller.settings.copyWith(subtitlePosition: v.round())),
                  onSave: (v) => _save(_controller.settings.copyWith(subtitlePosition: v.round())),
                ),
                Divider(height: 1, color: colors.outlineVariant),
                _StyleSliderRow(
                  label: tr('Outline thickness'),
                  valueLabel: s.subtitleBorder.toStringAsFixed(1),
                  value: s.subtitleBorder,
                  min: 0,
                  max: 8,
                  divisions: 16,
                  step: 0.5,
                  onPreview: (v) => _preview(_controller.settings.copyWith(subtitleBorder: v)),
                  onSave: (v) => _save(_controller.settings.copyWith(subtitleBorder: v)),
                ),
                Divider(height: 1, color: colors.outlineVariant),
                LearningFocusFrame(
                  child: SwitchListTile(
                    contentPadding: const EdgeInsets.symmetric(
                      horizontal: Space.l,
                      vertical: Space.xxs,
                    ),
                    title: Text(tr('Background box')),
                    value: s.subtitleBackground,
                    onChanged: (v) {
                      Haptics.select();
                      _save(_controller.settings.copyWith(subtitleBackground: v));
                    },
                  ),
                ),
                Divider(height: 1, color: colors.outlineVariant),
                LearningFocusFrame(
                  child: SwitchListTile(
                    contentPadding: const EdgeInsets.symmetric(
                      horizontal: Space.l,
                      vertical: Space.xxs,
                    ),
                    title: Text(tr('Bold')),
                    value: s.subtitleBold,
                    onChanged: (v) {
                      Haptics.select();
                      _save(_controller.settings.copyWith(subtitleBold: v));
                    },
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(height: Space.l),
          LearningFocusFrame(
            child: OutlinedButton.icon(
              style: OutlinedButton.styleFrom(
                minimumSize: Size(phone || tv ? double.infinity : 0, tv ? 52 : 44),
              ),
              onPressed: () {
                Haptics.select();
                _save(_controller.settings.withDefaultSubtitleStyle());
              },
              icon: Icon(AppIcons.arrowCounterClockwise, size: tv ? 20 : 18),
              label: Text(tr('Restore default style')),
            ),
          ),
        ],
      ),
    );
  }
}

/// Switches between editing the primary and secondary subtitle appearance,
/// remaining readable and focusable on phone, desktop, and TV.
class _SubtitleTargetTabs extends StatelessWidget {
  const _SubtitleTargetTabs({required this.second, required this.onChanged});

  final bool second;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;

    Widget tab({required bool value, required String label}) {
      final selected = second == value;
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
                  constraints: BoxConstraints(minHeight: tv ? 48 : 40),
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
        tab(value: true, label: tr('Second subtitle')),
      ],
    );
  }
}

/// Slider row with tabular readout and accessible minus/plus step buttons on
/// TV so adjustments work reliably with a remote control.
class _StyleSliderRow extends StatelessWidget {
  const _StyleSliderRow({
    required this.label,
    required this.valueLabel,
    required this.value,
    required this.min,
    required this.max,
    required this.divisions,
    required this.step,
    required this.onPreview,
    required this.onSave,
  });

  final String label;
  final String valueLabel;
  final double value;
  final double min;
  final double max;
  final int divisions;
  final double step;
  final ValueChanged<double> onPreview;
  final ValueChanged<double> onSave;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final clamped = value.clamp(min, max);

    void nudge(double delta) {
      final next = (clamped + delta).clamp(min, max);
      if (next == clamped) return;
      onSave(next);
    }

    return Padding(
      padding: const EdgeInsets.fromLTRB(Space.l, Space.m, Space.l, Space.s),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  label,
                  style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              const SizedBox(width: Space.s),
              Text(
                valueLabel,
                style: context.text.bodySmall?.copyWith(
                  color: colors.onSurfaceVariant,
                  fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
                ),
              ),
            ],
          ),
          const SizedBox(height: Space.xs),
          Row(
            children: [
              if (tv) ...[
                LearningFocusFrame(
                  child: IconButton.outlined(
                    tooltip: tr('Decrease {0}', [label]),
                    onPressed: clamped <= min ? null : () => nudge(-step),
                    icon: Icon(AppIcons.minus, size: 18),
                  ),
                ),
                const SizedBox(width: Space.s),
              ],
              Expanded(
                child: Semantics(
                  label: label,
                  value: valueLabel,
                  child: Slider(
                    value: clamped,
                    min: min,
                    max: max,
                    divisions: divisions,
                    onChanged: onPreview,
                    onChangeEnd: onSave,
                  ),
                ),
              ),
              if (tv) ...[
                const SizedBox(width: Space.s),
                LearningFocusFrame(
                  child: IconButton.outlined(
                    tooltip: tr('Increase {0}', [label]),
                    onPressed: clamped >= max ? null : () => nudge(step),
                    icon: Icon(AppIcons.plus, size: 18),
                  ),
                ),
              ],
            ],
          ),
        ],
      ),
    );
  }
}

/// Circular subtitle colour swatch with an inner high-contrast checkmark when
/// selected so selection never depends on border colour alone.
class _ColorSwatch extends StatelessWidget {
  const _ColorSwatch({
    required this.colorValue,
    required this.selected,
    required this.tv,
    required this.onTap,
  });

  final int colorValue;
  final bool selected;
  final bool tv;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final swatch = Color(0xFF000000 | colorValue);
    final checkColor = ThemeData.estimateBrightnessForColor(swatch) == Brightness.dark
        ? Colors.white
        : Colors.black;
    final size = tv ? 42.0 : 32.0;

    return Tooltip(
      message: subtitleColorLabel(colorValue),
      child: LearningFocusFrame(
        radius: BorderRadius.circular(size / 2),
        child: Semantics(
          button: true,
          selected: selected,
          label: subtitleColorLabel(colorValue),
          child: Material(
            color: swatch,
            shape: CircleBorder(
              side: BorderSide(
                color: selected ? colors.primary : colors.outlineVariant,
                width: selected ? 3 : 1,
              ),
            ),
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              customBorder: const CircleBorder(),
              onTap: selected ? null : onTap,
              child: SizedBox(
                width: size,
                height: size,
                child: selected
                    ? Center(child: Icon(AppIcons.check, size: tv ? 20 : 16, color: checkColor))
                    : null,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
