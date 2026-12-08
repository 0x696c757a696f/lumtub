import 'dart:async';
import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../app_log.dart';
import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
import '../../save_file.dart';
import '../../translation.dart';
import '../../wander/wander_controller.dart';
import '../../wander/wander_models.dart';
import '../app_icons.dart';
import '../common.dart';
import '../dialog_growth.dart';
import '../skin_paint.dart';
import '../theme.dart';

/// The collections Wander picks from: the built-in ones, and the ones the
/// user subscribed to or imported, each of which can be turned off,
/// updated or removed (W-F05, W-F14).
Future<void> openWanderCollections(BuildContext context, AppController controller) =>
    Navigator.of(context).push(
      MaterialPageRoute<void>(builder: (context) => _CollectionsPage(controller: controller)),
    );

/// What the pool holds and the chance of each group at the next pick,
/// worked out on this device (the pool statistics the user asked for).
Future<void> openWanderPool(BuildContext context, AppController controller) =>
    Navigator.of(context).push(
      MaterialPageRoute<void>(builder: (context) => _PoolPage(controller: controller)),
    );

/// The largest file read as a collection.
const _maxFile = 1024 * 1024;

/// Maximum reading width for collection management and pool statistics.
const _pageMaxWidth = 960.0;

class _CollectionsPage extends StatefulWidget {
  const _CollectionsPage({required this.controller});

  final AppController controller;

  @override
  State<_CollectionsPage> createState() => _CollectionsPageState();
}

class _CollectionsPageState extends State<_CollectionsPage> {
  @override
  void initState() {
    super.initState();
    Device.focusFirstOnTv();
  }

  @override
  Widget build(BuildContext context) {
    final wander = widget.controller.wander;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final colors = context.colors;
    final padding = tv
        ? Space.xxl
        : phone
            ? Space.l
            : AppStyle.pagePadding;

    return Scaffold(
      appBar: SkinAppBar(AppBar(title: Text(tr('My collections')))),
      body: wander == null
          ? const SizedBox.shrink()
          : ListenableBuilder(
              listenable: wander,
              builder: (context, _) => Align(
                alignment: AlignmentDirectional.topCenter,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: _pageMaxWidth),
                  child: FocusTraversalGroup(
                    policy: ReadingOrderTraversalPolicy(),
                    child: ListView(
                      padding: EdgeInsets.fromLTRB(padding, Space.l, padding, Space.huge),
                      children: [
                        _CollectionsIntroCard(
                          onSubscribe: () => unawaited(_subscribe(context, wander)),
                          onImport: () => unawaited(_import(context, wander)),
                          onExport: () => unawaited(_export(context, widget.controller)),
                        ),
                        if (wander.problems.isNotEmpty) ...[
                          const SizedBox(height: Space.l),
                          ErrorBanner(wander.problems.join('\n')),
                        ],
                        const SizedBox(height: Space.xxl),
                        _SectionHeading(
                          icon: AppIcons.link,
                          title: tr('Added by you'),
                          subtitle: tr('Not reviewed by Lumtub'),
                        ),
                        const SizedBox(height: Space.m),
                        if (wander.sources.isEmpty)
                          DecoratedBox(
                            decoration: BoxDecoration(
                              color: colors.surfaceContainerLow,
                              borderRadius: context.cardRadius,
                              border: Border.all(color: colors.outlineVariant),
                            ),
                            child: Padding(
                              padding: const EdgeInsets.all(Space.l),
                              child: Text(
                                tr('None yet.'),
                                style: context.text.bodyMedium?.copyWith(
                                  color: colors.onSurfaceVariant,
                                ),
                              ),
                            ),
                          )
                        else
                          for (final (index, source) in wander.sources.indexed) ...[
                            if (index > 0) const SizedBox(height: Space.m),
                            _SourceCard(wander: wander, source: source),
                          ],
                        const SizedBox(height: Space.xxl),
                        _SectionHeading(
                          icon: AppIcons.sealCheck,
                          title: tr('Built into Lumtub'),
                          subtitle: tr(
                            'Chosen by people and reviewed in Lumtub’s GitHub repository',
                          ),
                        ),
                        const SizedBox(height: Space.m),
                        _OfficialGrid(wander: wander),
                        const SizedBox(height: Space.l),
                        Wrap(
                          spacing: Space.s,
                          runSpacing: Space.s,
                          children: [
                            OutlinedButton.icon(
                              style: tv
                                  ? OutlinedButton.styleFrom(minimumSize: const Size(0, 50))
                                  : null,
                              icon: Icon(AppIcons.arrowsClockwise, size: tv ? 20 : 18),
                              label: Text(tr('Check GitHub for newer built-in collections')),
                              onPressed: () => unawaited(_refreshOfficial(context, wander)),
                            ),
                            TextButton.icon(
                              style:
                                  tv ? TextButton.styleFrom(minimumSize: const Size(0, 50)) : null,
                              icon: Icon(AppIcons.plusCircle, size: tv ? 20 : 18),
                              label: Text(tr('Suggest a video for the built-in collections')),
                              onPressed: () => unawaited(
                                openExternal(
                                  'https://github.com/0x696c757a696f/lumtub/blob/main/wander/README.md',
                                ),
                              ),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
    );
  }

  Future<void> _refreshOfficial(BuildContext context, WanderController wander) async {
    final failed = await wander.refreshOfficial();
    if (!context.mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          failed.isEmpty ? tr('The built-in collections are up to date') : failed.join('\n'),
        ),
      ),
    );
  }

  Future<void> _subscribe(BuildContext context, WanderController wander) async {
    final url = await showAppDialog<String>(
      context: context,
      builder: (_) => const _AddressDialog(),
    );
    if (url == null || !context.mounted) return;
    final (preview, error) = await WanderController.fetchPreview(url);
    if (!context.mounted) return;
    await _confirm(context, wander, preview, error);
  }

  Future<void> _import(BuildContext context, WanderController wander) async {
    final file = await openFile(
      acceptedTypeGroups: [
        XTypeGroup(label: tr('Collection'), extensions: const ['json']),
      ],
    );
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
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(tr('Add some favorites first'))),
      );
      return;
    }
    final details = await showAppDialog<(String, String, String)>(
      context: context,
      builder: (_) => const _ExportDialog(),
    );
    if (details == null || !context.mounted) return;
    final text = WanderController.export(
      title: details.$1,
      author: details.$2,
      description: details.$3,
      items: favorites,
    );
    if (text == null) return;
    await saveFileAs(
      'collection.json',
      Uint8List.fromList(utf8.encode(text)),
      mime: 'application/json',
      label: tr('Collection'),
      extension: 'json',
    );
  }
}

class _CollectionsIntroCard extends StatelessWidget {
  const _CollectionsIntroCard({
    required this.onSubscribe,
    required this.onImport,
    required this.onExport,
  });

  final VoidCallback onSubscribe;
  final VoidCallback onImport;
  final VoidCallback onExport;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final minHeight = tv ? 52.0 : (phone ? 46.0 : 42.0);
    final iconSize = tv ? 20.0 : 18.0;

    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Padding(
        padding: EdgeInsets.all(phone ? Space.l : Space.xl),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              tr(
                'Anyone can make a collection: a small JSON file of videos and why they are worth watching, published on their own website or GitHub. Lumtub has no accounts and no server; you choose whose collections to follow.',
              ),
              style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
                color: colors.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: Space.l),
            Wrap(
              spacing: Space.s,
              runSpacing: Space.s,
              children: [
                FilledButton.icon(
                  style: FilledButton.styleFrom(minimumSize: Size(0, minHeight)),
                  icon: Icon(AppIcons.link, size: iconSize),
                  label: Text(tr('Subscribe by address')),
                  onPressed: onSubscribe,
                ),
                OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(minimumSize: Size(0, minHeight)),
                  icon: Icon(AppIcons.fileArrowUp, size: iconSize),
                  label: Text(tr('Import a file')),
                  onPressed: onImport,
                ),
                OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(minimumSize: Size(0, minHeight)),
                  icon: Icon(AppIcons.share, size: iconSize),
                  label: Text(tr('Share my favorites as a collection')),
                  onPressed: onExport,
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Shows built-in collections in two balanced columns on wide screens and one
/// column on phones, TVs, or enlarged text scales.
class _OfficialGrid extends StatelessWidget {
  const _OfficialGrid({required this.wander});

  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final entries = <(String, WanderSummary)>[
      for (final id in WanderController.builtIn)
        if (wander.official[id] case final summary?) (id, summary),
    ];
    final tv = Device.tv;
    final growth = textGrowth(context);

    return LayoutBuilder(
      builder: (context, box) {
        final twoColumns = !tv && box.maxWidth >= 680 * growth;
        if (!twoColumns) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final (index, (id, summary)) in entries.indexed) ...[
                if (index > 0) const SizedBox(height: Space.s),
                _OfficialCard(
                  summary: summary,
                  enabled: !wander.disabledOfficial.contains(id),
                  onChanged: (on) => unawaited(wander.setOfficialEnabled(id, on)),
                ),
              ],
            ],
          );
        }

        final rows = <Widget>[];
        for (var i = 0; i < entries.length; i += 2) {
          final left = entries[i];
          final right = i + 1 < entries.length ? entries[i + 1] : null;
          rows.add(
            IntrinsicHeight(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(
                    child: _OfficialCard(
                      summary: left.$2,
                      enabled: !wander.disabledOfficial.contains(left.$1),
                      onChanged: (on) => unawaited(wander.setOfficialEnabled(left.$1, on)),
                    ),
                  ),
                  const SizedBox(width: Space.m),
                  Expanded(
                    child: right == null
                        ? const SizedBox.shrink()
                        : _OfficialCard(
                            summary: right.$2,
                            enabled: !wander.disabledOfficial.contains(right.$1),
                            onChanged: (on) => unawaited(wander.setOfficialEnabled(right.$1, on)),
                          ),
                  ),
                ],
              ),
            ),
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final (index, row) in rows.indexed) ...[
              if (index > 0) const SizedBox(height: Space.m),
              row,
            ],
          ],
        );
      },
    );
  }
}

class _OfficialCard extends StatelessWidget {
  const _OfficialCard({
    required this.summary,
    required this.enabled,
    required this.onChanged,
  });

  final WanderSummary summary;
  final bool enabled;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: SwitchListTile(
        contentPadding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.xs),
        title: Text(
          summary.title,
          style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600),
        ),
        subtitle: Text(
          tr('{0} videos · {1}', ['${summary.videos}', summary.author]),
          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
        ),
        value: enabled,
        onChanged: onChanged,
      ),
    );
  }
}

/// Shows what a collection holds before it is added; an error otherwise.
Future<void> _confirm(
  BuildContext context,
  WanderController wander,
  WanderPreview? preview,
  String? error,
) async {
  if (preview == null) {
    await showAppDialog<void>(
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
  final add = await showAppDialog<bool>(
    context: context,
    builder: (context) => AlertDialog(
      scrollable: true,
      title: Text(c.title),
      content: SizedBox(
        width: dialogWidth(context, 460),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(tr('By {0} (as they call themselves)', [c.author])),
            if (c.description.isNotEmpty) ...[
              const SizedBox(height: Space.s),
              Text(c.description),
            ],
            const SizedBox(height: Space.m),
            Text(
              tr('{0} videos', ['${c.entries.length}']),
              style: context.text.titleSmall,
            ),
            if (preview.host.isNotEmpty) ...[
              const SizedBox(height: Space.m),
              Text(
                tr(
                  'From {0}. Each update asks this website, which sees your IP address. Videos still play from YouTube as usual.',
                  [preview.host],
                ),
              ),
            ],
            const SizedBox(height: Space.m),
            Text(
              tr('Lumtub has not reviewed it. Only add collections from people you trust.'),
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context, false), child: Text(tr('Cancel'))),
        FilledButton(onPressed: () => Navigator.pop(context, true), child: Text(tr('Add'))),
      ],
    ),
  );
  if (add != true || !context.mounted) return;
  final same = wander.sources.any((s) => preview.url.isNotEmpty && s.url == preview.url);
  if (wander.isFull && !same) {
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          tr('You can add up to {0} collections; remove one first.', ['${wander.maxSources}']),
        ),
      ),
    );
    return;
  }
  final problem = await wander.add(preview);
  if (problem != null && context.mounted) {
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text(tr('This collection cannot be added'))),
    );
    logWarn('Wander: $problem');
  }
}

class _SectionHeading extends StatelessWidget {
  const _SectionHeading({
    required this.icon,
    required this.title,
    required this.subtitle,
  });

  final IconData icon;
  final String title;
  final String subtitle;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Icon(icon, size: 18, color: colors.primary),
            const SizedBox(width: Space.s),
            Expanded(
              child: Semantics(
                header: true,
                child: Text(
                  title,
                  style: context.text.titleMedium?.copyWith(fontWeight: FontWeight.w700),
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: Space.xs),
        Text(
          subtitle,
          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
        ),
      ],
    );
  }
}

class _SourceCard extends StatelessWidget {
  const _SourceCard({required this.wander, required this.source});

  final WanderController wander;
  final WanderSource source;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final c = source.collection;
    final where = source.url.isNotEmpty ? Uri.tryParse(source.url)?.host ?? '' : source.origin;

    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(
                c.title,
                style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600),
              ),
              subtitle: Text(
                tr('{0} videos · {1} · {2}', ['${c.videos}', c.author, where]),
                style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
              ),
              value: source.enabled,
              onChanged: (on) => unawaited(wander.setEnabled(source, on)),
            ),
            const SizedBox(height: Space.xs),
            Wrap(
              spacing: Space.s,
              runSpacing: Space.xs,
              children: [
                if (source.url.isNotEmpty)
                  OutlinedButton.icon(
                    icon: Icon(AppIcons.arrowsClockwise, size: 16),
                    label: Text(tr('Update')),
                    onPressed: () => unawaited(_refresh(context)),
                  ),
                TextButton.icon(
                  icon: Icon(AppIcons.trash, size: 16),
                  label: Text(tr('Remove')),
                  onPressed: () => unawaited(wander.remove(source)),
                ),
              ],
            ),
            // The webring: other collections this curator points to. Nothing is
            // fetched until the user subscribes to one.
            if (c.related.isNotEmpty) ...[
              const SizedBox(height: Space.m),
              Divider(color: colors.outlineVariant),
              const SizedBox(height: Space.m),
              Text(tr('This curator also recommends:'), style: context.text.labelLarge),
              const SizedBox(height: Space.xs),
              for (final r in c.related)
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  dense: true,
                  leading: Icon(AppIcons.link, size: 18, color: colors.onSurfaceVariant),
                  title: Text(r.title.isEmpty ? r.url : r.title),
                  subtitle: Text(
                    [Uri.tryParse(r.url)?.host ?? r.url, if (r.note.isNotEmpty) r.note].join(' · '),
                  ),
                  trailing: OutlinedButton(
                    child: Text(tr('Look')),
                    onPressed: () => unawaited(_previewRelated(context, r.url)),
                  ),
                ),
            ],
          ],
        ),
      ),
    );
  }

  Future<void> _refresh(BuildContext context) async {
    final error = await wander.refresh(source);
    if (!context.mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(error == null ? tr('Updated') : tr('Kept the last version: {0}', [error])),
      ),
    );
  }

  Future<void> _previewRelated(BuildContext context, String url) async {
    final (preview, error) = await WanderController.fetchPreview(url);
    if (context.mounted) await _confirm(context, wander, preview, error);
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
        content: SizedBox(
          width: dialogWidth(context, 460),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              TextField(
                controller: _field,
                autofocus: true,
                keyboardType: TextInputType.url,
                decoration: InputDecoration(
                  labelText: tr('Address'),
                  hintText: 'https://example.org/lumtub/collection.json',
                ),
                onSubmitted: (v) => Navigator.pop(context, v),
              ),
              const SizedBox(height: Space.s),
              Text(
                tr('Only https addresses on the public internet, without a query.'),
                style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
              ),
            ],
          ),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
            onPressed: () => Navigator.pop(context, _field.text),
            child: Text(tr('Look')),
          ),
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

  bool get _canSave => _title.text.trim().isNotEmpty && _author.text.trim().isNotEmpty;

  @override
  void initState() {
    super.initState();
    _title.addListener(_changed);
    _author.addListener(_changed);
  }

  void _changed() => setState(() {});

  @override
  void dispose() {
    _title
      ..removeListener(_changed)
      ..dispose();
    _author
      ..removeListener(_changed)
      ..dispose();
    _about.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
        scrollable: true,
        title: Text(tr('Share my favorites as a collection')),
        content: SizedBox(
          width: dialogWidth(context, 460),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              TextField(
                controller: _title,
                autofocus: true,
                decoration: InputDecoration(labelText: tr('Title')),
              ),
              const SizedBox(height: Space.m),
              TextField(
                controller: _author,
                decoration: InputDecoration(labelText: tr('Your name, as others will see it')),
              ),
              const SizedBox(height: Space.m),
              TextField(
                controller: _about,
                maxLines: 3,
                decoration: InputDecoration(labelText: tr('A few words about it (optional)')),
              ),
              const SizedBox(height: Space.m),
              Text(
                tr(
                  'The file holds only the videos, their titles and what you write here: no history, account or device. Publish it anywhere, and others can subscribe to it.',
                ),
                style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
              ),
            ],
          ),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
            onPressed: _canSave
                ? () => Navigator.pop(context, (_title.text, _author.text, _about.text))
                : null,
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
  void initState() {
    super.initState();
    Device.focusFirstOnTv();
  }

  @override
  Widget build(BuildContext context) {
    final wander = widget.controller.wander;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final padding = tv
        ? Space.xxl
        : phone
            ? Space.l
            : AppStyle.pagePadding;

    return Scaffold(
      appBar: SkinAppBar(AppBar(title: Text(tr('Pool and rules')))),
      body: FutureBuilder<Map<String, dynamic>>(
        future: _spread,
        builder: (context, snapshot) {
          final data = snapshot.data;
          if (wander == null || data == null) {
            return const Center(child: CircularProgressIndicator());
          }
          final spread = _stringMap(data['spread']);
          final chances = _stringMap(data['chances']);
          String sourceName(String id) =>
              wander.official[id]?.title ??
              wander.sources.where((s) => s.id == id).firstOrNull?.collection.title ??
              id;

          final figures = [
            ('${_asInt(spread['videos'])}', tr('Videos')),
            ('${_stringMap(spread['languages']).length}', tr('Languages')),
            ('${_asInt(spread['creators'])}', tr('Channels')),
            ('${_stringMap(spread['sources']).length}', tr('Collections')),
          ];

          return Align(
            alignment: AlignmentDirectional.topCenter,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: _pageMaxWidth),
              child: ListView(
                padding: EdgeInsets.fromLTRB(padding, Space.l, padding, Space.huge),
                children: [
                  _FigureGrid(figures: figures),
                  const SizedBox(height: Space.xl),
                  _FactsCard(wander: wander),
                  const SizedBox(height: Space.xxl),
                  Semantics(
                    header: true,
                    child: Text(
                      tr('Chance that the next video is in each group'),
                      style: context.text.titleMedium?.copyWith(fontWeight: FontWeight.w700),
                    ),
                  ),
                  const SizedBox(height: Space.xs),
                  Text(
                    tr('Worked out exactly from the rule and the pool as filtered now.'),
                    style: context.text.bodySmall?.copyWith(
                      color: context.colors.onSurfaceVariant,
                    ),
                  ),
                  for (final (key, title, name) in [
                    ('languages', tr('Language'), _poolLanguageLabel),
                    ('topics', tr('Topic'), wanderTopicLabel),
                    ('regions', tr('Region'), (String r) => r == 'ZZ' ? tr('Not known') : r),
                    ('decades', tr('Decade'), (String d) => d == 'unknown' ? tr('Not known') : d),
                    ('sources', tr('Collection'), sourceName),
                    ('heats', tr('Popularity'), wanderHeatLabel),
                  ])
                    _SharesCard(
                      title: title,
                      counts: _stringMap(spread[key]),
                      chances: _stringMap(chances[key]),
                      name: name,
                    ),
                ],
              ),
            ),
          );
        },
      ),
    );
  }
}

Map<String, Object?> _stringMap(Object? value) => value is Map<Object?, Object?>
    ? {
        for (final entry in value.entries)
          if (entry.key case final String k) k: entry.value,
      }
    : const {};

int _asInt(Object? value) => value is num ? value.toInt() : 0;

double _asDouble(Object? value) => value is num ? value.toDouble() : 0.0;

String _poolLanguageLabel(String code) {
  if (code == 'und') return tr('Not known');
  final named = SubtitleOption.languageName(code);
  if (named != code) return named;
  return TranslationLanguage.ofTag(code)?.label ?? code;
}

class _FigureGrid extends StatelessWidget {
  const _FigureGrid({required this.figures});

  final List<(String, String)> figures;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final growth = textGrowth(context);
    return LayoutBuilder(
      builder: (context, box) {
        final columns = (box.maxWidth / (168 * growth)).floor().clamp(1, 4);
        final tileWidth = (box.maxWidth - Space.m * (columns - 1)) / columns;
        return Wrap(
          spacing: Space.m,
          runSpacing: Space.m,
          children: [
            for (final (value, label) in figures)
              SizedBox(
                width: math.max(120, tileWidth),
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: colors.surfaceContainerLow,
                    borderRadius: context.cardRadius,
                    border: Border.all(color: colors.outlineVariant),
                  ),
                  child: Padding(
                    padding: const EdgeInsets.all(Space.l),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          value,
                          style: context.text.headlineMedium?.copyWith(
                            fontWeight: FontWeight.w700,
                            fontFeatures: const [FontFeature.tabularFigures()],
                          ),
                        ),
                        const SizedBox(height: Space.xs),
                        Text(
                          label,
                          style: context.text.bodySmall?.copyWith(
                            color: colors.onSurfaceVariant,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
          ],
        );
      },
    );
  }
}

class _FactsCard extends StatelessWidget {
  const _FactsCard({required this.wander});

  final WanderController wander;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final rows = [
      (tr('Behaviour profile'), tr('None')),
      (tr('Paid placement'), tr('None')),
      (
        tr('Where picks are made'),
        tr('On this device, with the system’s secure random numbers'),
      ),
      (tr('Rule in use'), '${wander.mode.label}: ${wander.mode.rule}'),
    ];

    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: LayoutBuilder(
          builder: (context, box) {
            final stack = box.maxWidth < 480 * textGrowth(context);
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (index, (label, value)) in rows.indexed) ...[
                  if (index > 0) ...[
                    const SizedBox(height: Space.s),
                    Divider(color: colors.outlineVariant),
                    const SizedBox(height: Space.s),
                  ],
                  if (stack)
                    Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          label,
                          style: context.text.labelLarge?.copyWith(fontWeight: FontWeight.w600),
                        ),
                        const SizedBox(height: Space.xs),
                        Text(
                          value,
                          style: context.text.bodyMedium?.copyWith(
                            color: colors.onSurfaceVariant,
                          ),
                        ),
                      ],
                    )
                  else
                    Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        SizedBox(
                          width: 200,
                          child: Text(
                            label,
                            style: context.text.bodyMedium?.copyWith(fontWeight: FontWeight.w600),
                          ),
                        ),
                        const SizedBox(width: Space.l),
                        Expanded(
                          child: Text(
                            value,
                            style: context.text.bodyMedium?.copyWith(
                              color: colors.onSurfaceVariant,
                            ),
                          ),
                        ),
                      ],
                    ),
                ],
              ],
            );
          },
        ),
      ),
    );
  }
}

class _SharesCard extends StatelessWidget {
  const _SharesCard({
    required this.title,
    required this.counts,
    required this.chances,
    required this.name,
  });

  final String title;
  final Map<String, Object?> counts;
  final Map<String, Object?> chances;
  final String Function(String) name;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final keys = counts.keys.toList()
      ..sort((a, b) => _asDouble(chances[b]).compareTo(_asDouble(chances[a])));
    if (keys.isEmpty) return const SizedBox.shrink();

    return Padding(
      padding: const EdgeInsets.only(top: Space.l),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: colors.surfaceContainerLow,
          borderRadius: context.cardRadius,
          border: Border.all(color: colors.outlineVariant),
        ),
        child: Padding(
          padding: const EdgeInsets.all(Space.l),
          child: LayoutBuilder(
            builder: (context, box) {
              final stack = box.maxWidth < 520 * textGrowth(context);
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Semantics(
                    header: true,
                    child: Text(
                      title,
                      style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w700),
                    ),
                  ),
                  const SizedBox(height: Space.m),
                  for (final key in keys.take(30))
                    _ShareRow(
                      label: name(key),
                      chance: _asDouble(chances[key]).clamp(0.0, 1.0),
                      count: _asInt(counts[key]),
                      stack: stack,
                    ),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}

class _ShareRow extends StatelessWidget {
  const _ShareRow({
    required this.label,
    required this.chance,
    required this.count,
    required this.stack,
  });

  final String label;
  final double chance;
  final int count;
  final bool stack;

  @override
  Widget build(BuildContext context) {
    final stat = tr('{0}% · {1} videos', [(chance * 100).toStringAsFixed(1), '$count']);
    final bar = LinearProgressIndicator(
      value: chance,
      minHeight: 6,
      borderRadius: const BorderRadius.all(Radius.circular(Radii.xs)),
    );

    if (stack) {
      return Padding(
        padding: const EdgeInsets.only(bottom: Space.m),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Expanded(child: Text(label, overflow: TextOverflow.ellipsis)),
                const SizedBox(width: Space.s),
                Text(
                  stat,
                  style: context.text.bodySmall?.copyWith(
                    color: context.colors.onSurfaceVariant,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ],
            ),
            const SizedBox(height: Space.xs),
            bar,
          ],
        ),
      );
    }

    return Padding(
      padding: const EdgeInsets.symmetric(vertical: Space.xs),
      child: Row(
        children: [
          SizedBox(width: 176, child: Text(label, overflow: TextOverflow.ellipsis)),
          const SizedBox(width: Space.m),
          Expanded(child: bar),
          const SizedBox(width: Space.m),
          SizedBox(
            width: 136,
            child: Text(
              stat,
              textAlign: TextAlign.end,
              style: context.text.bodySmall?.copyWith(
                color: context.colors.onSurfaceVariant,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
