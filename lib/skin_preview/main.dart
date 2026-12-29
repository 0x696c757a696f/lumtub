import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../device.dart';
import '../skins/jsonc.dart';
import '../skins/skin.dart';
import '../skins/skin_ids.dart';
import '../ui/skin_file_image_web.dart';
import '../ui/theme.dart';
import 'browser_files.dart';
import 'designer.dart';
import 'mock_window.dart';

/// The skin designer on the website: a skin.jsonc pasted, picked or
/// dropped, drawn with Lumtub's own skin code on a made-up window, changed
/// in a design panel or as text, with the warnings the skin check gives.
void main() {
  runApp(const SkinPreviewApp());
  WidgetsBinding.instance.addPostFrameCallback((_) => removeLoadingNote());
}

class SkinPreviewApp extends StatelessWidget {
  const SkinPreviewApp({super.key});

  @override
  Widget build(BuildContext context) => MaterialApp(
        title: 'Lumtub skin designer',
        debugShowCheckedModeBanner: false,
        // The accent of Mint, the default skin, on each side.
        theme: buildAppTheme(const Color(0xff0a6e53), Brightness.light),
        darkTheme: buildAppTheme(const Color(0xff5fe0b6), Brightness.dark),
        home: const PreviewScreen(),
      );
}

class PreviewScreen extends StatefulWidget {
  const PreviewScreen({super.key});

  @override
  State<PreviewScreen> createState() => _PreviewPageState();
}

/// Which Lumtub the preview is drawn by, and that the file is for both.
const _generations =
    'Drawn as Lumtub 0.2 (Flutter) draws it. Lumtub 0.3 and later (NSH) read the same file.';

/// The folder name a picked or dropped skin's files are kept under.
const _dropped = 'dropped';

class _PreviewPageState extends State<PreviewScreen> {
  final _source = TextEditingController();
  Timer? _debounce;
  // Mint, the app's default skin.
  String _builtIn = 'mint';
  String? _error;
  Object? _json;
  bool _fromBuiltIn = true;
  var _device = PreviewDevice.desktop;

  /// Whether the address or the window's width has chosen the device.
  var _deviceChosen = false;
  var _page = PreviewPage.home;
  var _dark = false;
  List<String> _warnings = const [];
  final _fonts = <String, String>{};
  Map<String, String> _names = const {};
  int _fontVersion = 0;

  @override
  void initState() {
    super.initState();
    final asked = queryValue('skin');
    if (asked != null && builtInSkinIds.contains(asked)) _builtIn = asked;
    final askedDevice =
        PreviewDevice.values.where((d) => d.name == queryValue('device')).firstOrNull;
    if (askedDevice != null) {
      _device = askedDevice;
      _deviceChosen = true;
    }
    if (queryValue('page') == 'watch') _page = PreviewPage.watch;
    _dark = queryValue('dark') == '1';
    unawaited(_loadBuiltIn(_builtIn));
    unawaited(_loadNames());
    listenForDrops((files) => unawaited(_takeFiles(files)));
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    // A phone first shows the skin as a phone draws it.
    if (!_deviceChosen) {
      _deviceChosen = true;
      if (MediaQuery.sizeOf(context).width < 600) _device = PreviewDevice.phone;
    }
  }

  @override
  void dispose() {
    _debounce?.cancel();
    _source.dispose();
    super.dispose();
  }

  Future<void> _loadBuiltIn(String id) async {
    final text = await rootBundle.loadString('skins/$id/skin.jsonc');
    if (!mounted) return;
    setState(() {
      _builtIn = id;
      _fromBuiltIn = true;
      _source.text = text;
      _parse(text);
    });
  }

  /// The built-in skins' names, as their files give them, for the list.
  Future<void> _loadNames() async {
    final names = <String, String>{};
    for (final id in builtInSkinIds) {
      try {
        final json = decodeJsonc(await rootBundle.loadString('skins/$id/skin.jsonc'));
        if (json is Map && json['name'] is String) names[id] = json['name'] as String;
      } catch (_) {
        // The list shows the id instead.
      }
    }
    if (mounted) setState(() => _names = names);
  }

  Future<void> _takeFiles(List<PickedFile> files) async {
    if (files.isEmpty) return;
    final skinFile = files.where((f) => f.path.endsWith('skin.jsonc')).firstOrNull;
    if (skinFile == null) {
      _showMessage('No skin.jsonc among the files. Pick the skin folder, or drop skin.jsonc '
          'together with its pictures and fonts.');
      return;
    }
    final base = skinFile.path.substring(0, skinFile.path.length - 'skin.jsonc'.length);
    droppedSkinFiles.clear();
    for (final f in files) {
      if (!f.path.startsWith(base)) continue;
      droppedSkinFiles['$_dropped/${f.path.substring(base.length)}'] = f.bytes;
    }
    final text = utf8.decode(skinFile.bytes, allowMalformed: true);
    setState(() {
      _fromBuiltIn = false;
      _source.text = text;
      _parse(text);
    });
    await _loadFonts();
  }

  /// Loads the font files the skin names from the dropped files; Flutter
  /// keeps the first font read for a name, so a new drop loads under a new
  /// one.
  Future<void> _loadFonts() async {
    final json = _json;
    if (json is! Map || json['fonts'] is! Map) return;
    _fontVersion++;
    _fonts.clear();
    for (final MapEntry(key: family, value: name) in (json['fonts'] as Map).entries) {
      if (family is! String || name is! String) continue;
      final bytes = droppedSkinFiles['$_dropped/$name'];
      if (bytes == null) continue;
      final loaded = '$family~$_fontVersion';
      try {
        await (FontLoader(loaded)..addFont(Future.value(ByteData.sublistView(bytes)))).load();
        _fonts[family] = loaded;
      } catch (_) {
        // The check lists the font as missing below.
      }
    }
    if (mounted) setState(() => _parse(_source.text));
  }

  void _parse(String text) {
    try {
      _json = decodeJsonc(text);
      _error = null;
    } on FormatException catch (e) {
      _error = e.message;
    } catch (e) {
      _error = '$e';
    }
    _warnings = _check();
  }

  /// A change from the design panel: the file is written again from it.
  void _designed(Map<String, Object?> json) {
    final text = '${const JsonEncoder.withIndent('  ').convert(json)}\n';
    setState(() {
      _source.text = text;
      _parse(text);
    });
  }

  void _edited(String text) {
    _debounce?.cancel();
    _debounce = Timer(const Duration(milliseconds: 350), () => setState(() => _parse(text)));
  }

  Skin? _skinFor(String formFactor, {bool quiet = false}) {
    final json = _json;
    if (json == null) return null;
    Skin.formFactor = formFactor;
    try {
      final skin = Skin.parse(json,
          folder: _fromBuiltIn ? 'skins/$_builtIn' : _dropped, builtIn: _fromBuiltIn);
      if (!_fromBuiltIn) skin.loadedFonts.addAll(_fonts);
      return skin;
    } catch (e) {
      if (!quiet) _error = '$e';
      return null;
    }
  }

  /// What the skin check (test/skin_check_test.dart) says, for every kind
  /// of device and both sides of a skin that follows the theme mode.
  List<String> _check() {
    final out = <String>[];
    for (final device in PreviewDevice.values) {
      final skin = _skinFor(device.formFactor, quiet: true);
      if (skin == null) continue;
      for (final side in {skin, skin.forBrightness(Brightness.dark)}) {
        side
          ..buttonText
          ..primaryButtonText
          ..chipSelectedText
          ..navSelectedText
          ..navText
          ..durationText;
        final where = side == skin ? device.label : '${device.label}, dark';
        for (final w in side.warnings) {
          final line = '$where: $w';
          if (!out.contains(line)) out.add(line);
        }
      }
      if (!_fromBuiltIn) {
        for (final MapEntry(key: family, value: name) in skin.fontFiles.entries) {
          if (droppedSkinFiles['$_dropped/$name'] == null) {
            final line = 'font "$family": $name was not among the files';
            if (!out.contains(line)) out.add(line);
          }
        }
      }
    }
    return out;
  }

  void _showMessage(String text) =>
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(text)));

  @override
  Widget build(BuildContext context) {
    final wide = MediaQuery.sizeOf(context).width >= 960;
    final panel = _Panel(
      builtIn: _fromBuiltIn ? _builtIn : null,
      names: _names,
      ownName: switch (_json) {
        {'name': final String name} => name,
        _ => 'Your skin',
      },
      onBuiltIn: (id) => unawaited(_loadBuiltIn(id)),
      source: _source,
      onEdited: _edited,
      error: _error,
      warnings: _warnings,
      designer: switch (_json) {
        final Map<String, Object?> json when _error == null =>
          Designer(edit: SkinEdit(json, side: _dark ? 'dark' : 'light'), onChanged: _designed),
        _ => null,
      },
    );
    final view = _ViewBar(
      device: _device,
      onDevice: (d) => setState(() => _device = d),
      page: _page,
      onPage: (p) => setState(() => _page = p),
      dark: _dark,
      onDark: (d) => setState(() => _dark = d),
    );
    final preview = _Preview(
      key: ValueKey(_device),
      skin: _error == null ? _skinFor(_device.formFactor) : null,
      device: _device,
      page: _page,
      dark: _dark,
    );
    return Scaffold(
      body: SafeArea(
        child: Column(children: [
          _TopBar(
            compact: !wide,
            onPick: (folder) async => _takeFiles(await pickFiles(folder: folder)),
            onSave: _error == null ? () => saveText('skin.jsonc', _source.text) : null,
          ),
          const Divider(height: 1),
          Expanded(
            child: wide
                ? Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                    SizedBox(width: 400, child: panel),
                    const VerticalDivider(width: 1),
                    Expanded(child: Column(children: [view, Expanded(child: preview)])),
                  ])
                : ListView(children: [
                    view,
                    SizedBox(height: 440, child: preview),
                    const Divider(height: 1),
                    SizedBox(height: 900, child: panel),
                  ]),
          ),
        ]),
      ),
    );
  }
}

/// The bar across the top: where this page belongs, and what to do with
/// a skin: open one, read how skins are written, save the file.
class _TopBar extends StatelessWidget {
  const _TopBar({required this.compact, required this.onPick, required this.onSave});

  /// On a narrow window the buttons keep their icons and lose their words.
  final bool compact;
  final void Function(bool folder) onPick;

  /// Null while the file cannot be read.
  final VoidCallback? onSave;

  static const _site = 'https://lumtub.app/';
  static const _guide = 'https://github.com/0x696c757a696f/lumtub/blob/main/skins/README.md';

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    Widget action(String label, IconData icon, VoidCallback? onPressed, {bool main = false}) {
      if (compact) {
        return IconButton(tooltip: label, onPressed: onPressed, icon: Icon(icon, size: 20));
      }
      final child = Row(mainAxisSize: MainAxisSize.min, children: [
        Icon(icon, size: 18),
        const SizedBox(width: Space.s),
        Text(label),
      ]);
      return main
          ? FilledButton(onPressed: onPressed, child: child)
          : OutlinedButton(onPressed: onPressed, child: child);
    }

    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.s),
      child: Row(children: [
        InkWell(
          borderRadius: BorderRadius.circular(Radii.m),
          onTap: () => openLink(_site),
          child: Padding(
            padding: const EdgeInsets.all(Space.xs),
            child: Row(mainAxisSize: MainAxisSize.min, children: [
              ClipRRect(
                borderRadius: BorderRadius.circular(Radii.m),
                child: Image.asset('assets/app_icons/classic.png', width: 28, height: 28),
              ),
              const SizedBox(width: Space.s),
              Text('Lumtub', style: text.titleMedium),
            ]),
          ),
        ),
        const SizedBox(width: Space.s),
        Expanded(
          child: Text('Skin designer',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: text.titleMedium?.copyWith(color: context.colors.onSurfaceVariant)),
        ),
        if (!compact)
          TextButton(onPressed: () => openLink(_guide), child: const Text('How skins are written')),
        const SizedBox(width: Space.s),
        action('Open skin folder', Icons.folder_open, () => onPick(true)),
        const SizedBox(width: Space.s),
        action('Open files', Icons.upload_file, () => onPick(false)),
        const SizedBox(width: Space.s),
        action('Save skin.jsonc', Icons.download, onSave, main: true),
      ]),
    );
  }
}

/// What the preview shows: which device, which page, light or dark.
class _ViewBar extends StatelessWidget {
  const _ViewBar({
    required this.device,
    required this.onDevice,
    required this.page,
    required this.onPage,
    required this.dark,
    required this.onDark,
  });
  final PreviewDevice device;
  final ValueChanged<PreviewDevice> onDevice;
  final PreviewPage page;
  final ValueChanged<PreviewPage> onPage;
  final bool dark;
  final ValueChanged<bool> onDark;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        padding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.m),
        child: Row(children: [
          SegmentedButton<PreviewDevice>(
            segments: [
              for (final d in PreviewDevice.values) ButtonSegment(value: d, label: Text(d.label)),
            ],
            selected: {device},
            showSelectedIcon: false,
            onSelectionChanged: (s) => onDevice(s.first),
          ),
          const SizedBox(width: Space.m),
          SegmentedButton<PreviewPage>(
            segments: const [
              ButtonSegment(value: PreviewPage.home, label: Text('Home')),
              ButtonSegment(value: PreviewPage.watch, label: Text('Watch')),
            ],
            selected: {page},
            showSelectedIcon: false,
            onSelectionChanged: (s) => onPage(s.first),
          ),
          const SizedBox(width: Space.m),
          SegmentedButton<bool>(
            segments: const [
              ButtonSegment(
                  value: false, icon: Icon(Icons.light_mode, size: 18), label: Text('Light')),
              ButtonSegment(
                  value: true, icon: Icon(Icons.dark_mode, size: 18), label: Text('Dark')),
            ],
            selected: {dark},
            showSelectedIcon: false,
            onSelectionChanged: (s) => onDark(s.first),
          ),
        ]),
      );
}

/// The side panel: which skin, its design or its file, and what the skin
/// check says about it.
class _Panel extends StatelessWidget {
  const _Panel({
    required this.builtIn,
    required this.names,
    required this.ownName,
    required this.onBuiltIn,
    required this.source,
    required this.onEdited,
    required this.error,
    required this.warnings,
    required this.designer,
  });
  final String? builtIn;

  /// The design panel, or null while the file cannot be read.
  final Widget? designer;

  /// Built-in skin names by id.
  final Map<String, String> names;

  /// The name of a skin the user opened.
  final String ownName;
  final ValueChanged<String> onBuiltIn;
  final TextEditingController source;
  final ValueChanged<String> onEdited;
  final String? error;
  final List<String> warnings;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsets.fromLTRB(Space.l, Space.l, Space.l, Space.m),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        DropdownButtonFormField<String>(
          // Opening a skin of one's own clears the choice.
          key: ValueKey(builtIn),
          initialValue: builtIn,
          isExpanded: true,
          decoration: const InputDecoration(labelText: 'Start from', isDense: true),
          hint: Text(ownName),
          items: [
            for (final id in builtInSkinIds)
              DropdownMenuItem(value: id, child: Text(names[id] ?? id)),
          ],
          onChanged: (id) {
            if (id != null) onBuiltIn(id);
          },
        ),
        const SizedBox(height: Space.xs),
        Text('Or open your own skin above, or drop skin.jsonc with its pictures and fonts here.',
            style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
        const SizedBox(height: Space.xs),
        Text(_generations, style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
        const SizedBox(height: Space.s),
        Expanded(
          child: DefaultTabController(
            length: 2,
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              const TabBar(
                isScrollable: true,
                tabAlignment: TabAlignment.start,
                tabs: [Tab(text: 'Design'), Tab(text: 'skin.jsonc')],
              ),
              const SizedBox(height: Space.s),
              Expanded(
                child: TabBarView(children: [
                  designer ?? const Center(child: Text('Fix the file to design it')),
                  Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                    Expanded(
                      child: TextField(
                        controller: source,
                        onChanged: onEdited,
                        expands: true,
                        maxLines: null,
                        textAlignVertical: TextAlignVertical.top,
                        style: const TextStyle(fontFamily: 'monospace', fontSize: 12, height: 1.35),
                        decoration: const InputDecoration(
                            labelText: 'skin.jsonc', alignLabelWithHint: true),
                      ),
                    ),
                    const SizedBox(height: Space.xs),
                    Text('Changes made in Design rewrite the file without its comments.',
                        style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                  ]),
                ]),
              ),
            ]),
          ),
        ),
        const SizedBox(height: Space.m),
        _CheckCard(error: error, warnings: warnings),
      ]),
    );
  }
}

/// What the skin check says: passed, or the lines to fix, which can be
/// selected and copied.
class _CheckCard extends StatelessWidget {
  const _CheckCard({required this.error, required this.warnings});
  final String? error;
  final List<String> warnings;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    final colors = context.colors;
    final passed = error == null && warnings.isEmpty;
    final tone = passed ? colors.primary : colors.error;
    return Container(
      decoration: BoxDecoration(
        border: Border.all(color: passed ? colors.outlineVariant : colors.error),
        borderRadius: BorderRadius.circular(Radii.xl),
      ),
      padding: const EdgeInsets.all(Space.m),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Semantics(
          liveRegion: true,
          child: Row(children: [
            Icon(passed ? Icons.check_circle_outline : Icons.error_outline, size: 20, color: tone),
            const SizedBox(width: Space.s),
            Expanded(
              child: Text(
                  error != null
                      ? 'The file cannot be read'
                      : passed
                          ? 'The skin passes the check'
                          : '${warnings.length} warning${warnings.length == 1 ? '' : 's'} to fix',
                  style: text.titleSmall),
            ),
          ]),
        ),
        if (!passed)
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 132),
            child: SelectionArea(
              child: ListView(
                  shrinkWrap: true,
                  padding: const EdgeInsets.only(top: Space.s),
                  children: [
                    if (error != null) Text(error!, style: text.bodySmall),
                    for (final w in warnings)
                      Padding(
                          padding: const EdgeInsets.only(bottom: Space.xs),
                          child: Text('• $w', style: text.bodySmall)),
                  ]),
            ),
          ),
      ]),
    );
  }
}

/// The skin on a made-up window of the chosen device.
class _Preview extends StatelessWidget {
  const _Preview(
      {super.key,
      required this.skin,
      required this.device,
      required this.page,
      required this.dark});
  final Skin? skin;
  final PreviewDevice device;
  final PreviewPage page;
  final bool dark;

  @override
  Widget build(BuildContext context) {
    final skin = this.skin;
    if (skin == null) {
      return const Center(child: Text('Fix the file to see the skin'));
    }
    Device.tv = device == PreviewDevice.tv;
    final brightness = dark ? Brightness.dark : Brightness.light;
    final side = skin.forBrightness(brightness);
    final theme = buildAppTheme(side.colors.accent, brightness, skin: side);
    final size = device.size;
    final note = skin.followsThemeMode
        ? 'This skin has a light and a dark side.'
        : dark != (skin.brightness == Brightness.dark)
            ? 'This skin has one look ("brightness": "${skin.brightness.name}").'
            : null;
    return ColoredBox(
      color: context.colors.surfaceContainerLow,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(Space.xl, Space.l, Space.xl, Space.m),
        child: Column(children: [
          Expanded(
            child: FittedBox(
              child: Container(
                width: size.width,
                height: size.height,
                decoration: BoxDecoration(
                  border: Border.all(color: Colors.black26),
                  borderRadius: BorderRadius.circular(device == PreviewDevice.phone ? 28 : 8),
                  boxShadow: const [
                    BoxShadow(color: Colors.black26, blurRadius: 32, offset: Offset(0, 12))
                  ],
                ),
                clipBehavior: Clip.antiAlias,
                child: MediaQuery(
                  // A TV's text is 1.15 times larger, as Lumtub sets it there.
                  data: MediaQuery.of(context).copyWith(
                      size: size,
                      textScaler: device == PreviewDevice.tv
                          ? TextScaler.linear(MediaQuery.textScalerOf(context).scale(1.15))
                          : null),
                  child: Theme(
                    data: theme,
                    child: Material(
                      type: MaterialType.transparency,
                      child: DefaultTextStyle(
                        style: theme.textTheme.bodyMedium!,
                        child: MockWindow(
                            key: ValueKey(skin.id), skin: side, device: device, page: page),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.only(top: Space.m),
            child: Text(
                '${device.label} · ${size.width.round()} × ${size.height.round()}'
                '${note == null ? '' : ' · $note'}',
                textAlign: TextAlign.center,
                style: Theme.of(context)
                    .textTheme
                    .bodySmall
                    ?.copyWith(color: context.colors.onSurfaceVariant)),
          ),
        ]),
      ),
    );
  }
}
