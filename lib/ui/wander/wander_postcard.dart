import 'dart:async';

import 'package:flutter/services.dart' show Clipboard;
import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../app_log.dart';
import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
import '../../thumbnail_cache.dart';
import '../../wander/wander_controller.dart';
import '../app_icons.dart';
import '../common.dart';
import '../theme.dart';

/// Writes a postcard for [item] at [at] (W-F13): a few words and a moment,
/// carried whole in the link that is copied. Nothing is sent anywhere.
Future<void> writePostcard(BuildContext context, VideoItem item, Duration at) async {
  final link = await showPanel<String>(context, (context) => _WriteDialog(item: item, at: at));
  if (link == null || !context.mounted) return;
  await copyText(context, link, tr('Postcard link copied. Send it to whoever you like.'));
}

class _WriteDialog extends StatefulWidget {
  const _WriteDialog({required this.item, required this.at});

  final VideoItem item;
  final Duration at;

  @override
  State<_WriteDialog> createState() => _WriteDialogState();
}

class _WriteDialogState extends State<_WriteDialog> {
  final _message = TextEditingController();
  final _from = TextEditingController();
  final _moment = TextEditingController();
  String? _error;

  @override
  void initState() {
    super.initState();
    _moment.text = WanderController.moment(widget.at);
  }

  @override
  void dispose() {
    _message.dispose();
    _from.dispose();
    _moment.dispose();
    super.dispose();
  }

  void _make() {
    final (link, error) = WanderController.postcard(
      widget.item,
      _moment.text,
      _message.text,
      _from.text,
    );
    if (link == null) {
      setState(
        () => _error = error != null && error.startsWith('write the moment')
            ? tr('Write the moment as minutes:seconds, for example 1:23.')
            : tr('The postcard could not be made.'),
      );
      if (error != null) logWarn('Postcard: $error');
      return;
    }
    Navigator.pop(context, link);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return PanelDialog(
      title: Text(tr('Write a postcard')),
      scrollable: true,
      content: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: dialogWidth(context, 480)),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _PostcardVideoStamp(item: widget.item),
            const SizedBox(height: Space.l),
            TextField(
              controller: _moment,
              decoration: InputDecoration(
                labelText: tr('From the moment'),
                prefixIcon: Icon(AppIcons.clock, size: 18),
              ),
            ),
            const SizedBox(height: Space.m),
            TextField(
              controller: _message,
              minLines: 3,
              maxLines: 6,
              maxLength: 280,
              decoration: InputDecoration(labelText: tr('A few words')),
            ),
            const SizedBox(height: Space.xs),
            TextField(
              controller: _from,
              maxLength: 120,
              decoration: InputDecoration(labelText: tr('Signed (optional)')),
            ),
            const SizedBox(height: Space.s),
            DecoratedBox(
              decoration: BoxDecoration(
                color: colors.surfaceContainerLow,
                borderRadius: context.controlRadius,
                border: Border.all(color: colors.outlineVariant),
              ),
              child: Padding(
                padding: const EdgeInsets.all(Space.m),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Padding(
                      padding: const EdgeInsets.only(top: Space.xs / 2),
                      child: Icon(AppIcons.lockSimple, size: 16, color: colors.onSurfaceVariant),
                    ),
                    const SizedBox(width: Space.s),
                    Expanded(
                      child: Text(
                        tr(
                          'The words travel inside the link itself. No server keeps them, and anyone with the link can read them.',
                        ),
                        style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                      ),
                    ),
                  ],
                ),
              ),
            ),
            if (_error case final error?) ...[
              const SizedBox(height: Space.m),
              ErrorBanner(error),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
        FilledButton.icon(
          onPressed: _make,
          icon: Icon(AppIcons.link, size: 18),
          label: Text(tr('Copy the link')),
        ),
      ],
    );
  }
}

/// Compact stamp showing which video the postcard belongs to.
class _PostcardVideoStamp extends StatelessWidget {
  const _PostcardVideoStamp({required this.item});

  final VideoItem item;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.controlRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Padding(
        padding: const EdgeInsets.all(Space.s),
        child: Row(
          children: [
            ClipRRect(
              borderRadius: BorderRadius.circular(Radii.s),
              child: SizedBox(
                width: 88,
                child: AspectRatio(
                  aspectRatio: 16 / 9,
                  child: ColoredBox(
                    color: colors.surfaceContainerHighest,
                    child: Image(
                      image: CachedThumbnail(item.thumbnail, null),
                      fit: BoxFit.cover,
                      excludeFromSemantics: true,
                      errorBuilder: (_, __, ___) => Center(
                        child: Icon(AppIcons.filmSlate, size: 18, color: colors.onSurfaceVariant),
                      ),
                    ),
                  ),
                ),
              ),
            ),
            const SizedBox(width: Space.m),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    item.title,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w600),
                  ),
                  if (item.channel.isNotEmpty) ...[
                    const SizedBox(height: Space.xs),
                    Text(
                      item.channel,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                    ),
                  ],
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Opens a postcard someone sent: the link is pasted, read with limits, and
/// its words are shown as plain text. The video plays only when asked.
Future<void> openPostcardLink(BuildContext context, AppController controller) async {
  final card = await showPanel<Map<String, dynamic>>(context, (context) => const _PasteDialog());
  if (card == null || !context.mounted) return;
  await showPanel<void>(context, (context) => _PostcardDialog(controller: controller, card: card));
}

class _PasteDialog extends StatefulWidget {
  const _PasteDialog();

  @override
  State<_PasteDialog> createState() => _PasteDialogState();
}

class _PasteDialogState extends State<_PasteDialog> {
  final _link = TextEditingController();
  String? _error;

  @override
  void dispose() {
    _link.dispose();
    super.dispose();
  }

  Future<void> _paste() async {
    final data = await Clipboard.getData(Clipboard.kTextPlain);
    final text = data?.text?.trim();
    if (!mounted || text == null || text.isEmpty) return;
    setState(() {
      _link.text = text;
      _error = null;
    });
  }

  void _read() {
    final (card, error) = WanderController.readPostcard(_link.text);
    if (card == null) {
      setState(() => _error = error ?? tr('The postcard does not read.'));
      return;
    }
    Navigator.pop(context, card);
  }

  @override
  Widget build(BuildContext context) {
    return PanelDialog(
      title: Text(tr('Open a postcard')),
      content: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: dialogWidth(context, 480)),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            TextField(
              controller: _link,
              autofocus: true,
              maxLines: 3,
              minLines: 1,
              onSubmitted: (_) => _read(),
              decoration: InputDecoration(
                labelText: tr('Postcard link'),
                hintText: 'https://lumtub.app/postcard/#…',
                errorText: _error,
              ),
            ),
            const SizedBox(height: Space.s),
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: TextButton.icon(
                icon: Icon(AppIcons.copy, size: 16),
                label: Text(tr('Paste')),
                onPressed: () => unawaited(_paste()),
              ),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
        FilledButton(onPressed: _read, child: Text(tr('Open'))),
      ],
    );
  }
}

class _PostcardDialog extends StatelessWidget {
  const _PostcardDialog({required this.controller, required this.card});

  final AppController controller;
  final Map<String, dynamic> card;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final id = card['id'] is String ? card['id'] as String : '';
    final at = Duration(seconds: card['t'] is num ? (card['t'] as num).toInt() : 0);
    final moment = card['at'] is String ? card['at'] as String : '';
    final message = card['m'] is String ? card['m'] as String : '';
    final title = card['n'] is String ? card['n'] as String : '';
    final from = card['f'] is String ? card['f'] as String : '';
    final item = VideoItem(
      id: id,
      title: title.isEmpty ? id : title,
      channel: '',
      url: 'https://www.youtube.com/watch?v=$id',
    );
    final hidden = controller.wander?.hidden([item]).contains(id) ?? false;

    return PanelDialog(
      title: Text(tr('A postcard')),
      scrollable: true,
      content: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: dialogWidth(context, 480)),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            DecoratedBox(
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
                    if (id.isNotEmpty) ...[
                      ClipRRect(
                        borderRadius: context.thumbnailRadius,
                        child: AspectRatio(
                          aspectRatio: 16 / 9,
                          child: Stack(
                            fit: StackFit.expand,
                            children: [
                              ColoredBox(color: colors.surfaceContainerHighest),
                              Image(
                                image: CachedThumbnail(item.thumbnail, null),
                                fit: BoxFit.cover,
                                excludeFromSemantics: true,
                                errorBuilder: (_, __, ___) => Center(
                                  child: Icon(
                                    AppIcons.filmSlate,
                                    size: 32,
                                    color: colors.onSurfaceVariant,
                                  ),
                                ),
                              ),
                              if (moment.isNotEmpty)
                                PositionedDirectional(
                                  end: Space.s,
                                  bottom: Space.s,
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
                                      child: Text(
                                        moment,
                                        style: context.text.labelSmall?.copyWith(
                                          color: Colors.white,
                                          fontFeatures: const [FontFeature.tabularFigures()],
                                        ),
                                      ),
                                    ),
                                  ),
                                ),
                            ],
                          ),
                        ),
                      ),
                      const SizedBox(height: Space.l),
                    ],
                    if (message.isNotEmpty) ...[
                      SelectableText(
                        message,
                        style: context.text.bodyLarge?.copyWith(
                          fontStyle: FontStyle.italic,
                          color: colors.onSurface,
                        ),
                      ),
                      const SizedBox(height: Space.m),
                    ],
                    if (from.isNotEmpty)
                      Align(
                        alignment: AlignmentDirectional.centerEnd,
                        child: Text(
                          '— $from',
                          style: context.text.titleSmall?.copyWith(
                            color: colors.onSurfaceVariant,
                          ),
                        ),
                      ),
                    const SizedBox(height: Space.m),
                    Divider(color: colors.outlineVariant),
                    const SizedBox(height: Space.s),
                    Text(
                      tr('{0}, from {1}', [title.isEmpty ? tr('A video') : title, moment]),
                      style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                    ),
                  ],
                ),
              ),
            ),
            if (hidden) ...[
              const SizedBox(height: Space.m),
              ErrorBanner(
                tr('Your block rules or filters hide this video, so it is not played here.'),
              ),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Close'))),
        if (!hidden)
          FilledButton.icon(
            autofocus: Device.tv,
            onPressed: () {
              Navigator.pop(context);
              unawaited(controller.play(item, from: [item], at: at));
            },
            icon: Icon(AppIcons.playCircle, size: 18),
            label: Text(tr('Play from {0}', [moment])),
          ),
      ],
    );
  }
}
