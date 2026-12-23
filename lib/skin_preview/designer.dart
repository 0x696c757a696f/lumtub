import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../skins/skin.dart' show parseColor;
import '../ui/theme.dart';

/// Reads and changes a skin's JSON by path, such as `colors.page` or
/// `window.titleBar.surface`. With [side] "dark" on an "auto" skin, changes
/// go to `overrides.dark` and reads see it laid over the rest.
class SkinEdit {
  SkinEdit(this.json, {this.side = 'light'});
  final Map<String, Object?> json;
  final String side;

  bool get _dark => side == 'dark' && json['brightness'] == 'auto';

  static Object? _at(Object? root, List<String> path) {
    var at = root;
    for (final key in path) {
      if (at is! Map) return null;
      at = at[key];
    }
    return at;
  }

  Object? get(String path) {
    final keys = path.split('.');
    if (_dark) {
      final over = _at(json, ['overrides', 'dark', ...keys]);
      if (over != null) return over;
    }
    return _at(json, keys);
  }

  /// A copy of the skin with [path] set to [value]; null takes it out.
  Map<String, Object?> set(String path, Object? value) {
    final copy = _deepCopy(json)! as Map<String, Object?>;
    final keys = [
      if (_dark) ...['overrides', 'dark'],
      ...path.split('.')
    ];
    var at = copy;
    for (final key in keys.take(keys.length - 1)) {
      final next = at[key];
      if (next is Map<String, Object?>) {
        at = next;
      } else {
        // A bare paint where a surface goes becomes the surface's fill.
        final made = <String, Object?>{if (next is String) 'fill': next};
        at[key] = made;
        at = made;
      }
    }
    if (value == null) {
      at.remove(keys.last);
    } else {
      at[keys.last] = value;
    }
    return copy;
  }

  static Object? _deepCopy(Object? v) => switch (v) {
        Map() => {for (final e in v.entries) e.key as String: _deepCopy(e.value)},
        List() => [for (final x in v) _deepCopy(x)],
        _ => v,
      };

  /// The colour a surface or paint at [path] shows first: its own colour,
  /// or the first colour of its gradient.
  String? colorOf(String path) {
    Object? first(Object? paint) => switch (paint) {
          String() => paint,
          List() when paint.isNotEmpty => first(paint.last),
          {'linear': {'colors': [final c, ...]}} => c,
          {'radial': {'colors': [final c, ...]}} => c,
          {'fill': final fill} => first(fill),
          _ => null,
        };
    final c = first(get(path));
    return c is String ? c : null;
  }

  /// Whether the surface at [path] is more than one plain colour.
  bool isRich(String path) {
    final v = get(path);
    final fill = v is Map ? v['fill'] : v;
    return fill is List || fill is Map;
  }
}

String _hex(Color c) {
  String two(double v) => (v * 255).round().clamp(0, 255).toRadixString(16).padLeft(2, '0');
  final rgb = '#${two(c.r)}${two(c.g)}${two(c.b)}';
  return c.a >= 1 ? rgb : '$rgb${two(c.a)}';
}

/// The design panel: colours, sizes and parts of the window, written back
/// into the skin file as they change.
class Designer extends StatelessWidget {
  const Designer({super.key, required this.edit, required this.onChanged});
  final SkinEdit edit;
  final ValueChanged<Map<String, Object?>> onChanged;

  void _set(String path, Object? value) => onChanged(edit.set(path, value));

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    final auto = edit.json['brightness'] == 'auto';
    Widget color(String label, String path, {bool surface = false}) =>
        _ColorRow(label: label, edit: edit, path: path, surface: surface, onSet: _set);
    Widget number(String label, String path, double min, double max, double fallback) => _NumberRow(
        label: label,
        value: ((edit.get(path) as num?)?.toDouble() ?? fallback).clamp(min, max),
        min: min,
        max: max,
        onChanged: (v) => _set(path, (v * 100).round() / 100));
    Widget part(String label, String path, {Object? turnedOn}) {
      final value = edit.get(path);
      final on = value is Map ? value['enabled'] != false : value != null;
      return SwitchListTile(
        dense: true,
        contentPadding: EdgeInsets.zero,
        title: Text(label),
        value: on,
        onChanged: (v) => _set(path, v ? turnedOn ?? <String, Object?>{} : null),
      );
    }

    final titleBar = edit.get('window.titleBar') is Map;
    final menuBar = edit.get('window.menuBar') is Map;
    final statusBar = edit.get('window.statusBar') != null;
    final tabs = edit.get('window.tabs') is Map;
    return ListView(padding: const EdgeInsets.only(right: Space.s), children: [
      if (auto)
        Text(
            edit.side == 'dark'
                ? 'Editing the dark side (overrides.dark). Turn Dark off to edit the light side.'
                : 'Editing the light side. Turn Dark on to edit the dark side.',
            style: text.bodySmall),
      _Section(title: 'Skin', open: true, children: [
        _TextRow(
            label: 'Name', value: '${edit.json['name'] ?? ''}', onChanged: (v) => _set('name', v)),
        _TextRow(
            label: 'Description',
            value: '${edit.json['description'] ?? ''}',
            onChanged: (v) => _set('description', v.isEmpty ? null : v)),
        Padding(
          padding: const EdgeInsets.only(top: Space.s),
          child: SegmentedButton<String>(
            segments: const [
              ButtonSegment(value: 'light', label: Text('Light')),
              ButtonSegment(value: 'dark', label: Text('Dark')),
              ButtonSegment(value: 'auto', label: Text('Both')),
            ],
            selected: {'${edit.json['brightness'] ?? 'light'}'},
            showSelectedIcon: false,
            onSelectionChanged: (s) => onChanged({...edit.json, 'brightness': s.first}),
          ),
        ),
      ]),
      _Section(title: 'Colours', open: true, children: [
        color('Page', 'colors.page'),
        color('Text', 'colors.text'),
        color('Secondary text', 'colors.muted'),
        color('Accent', 'colors.accent'),
        color('Text on accent', 'colors.onAccent'),
        color('Borders', 'colors.border'),
        color('Fields and menus', 'colors.card'),
        color('Chosen row', 'colors.selected'),
        color('Bars without a surface', 'colors.chrome'),
      ]),
      _Section(title: 'Shape', open: false, children: [
        number('Card corners', 'shape.cardRadius', 0, 24, 8),
        number('Control corners', 'shape.controlRadius', 0, 24, 6),
        number('Thumbnail corners', 'shape.thumbnailRadius', 0, 24, 8),
      ]),
      _Section(title: 'Window', open: false, children: [
        color('Window background', 'window.background', surface: true),
        number('Veil over the background', 'window.veil', 0, 0.9, 0),
        SwitchListTile(
          dense: true,
          contentPadding: EdgeInsets.zero,
          title: const Text('Glass (users can make parts clearer)'),
          value: edit.get('window.glass') != null && edit.get('window.glass') != false,
          onChanged: (v) => _set('window.glass', v ? true : null),
        ),
        part('Title bar (computers)', 'window.titleBar'),
        if (titleBar) ...[
          number('Title bar height', 'window.titleBar.height', 20, 60, 30),
          color('Title bar', 'window.titleBar.surface', surface: true),
          color('Title bar text', 'window.titleBar.text'),
        ],
        part('Menu bar (computers)', 'window.menuBar'),
        if (menuBar) ...[
          number('Menu bar height', 'window.menuBar.height', 18, 40, 26),
          color('Menu bar', 'window.menuBar.surface', surface: true),
          color('Menu bar text', 'window.menuBar.text'),
          color('Drop-down menus', 'window.menuBar.menu', surface: true),
        ],
        color('Search row', 'window.topBar', surface: true),
        color('Search row text', 'window.topBarText'),
        color('Side rail', 'window.sideBar', surface: true),
        part('Status bar (computers)', 'window.statusBar', turnedOn: {
          'fill': edit.get('colors.chrome') ?? edit.get('colors.page') ?? '#eeeeee',
        }),
        if (statusBar) ...[
          color('Status bar', 'window.statusBar', surface: true),
          color('Status bar text', 'window.statusBarText'),
        ],
        part('Tabs (phones)', 'window.tabs'),
        if (tabs) ...[
          color('Tab bar', 'window.tabs.surface', surface: true),
          color('Chosen tab', 'window.tabs.selected', surface: true),
          color('Tab text', 'window.tabs.text'),
          color('Chosen tab text', 'window.tabs.selectedText'),
        ],
      ]),
      _Section(title: 'Controls', open: false, children: [
        color('Buttons', 'controls.button', surface: true),
        color('Button text', 'controls.buttonText'),
        color('Main button', 'controls.primaryButton', surface: true),
        color('Main button text', 'controls.primaryButtonText'),
        color('Chips', 'controls.chip', surface: true),
        color('Chip text', 'controls.chipText'),
        color('Chosen chip', 'controls.chipSelected', surface: true),
        color('Chosen chip text', 'controls.chipSelectedText'),
        color('Fields', 'controls.field', surface: true),
        color('Chosen rail item', 'controls.navSelected', surface: true),
        color('Chosen rail item text', 'controls.navSelectedText'),
        color('Rail text', 'controls.navText'),
      ]),
      _Section(title: 'Cards', open: false, children: [
        color('Video cards', 'cards.video', surface: true),
        color('Video cards, pointed at', 'cards.video.hover', surface: true),
        color('Video cards, pressed', 'cards.video.pressed', surface: true),
        number('Space inside cards', 'cards.padding', 0, 24, 8),
        color('Panels and menus', 'cards.panel', surface: true),
        color('Length badge', 'cards.durationBadge', surface: true),
        color('Length text', 'cards.durationText'),
      ]),
      const SizedBox(height: Space.xl),
    ]);
  }
}

/// One group of the design panel, folded until its title is pressed.
class _Section extends StatelessWidget {
  const _Section({required this.title, required this.open, required this.children});
  final String title;

  /// Whether the group starts unfolded.
  final bool open;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsets.only(top: Space.s),
      child: DecoratedBox(
        decoration: BoxDecoration(
          border: Border.all(color: colors.outlineVariant),
          borderRadius: BorderRadius.circular(Radii.xl),
        ),
        child: Theme(
          // The tile's own lines would double the card's border.
          data: Theme.of(context).copyWith(dividerColor: Colors.transparent),
          child: ExpansionTile(
            key: PageStorageKey('design-$title'),
            initiallyExpanded: open,
            maintainState: true,
            dense: true,
            shape: const Border(),
            collapsedShape: const Border(),
            tilePadding: const EdgeInsets.symmetric(horizontal: Space.m),
            childrenPadding: const EdgeInsets.fromLTRB(Space.m, 0, Space.m, Space.m),
            expandedCrossAxisAlignment: CrossAxisAlignment.stretch,
            title: Text(title, style: Theme.of(context).textTheme.titleSmall),
            children: children,
          ),
        ),
      ),
    );
  }
}

class _TextRow extends StatefulWidget {
  const _TextRow({required this.label, required this.value, required this.onChanged});
  final String label;
  final String value;
  final ValueChanged<String> onChanged;

  @override
  State<_TextRow> createState() => _TextRowState();
}

class _TextRowState extends State<_TextRow> {
  late final _controller = TextEditingController(text: widget.value);

  @override
  void didUpdateWidget(_TextRow old) {
    super.didUpdateWidget(old);
    if (widget.value != _controller.text) _controller.text = widget.value;
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(top: Space.s),
        child: TextField(
          controller: _controller,
          decoration: InputDecoration(labelText: widget.label, isDense: true),
          onChanged: widget.onChanged,
        ),
      );
}

class _NumberRow extends StatelessWidget {
  const _NumberRow(
      {required this.label,
      required this.value,
      required this.min,
      required this.max,
      required this.onChanged});
  final String label;
  final double value;
  final double min;
  final double max;
  final ValueChanged<double> onChanged;

  @override
  Widget build(BuildContext context) => Row(children: [
        Expanded(flex: 5, child: Text(label)),
        Expanded(
          flex: 6,
          child: Slider(
              value: value,
              min: min,
              max: max,
              divisions: max <= 1 ? 90 : (max - min).round(),
              onChanged: onChanged),
        ),
        SizedBox(
            width: 36,
            child: Text(max <= 1 ? value.toStringAsFixed(2) : value.round().toString(),
                textAlign: TextAlign.end)),
      ]);
}

class _ColorRow extends StatelessWidget {
  const _ColorRow(
      {required this.label,
      required this.edit,
      required this.path,
      required this.surface,
      required this.onSet});
  final String label;
  final SkinEdit edit;
  final String path;

  /// Whether [path] is a surface or paint: the colour goes to its fill.
  final bool surface;
  final void Function(String path, Object? value) onSet;

  @override
  Widget build(BuildContext context) {
    final hex = surface ? edit.colorOf(path) : edit.get(path) as String?;
    final color = parseColor(hex);
    final rich = surface && edit.isRich(path);
    final colors = context.colors;
    return InkWell(
      borderRadius: BorderRadius.circular(6),
      onTap: () async {
        final chosen = await showDialog<Color>(
            context: context,
            builder: (_) => _ColorDialog(title: label, initial: color ?? const Color(0xff808080)));
        if (chosen == null) return;
        final value = _hex(chosen);
        if (!surface) return onSet(path, value);
        final now = edit.get(path);
        // A surface keeps its border, shadow and states; only the fill changes.
        onSet(now is Map ? '$path.fill' : path, value);
      },
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 6),
        child: Row(children: [
          Container(
            width: 28,
            height: 28,
            decoration: BoxDecoration(
              color: color,
              borderRadius: BorderRadius.circular(6),
              border: Border.all(color: colors.outlineVariant),
            ),
            child: color == null ? Icon(Icons.remove, size: 16, color: colors.outline) : null,
          ),
          const SizedBox(width: Space.m),
          Expanded(child: Text(label)),
          Text(rich ? 'gradient or picture' : hex ?? 'as Lumtub draws it',
              style: Theme.of(context).textTheme.bodySmall?.copyWith(color: colors.outline)),
          if (hex != null)
            IconButton(
              tooltip: 'Leave to Lumtub',
              visualDensity: VisualDensity.compact,
              icon: const Icon(Icons.close, size: 16),
              onPressed: () => onSet(path, null),
            ),
        ]),
      ),
    );
  }
}

class _ColorDialog extends StatefulWidget {
  const _ColorDialog({required this.title, required this.initial});
  final String title;
  final Color initial;

  @override
  State<_ColorDialog> createState() => _ColorDialogState();
}

class _ColorDialogState extends State<_ColorDialog> {
  late HSVColor _hsv = HSVColor.fromColor(widget.initial);
  late final _hexField = TextEditingController(text: _hex6(widget.initial));

  static String _hex6(Color c) => _hex(c).toUpperCase();

  void _changed(HSVColor hsv) => setState(() {
        _hsv = hsv;
        _hexField.text = _hex6(hsv.toColor());
      });

  @override
  void dispose() {
    _hexField.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final color = _hsv.toColor();
    Widget slider(String label, double value, double max, ValueChanged<double> onChanged) =>
        Row(children: [
          SizedBox(width: 96, child: Text(label)),
          Expanded(child: Slider(value: value, max: max, onChanged: onChanged)),
        ]);
    return AlertDialog(
      title: Text(widget.title),
      content: SizedBox(
        width: 340,
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          Container(
            height: 56,
            decoration: BoxDecoration(
              color: color,
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: context.colors.outlineVariant),
            ),
          ),
          const SizedBox(height: Space.m),
          slider('Hue', _hsv.hue, 360, (v) => _changed(_hsv.withHue(v))),
          slider('Saturation', _hsv.saturation, 1, (v) => _changed(_hsv.withSaturation(v))),
          slider('Brightness', _hsv.value, 1, (v) => _changed(_hsv.withValue(v))),
          slider('Opacity', _hsv.alpha, 1, (v) => _changed(_hsv.withAlpha(v))),
          const SizedBox(height: Space.m),
          TextField(
            controller: _hexField,
            decoration: const InputDecoration(labelText: '#RRGGBB or #RRGGBBAA', isDense: true),
            inputFormatters: [FilteringTextInputFormatter.allow(RegExp('[#0-9a-fA-F]'))],
            onChanged: (v) {
              final c = parseColor(v);
              if (c != null) setState(() => _hsv = HSVColor.fromColor(c));
            },
          ),
        ]),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: const Text('Cancel')),
        FilledButton(onPressed: () => Navigator.pop(context, color), child: const Text('Use')),
      ],
    );
  }
}
