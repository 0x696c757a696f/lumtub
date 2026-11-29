import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../app_log.dart';
import '../../l10n/l10n.dart';
import '../../save_file.dart';
import '../../wander/wander_controller.dart';
import '../../wander/wander_models.dart';
import '../app_icons.dart';
import '../common.dart';
import '../skin_paint.dart';
import '../theme.dart';

/// The collections Wander picks from: the built-in ones, and the ones the
/// user subscribed to or imported, each of which can be turned off,
/// updated or removed (W-F05, W-F14).
Future<void> openWanderCollections(BuildContext context, AppController controller) =>
    Navigator.of(context).push(
        MaterialPageRoute<void>(builder: (context) => _CollectionsPage(controller: controller)));

/// What the pool holds and the chance of each group at the next pick,
/// worked out on this device (the pool statistics the user asked for).
Future<void> openWanderPool(BuildContext context, AppController controller) => Navigator.of(context)
    .push(MaterialPageRoute<void>(builder: (context) => _PoolPage(controller: controller)));

/// The largest file read as a collection.
const _maxFile = 1024 * 1024;

class _CollectionsPage extends StatelessWidget {
  const _CollectionsPage({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final wander = controller.wander;
    return Scaffold(
      appBar: SkinAppBar(AppBar(title: Text(tr('My collections')))),
      body: wander == null
          ? const SizedBox.shrink()
          : ListenableBuilder(
              listenable: wander,
              builder: (context, _) => ListView(
                padding: const EdgeInsets.all(AppStyle.pagePadding),
                children: [
                  Text(tr('Anyone can make a collection: a small JSON file of videos and why they are worth watching, published on their own website or GitHub. Lumtub has no accounts and no server; you choose whose collections to follow.'),
                      style: context.text.bodyMedium
                          ?.copyWith(color: context.colors.onSurfaceVariant)),
                  const SizedBox(height: Space.l),
                  Wrap(spacing: Space.s, runSpacing: Space.s, children: [
                    FilledButton.icon(
                      icon: Icon(AppIcons.link, size: 18),
                      label: Text(tr('Subscribe by address')),
                      onPressed: () => _subscribe(context, wander),
                    ),
                    OutlinedButton.icon(
                      icon: Icon(AppIcons.fileArrowUp, size: 18),
                      label: Text(tr('Import a file')),
                      onPressed: () => _import(context, wander),
                    ),
                    OutlinedButton.icon(
                      icon: Icon(AppIcons.share, size: 18),
                      label: Text(tr('Share my favorites as a collection')),
                      onPressed: () => _export(context, controller),
                    ),
                  ]),
                  if (wander.problems.isNotEmpty) ...[
                    const SizedBox(height: Space.l),
                    ErrorBanner(wander.problems.join('\n')),
                  ],
                  const SizedBox(height: Space.xl),
                  _Heading(tr('Added by you'), tr('Not reviewed by Lumtub')),
                  if (wander.sources.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: Space.m),
                      child: Text(tr('None yet.'),
                          style: context.text.bodyMedium
                              ?.copyWith(color: context.colors.onSurfaceVariant)),
                    ),
                  for (final s in wander.sources) _SourceTile(wander: wander, source: s),
                  const SizedBox(height: Space.xl),
                  _Heading(tr('Built into Lumtub'),
                      tr('Chosen by people and reviewed in Lumtub’s GitHub repository')),
                  for (final id in WanderController.builtIn)
                    if (wander.official[id] case final c?)
                      SwitchListTile(
                        contentPadding: EdgeInsets.zero,
                        title: Text(c.title),
                        subtitle: Text(tr('{0} videos · {1}', ['${c.videos}', c.author])),
                        value: !wander.disabledOfficial.contains(id),
                        onChanged: (on) => wander.setOfficialEnabled(id, on),
                      ),
                  const SizedBox(height: Space.s),
                  Wrap(spacing: Space.s, runSpacing: Space.s, children: [
                    OutlinedButton.icon(
                      icon: Icon(AppIcons.arrowsClockwise, size: 18),
                      label: Text(tr('Check GitHub for newer built-in collections')),
                      onPressed: () async {
                        final failed = await wander.refreshOfficial();
                        if (!context.mounted) return;
                        ScaffoldMessenger.of(context).showSnackBar(SnackBar(
                            content: Text(failed.isEmpty
                                ? tr('The built-in collections are up to date')
                                : failed.join('\n'))));
                      },
                    ),
                    TextButton.icon(
                      icon: Icon(AppIcons.plusCircle, size: 18),
                      label: Text(tr('Suggest a video for the built-in collections')),
                      onPressed: () => openExternal(
                          'https://github.com/0x696c757a696f/lumtub/blob/main/wander/README.md'),
                    ),
                  ]),
                ],
              ),
            ),
    );
  }

  Future<void> _subscribe(BuildContext context, WanderController wander) async {
    final url = await showDialog<String>(context: context, builder: (_) => const _AddressDialog());
    if (url == null || !context.mounted) return;
    final (preview, error) = await WanderController.fetchPreview(url);
    if (!context.mounted) return;
    await _confirm(context, wander, preview, error);
  }

  Future<void> _import(BuildContext context, WanderController wander) async {
    final file = await openFile(acceptedTypeGroups: [
      XTypeGroup(label: tr('Collection'), extensions: const ['json'])
    ]);
    if (file == null || !context.mounted) return;
    if (await file.length() > _maxFile) {
      if (context.mounted) {
        await _confirm(context, wander, null, tr('The file is larger than 1 MB'));
      }
      return;
    }
    final text = utf8.decode(await file.readAsBytes(), allowMalformed: true);
    final (preview, error) = WanderController.check(text, origin: file.name);
    if (context.mounted) await _confirm(context, wander, preview, error);
  }

  Future<void> _export(BuildContext context, AppController controller) async {
    final favorites = controller.library?.favorites ?? const [];
    if (favorites.isEmpty) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(tr('Add some favorites first'))));
      return;
    }
    final details = await showDialog<(String, String, String)>(
        context: context, builder: (_) => const _ExportDialog());
    if (details == null || !context.mounted) return;
    final text = WanderController.export(
        title: details.$1, author: details.$2, description: details.$3, items: favorites);
    if (text == null) return;
    await saveFileAs('collection.json', Uint8List.fromList(utf8.encode(text)),
        mime: 'application/json', label: tr('Collection'), extension: 'json');
  }
}

/// Shows what a collection holds before it is added; an error otherwise.
Future<void> _confirm(
    BuildContext context, WanderController wander, WanderPreview? preview, String? error) async {
  if (preview == null) {
    await showDialog<void>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(tr('This collection cannot be added')),
        content: Text(error ?? ''),
        actions: [TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('OK')))],
      ),
    );
    return;
  }
  final c = preview.collection;
  final add = await showDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      scrollable: true,
      title: Text(c.title),
      content: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(tr('By {0} (as they call themselves)', [c.author])),
        if (c.description.isNotEmpty) ...[const SizedBox(height: Space.s), Text(c.description)],
        const SizedBox(height: Space.m),
        Text(tr('{0} videos', ['${c.entries.length}'])),
        if (preview.host.isNotEmpty) ...[
          const SizedBox(height: Space.m),
          Text(tr(
              'From {0}. Each update asks this website, which sees your IP address. Videos still play from YouTube as usual.',
              [preview.host])),
        ],
        const SizedBox(height: Space.m),
        Text(tr('Lumtub has not reviewed it. Only add collections from people you trust.'),
            style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
      ]),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context, false), child: Text(tr('Cancel'))),
        FilledButton(onPressed: () => Navigator.pop(context, true), child: Text(tr('Add'))),
      ],
    ),
  );
  if (add != true || !context.mounted) return;
  final same = wander.sources.any((s) => preview.url.isNotEmpty && s.url == preview.url);
  if (wander.isFull && !same) {
    ScaffoldMessenger.of(context).showSnackBar(SnackBar(
        content: Text(
            tr('You can add up to {0} collections; remove one first.', ['${wander.maxSources}']))));
    return;
  }
  final problem = await wander.add(preview);
  if (problem != null && context.mounted) {
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(tr('This collection cannot be added'))));
    logWarn('Wander: $problem');
  }
}

class _Heading extends StatelessWidget {
  const _Heading(this.title, this.subtitle);
  final String title;
  final String subtitle;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(bottom: Space.s),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Semantics(header: true, child: Text(title, style: context.text.titleMedium)),
          Text(subtitle,
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
        ]),
      );
}

class _SourceTile extends StatelessWidget {
  const _SourceTile({required this.wander, required this.source});
  final WanderController wander;
  final WanderSource source;

  @override
  Widget build(BuildContext context) {
    final c = source.collection;
    final where = source.url.isNotEmpty ? Uri.tryParse(source.url)?.host ?? '' : source.origin;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      SwitchListTile(
        contentPadding: EdgeInsets.zero,
        title: Text(c.title),
        subtitle: Text(tr('{0} videos · {1} · {2}', ['${c.videos}', c.author, where])),
        value: source.enabled,
        onChanged: (on) => wander.setEnabled(source, on),
      ),
      Wrap(spacing: Space.s, children: [
        if (source.url.isNotEmpty)
          TextButton.icon(
            icon: Icon(AppIcons.arrowsClockwise, size: 18),
            label: Text(tr('Update')),
            onPressed: () async {
              final error = await wander.refresh(source);
              if (!context.mounted) return;
              ScaffoldMessenger.of(context).showSnackBar(SnackBar(
                  content: Text(
                      error == null ? tr('Updated') : tr('Kept the last version: {0}', [error]))));
            },
          ),
        TextButton.icon(
          icon: Icon(AppIcons.trash, size: 18),
          label: Text(tr('Remove')),
          onPressed: () => wander.remove(source),
        ),
      ]),
      // The webring: other collections this curator points to. Nothing is
      // fetched until the user subscribes to one.
      if (c.related.isNotEmpty) ...[
        Text(tr('This curator also recommends:'), style: context.text.labelLarge),
        for (final r in c.related)
          ListTile(
            contentPadding: const EdgeInsetsDirectional.only(start: Space.l),
            dense: true,
            leading: Icon(AppIcons.link, size: 18),
            title: Text(r.title.isEmpty ? r.url : r.title),
            subtitle: Text(
                [Uri.tryParse(r.url)?.host ?? r.url, if (r.note.isNotEmpty) r.note].join(' · ')),
            trailing: TextButton(
              child: Text(tr('Look')),
              onPressed: () async {
                final (preview, error) = await WanderController.fetchPreview(r.url);
                if (context.mounted) await _confirm(context, wander, preview, error);
              },
            ),
          ),
      ],
      const Divider(),
    ]);
  }
}

class _AddressDialog extends StatefulWidget {
  const _AddressDialog();

  @override
  State<_AddressDialog> createState() => _AddressDialogState();
}

class _AddressDialogState extends State<_AddressDialog> {
  final _field = TextEditingController();

  @override
  void dispose() {
    _field.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
        title: Text(tr('Subscribe to a collection')),
        content: Column(mainAxisSize: MainAxisSize.min, children: [
          TextField(
            controller: _field,
            autofocus: true,
            keyboardType: TextInputType.url,
            decoration: InputDecoration(
                labelText: tr('Address'), hintText: 'https://example.org/lumtub/collection.json'),
            onSubmitted: (v) => Navigator.pop(context, v),
          ),
          const SizedBox(height: Space.s),
          Text(tr('Only https addresses on the public internet, without a query.'),
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
        ]),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
              onPressed: () => Navigator.pop(context, _field.text), child: Text(tr('Look'))),
        ],
      );
}

class _ExportDialog extends StatefulWidget {
  const _ExportDialog();

  @override
  State<_ExportDialog> createState() => _ExportDialogState();
}

class _ExportDialogState extends State<_ExportDialog> {
  final _title = TextEditingController();
  final _author = TextEditingController();
  final _about = TextEditingController();

  @override
  void dispose() {
    _title.dispose();
    _author.dispose();
    _about.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
        scrollable: true,
        title: Text(tr('Share my favorites as a collection')),
        content: Column(mainAxisSize: MainAxisSize.min, children: [
          TextField(controller: _title, decoration: InputDecoration(labelText: tr('Title'))),
          TextField(
              controller: _author,
              decoration: InputDecoration(labelText: tr('Your name, as others will see it'))),
          TextField(
              controller: _about,
              maxLines: 3,
              decoration: InputDecoration(labelText: tr('A few words about it (optional)'))),
          const SizedBox(height: Space.m),
          Text(
              tr('The file holds only the videos, their titles and what you write here: no history, account or device. Publish it anywhere, and others can subscribe to it.'),
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
        ]),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
            onPressed: () {
              if (_title.text.trim().isEmpty || _author.text.trim().isEmpty) return;
              Navigator.pop(context, (_title.text, _author.text, _about.text));
            },
            child: Text(tr('Save')),
          ),
        ],
      );
}

/// 内容池统计: what the pool holds and the exact chance of each group at
/// the next pick, all worked out on this device.
class _PoolPage extends StatefulWidget {
  const _PoolPage({required this.controller});
  final AppController controller;

  @override
  State<_PoolPage> createState() => _PoolPageState();
}

class _PoolPageState extends State<_PoolPage> {
  late final Future<Map<String, dynamic>>? _spread = widget.controller.wander?.spread();

  @override
  Widget build(BuildContext context) {
    final wander = widget.controller.wander;
    return Scaffold(
      appBar: SkinAppBar(AppBar(title: Text(tr('Pool and rules')))),
      body: FutureBuilder<Map<String, dynamic>>(
        future: _spread,
        builder: (context, snapshot) {
          final data = snapshot.data;
          if (wander == null || data == null) {
            return const Center(child: CircularProgressIndicator());
          }
          final spread = data['spread'] as Map<String, dynamic>? ?? const {};
          final chances = data['chances'] as Map<String, dynamic>? ?? const {};
          String sourceName(String id) =>
              wander.official[id]?.title ??
              wander.sources.where((s) => s.id == id).firstOrNull?.collection.title ??
              id;
          return ListView(padding: const EdgeInsets.all(AppStyle.pagePadding), children: [
            Wrap(spacing: Space.xl, runSpacing: Space.l, children: [
              _Figure('${spread['videos'] ?? 0}', tr('Videos')),
              _Figure('${(spread['languages'] as Map?)?.length ?? 0}', tr('Languages')),
              _Figure('${spread['creators'] ?? 0}', tr('Channels')),
              _Figure('${(spread['sources'] as Map?)?.length ?? 0}', tr('Collections')),
            ]),
            const SizedBox(height: Space.xl),
            _Fact(tr('Behaviour profile'), tr('None')),
            _Fact(tr('Paid placement'), tr('None')),
            _Fact(tr('Where picks are made'),
                tr('On this device, with the system’s secure random numbers')),
            _Fact(tr('Rule in use'), '${wander.mode.label}: ${wander.mode.rule}'),
            const SizedBox(height: Space.xl),
            Text(tr('Chance that the next video is in each group'),
                style: context.text.titleMedium),
            Text(tr('Worked out exactly from the rule and the pool as filtered now.'),
                style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
            for (final (key, title, name) in [
              ('languages', tr('Language'), _languageLabel),
              ('topics', tr('Topic'), wanderTopicLabel),
              ('regions', tr('Region'), (String r) => r == 'ZZ' ? tr('Not known') : r),
              ('decades', tr('Decade'), (String d) => d == 'unknown' ? tr('Not known') : d),
              ('sources', tr('Collection'), sourceName),
            ])
              _Shares(
                title: title,
                counts: (spread[key] as Map?)?.cast<String, dynamic>() ?? const {},
                chances: (chances[key] as Map?)?.cast<String, dynamic>() ?? const {},
                name: name,
              ),
          ]);
        },
      ),
    );
  }
}

String _languageLabel(String code) => code == 'und' ? tr('Not known') : code;

class _Figure extends StatelessWidget {
  const _Figure(this.value, this.label);
  final String value;
  final String label;

  @override
  Widget build(BuildContext context) =>
      Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(value,
            style: context.text.headlineMedium?.copyWith(
                fontWeight: FontWeight.w700, fontFeatures: const [FontFeature.tabularFigures()])),
        Text(label,
            style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant)),
      ]);
}

class _Fact extends StatelessWidget {
  const _Fact(this.label, this.value);
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(bottom: Space.s),
        child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          SizedBox(width: 180, child: Text(label, style: context.text.bodyMedium)),
          Expanded(
              child: Text(value,
                  style:
                      context.text.bodyMedium?.copyWith(color: context.colors.onSurfaceVariant))),
        ]),
      );
}

class _Shares extends StatelessWidget {
  const _Shares(
      {required this.title, required this.counts, required this.chances, required this.name});
  final String title;
  final Map<String, dynamic> counts;
  final Map<String, dynamic> chances;
  final String Function(String) name;

  @override
  Widget build(BuildContext context) {
    final keys = counts.keys.toList()
      ..sort((a, b) => ((chances[b] as num?) ?? 0).compareTo((chances[a] as num?) ?? 0));
    return Padding(
      padding: const EdgeInsets.only(top: Space.l),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(title, style: context.text.titleSmall),
        const SizedBox(height: Space.xs),
        for (final key in keys.take(30))
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: Row(children: [
              SizedBox(width: 160, child: Text(name(key), overflow: TextOverflow.ellipsis)),
              Expanded(
                child: LinearProgressIndicator(
                  value: ((chances[key] as num?) ?? 0).toDouble().clamp(0, 1),
                  minHeight: 6,
                  borderRadius: const BorderRadius.all(Radius.circular(3)),
                ),
              ),
              SizedBox(
                width: 120,
                child: Text(
                  tr('{0}% · {1} videos',
                      [(((chances[key] as num?) ?? 0) * 100).toStringAsFixed(1), '${counts[key]}']),
                  textAlign: TextAlign.end,
                  style: const TextStyle(fontFeatures: [FontFeature.tabularFigures()]),
                ),
              ),
            ]),
          ),
      ]),
    );
  }
}
