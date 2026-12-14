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

/// The skin preview on the website: a skin.jsonc pasted, picked or
/// dropped, drawn with Lumtub's own skin code on a made-up window, with
/// the warnings the skin check gives.
void main() {
  runApp(const SkinPreviewApp());
  WidgetsBinding.instance.addPostFrameCallback((_) => removeLoadingNote());
}

class SkinPreviewApp extends StatelessWidget {
  const SkinPreviewApp({super.key});

  @override
  Widget build(BuildContext context) => MaterialApp(
        title: 'Lumtub skin preview',
        debugShowCheckedModeBanner: false,
        theme: buildAppTheme(const Color(0xff2f7d6d), Brightness.light),
        darkTheme: buildAppTheme(const Color(0xff2f7d6d), Brightness.dark),
        home: const PreviewScreen(),
      );
}

class PreviewScreen extends StatefulWidget {
  const PreviewScreen({super.key});

  @override
  State<PreviewScreen> createState() => _PreviewPageState();
}

/// The folder name a picked or dropped skin's files are kept under.
const _dropped = 'dropped';

class _PreviewPageState extends State<PreviewScreen> {
  final _source = TextEditingController();
  Timer? _debounce;
  String _builtIn = 'aero';
  String? _error;
  Object? _json;
  bool _fromBuiltIn = true;
  var _device = PreviewDevice.desktop;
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
    _device = PreviewDevice.values.where((d) => d.name == queryValue('device')).firstOrNull ??
        PreviewDevice.desktop;
    if (queryValue('page') == 'watch') _page = PreviewPage.watch;
    _dark = queryValue('dark') == '1';
    unawaited(_loadBuiltIn(_builtIn));
    unawaited(_loadNames());
    listenForDrops((files) => unawaited(_takeFiles(files)));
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
    final wide = MediaQuery.sizeOf(context).width >= 900;
    final controls = _Controls(
      builtIn: _fromBuiltIn ? _builtIn : null,
      names: _names,
      ownName: switch (_json) {
        {'name': final String name} => name,
        _ => 'Your skin',
      },
      onBuiltIn: (id) => unawaited(_loadBuiltIn(id)),
      device: _device,
      onDevice: (d) => setState(() => _device = d),
      page: _page,
      onPage: (p) => setState(() => _page = p),
      dark: _dark,
      onDark: (d) => setState(() => _dark = d),
      onPick: (folder) async => _takeFiles(await pickFiles(folder: folder)),
      source: _source,
      onEdited: _edited,
      error: _error,
      warnings: _warnings,
      designer: switch (_json) {
        final Map<String, Object?> json when _error == null =>
          Designer(edit: SkinEdit(json, side: _dark ? 'dark' : 'light'), onChanged: _designed),
        _ => null,
      },
      onSave: () => saveText('skin.jsonc', _source.text),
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
        child: wide
            ? Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                SizedBox(width: 420, child: controls),
                const VerticalDivider(width: 1),
                Expanded(child: preview),
              ])
            : ListView(children: [
                SizedBox(height: 480, child: preview),
                const Divider(height: 1),
                SizedBox(height: 900, child: controls),
              ]),
      ),
    );
  }
}

class _Controls extends StatelessWidget {
  const _Controls({
    required this.builtIn,
    required this.names,
    required this.ownName,
    required this.onBuiltIn,
    required this.device,
    required this.onDevice,
    required this.page,
    required this.onPage,
    required this.dark,
    required this.onDark,
    required this.onPick,
    required this.source,
    required this.onEdited,
    required this.error,
    required this.warnings,
    required this.designer,
    required this.onSave,
  });
  final String? builtIn;

  /// The design panel, or null while the file cannot be read.
  final Widget? designer;
  final VoidCallback onSave;

  /// Built-in skin names by id.
  final Map<String, String> names;

  /// The name of a skin the user opened.
  final String ownName;
  final ValueChanged<String> onBuiltIn;
  final PreviewDevice device;
  final ValueChanged<PreviewDevice> onDevice;
  final PreviewPage page;
  final ValueChanged<PreviewPage> onPage;
  final bool dark;
  final ValueChanged<bool> onDark;
  final void Function(bool folder) onPick;
  final TextEditingController source;
  final ValueChanged<String> onEdited;
  final String? error;
  final List<String> warnings;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsets.all(Space.l),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Text('Lumtub skin preview', style: text.titleLarge),
        const SizedBox(height: Space.xs),
        Text(
            'Pick a built-in skin, or open your skin folder (or drop skin.jsonc with its '
            'pictures and fonts here). Change colours and parts in Design, or edit the file, '
            'and save it as skin.jsonc.',
            style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
        const SizedBox(height: Space.m),
        DropdownButtonFormField<String>(
          // Opening a skin of one's own clears the choice.
          key: ValueKey(builtIn),
          initialValue: builtIn,
          isExpanded: true,
          decoration: const InputDecoration(labelText: 'Skin', isDense: true),
          hint: Text(ownName),
          items: [
            for (final id in builtInSkinIds)
              DropdownMenuItem(value: id, child: Text(names[id] ?? id)),
          ],
          onChanged: (id) {
            if (id != null) onBuiltIn(id);
          },
        ),
        const SizedBox(height: Space.s),
        Row(children: [
          Expanded(
              child: FilledButton(
                  onPressed: () => onPick(true), child: const Text('Open skin folder'))),
          const SizedBox(width: Space.s),
          Expanded(
              child:
                  OutlinedButton(onPressed: () => onPick(false), child: const Text('Open files'))),
        ]),
        const SizedBox(height: Space.m),
        SegmentedButton<PreviewDevice>(
          segments: [
            for (final d in PreviewDevice.values) ButtonSegment(value: d, label: Text(d.label)),
          ],
          selected: {device},
          showSelectedIcon: false,
          onSelectionChanged: (s) => onDevice(s.first),
        ),
        const SizedBox(height: Space.s),
        Row(children: [
          Expanded(
            child: SegmentedButton<PreviewPage>(
              segments: const [
                ButtonSegment(value: PreviewPage.home, label: Text('Home')),
                ButtonSegment(value: PreviewPage.watch, label: Text('Watch')),
              ],
              selected: {page},
              showSelectedIcon: false,
              onSelectionChanged: (s) => onPage(s.first),
            ),
          ),
          const SizedBox(width: Space.m),
          const Text('Dark'),
          Switch(value: dark, onChanged: onDark),
        ]),
        const SizedBox(height: Space.m),
        Expanded(
          flex: 4,
          child: DefaultTabController(
            length: 2,
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              Row(children: [
                const Expanded(
                  child: TabBar(
                    isScrollable: true,
                    tabAlignment: TabAlignment.start,
                    tabs: [Tab(text: 'Design'), Tab(text: 'skin.jsonc')],
                  ),
                ),
                OutlinedButton.icon(
                  onPressed: error == null ? onSave : null,
                  icon: const Icon(Icons.download, size: 18),
                  label: const Text('Save'),
                ),
              ]),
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
        Text(
            error != null
                ? 'The file cannot be read'
                : warnings.isEmpty
                    ? 'No warnings: the skin passes the check'
                    : '${warnings.length} warning${warnings.length == 1 ? '' : 's'}',
            style: text.titleSmall?.copyWith(
                color: error != null || warnings.isNotEmpty ? colors.error : colors.primary)),
        if (error != null || warnings.isNotEmpty) ...[
          const SizedBox(height: Space.xs),
          Expanded(
            child: SelectionArea(
              child: ListView(children: [
                if (error != null) Text(error!, style: text.bodySmall),
                for (final w in warnings)
                  Padding(
                      padding: const EdgeInsets.only(bottom: Space.xs),
                      child: Text('• $w', style: text.bodySmall)),
              ]),
            ),
          ),
        ],
      ]),
    );
  }
}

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
    return ColoredBox(
      color: context.colors.surfaceContainerLow,
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: Column(children: [
          if (skin.followsThemeMode)
            Padding(
              padding: const EdgeInsets.only(bottom: Space.s),
              child: Text(
                  'This skin follows the light or dark mode; switch Dark to see the other side.',
                  style: Theme.of(context).textTheme.bodySmall),
            )
          else if (dark)
            Padding(
              padding: const EdgeInsets.only(bottom: Space.s),
              child: Text('This skin has one look ("brightness": "${skin.brightness.name}").',
                  style: Theme.of(context).textTheme.bodySmall),
            ),
          Expanded(
            child: FittedBox(
              child: Container(
                width: size.width,
                height: size.height,
                decoration: BoxDecoration(
                  border: Border.all(color: Colors.black26),
                  borderRadius: BorderRadius.circular(device == PreviewDevice.phone ? 28 : 6),
                  boxShadow: const [
                    BoxShadow(color: Colors.black26, blurRadius: 24, offset: Offset(0, 8))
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
        ]),
      ),
    );
  }
}
