import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../app_log.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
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
    final (link, error) =
        WanderController.postcard(widget.item, _moment.text, _message.text, _from.text);
    if (link == null) {
      setState(() => _error = error != null && error.startsWith('write the moment')
          ? tr('Write the moment as minutes:seconds, for example 1:23.')
          : tr('The postcard could not be made.'));
      if (error != null) logWarn('Postcard: $error');
      return;
    }
    Navigator.pop(context, link);
  }

  @override
  Widget build(BuildContext context) {
    return PanelDialog(
      title: Text(tr('Write a postcard')),
      scrollable: true,
      content: SizedBox(
        width: 440,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(widget.item.title, style: context.text.titleSmall),
            const SizedBox(height: Space.m),
            TextField(
              controller: _moment,
              decoration: InputDecoration(labelText: tr('From the moment')),
            ),
            const SizedBox(height: Space.m),
            TextField(
              controller: _message,
              minLines: 3,
              maxLines: 6,
              maxLength: 280,
              decoration: InputDecoration(labelText: tr('A few words')),
            ),
            TextField(
              controller: _from,
              maxLength: 120,
              decoration: InputDecoration(labelText: tr('Signed (optional)')),
            ),
            const SizedBox(height: Space.s),
            Text(
              tr('The words travel inside the link itself. No server keeps them, and anyone with the link can read them.'),
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
            ),
            if (_error case final error?) ...[
              const SizedBox(height: Space.m),
              Text(error, style: TextStyle(color: context.colors.error)),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
        FilledButton.icon(
          onPressed: _make,
          icon: Icon(AppIcons.link),
          label: Text(tr('Copy the link')),
        ),
      ],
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
      content: SizedBox(
        width: 440,
        child: Column(mainAxisSize: MainAxisSize.min, children: [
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
        ]),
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
    final id = card['id'] as String? ?? '';
    final at = Duration(seconds: (card['t'] as num?)?.toInt() ?? 0);
    final moment = card['at'] as String? ?? '';
    final message = card['m'] as String? ?? '';
    final title = card['n'] as String? ?? '';
    final from = card['f'] as String? ?? '';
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
      content: SizedBox(
        width: 440,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (message.isNotEmpty) ...[
              SelectableText(message, style: context.text.bodyLarge),
              const SizedBox(height: Space.m),
            ],
            if (from.isNotEmpty) Text('— $from', style: context.text.bodyMedium),
            const SizedBox(height: Space.l),
            Text(
              tr('{0}, from {1}', [title.isEmpty ? tr('A video') : title, moment]),
              style: context.text.bodySmall?.copyWith(color: context.colors.onSurfaceVariant),
            ),
            if (hidden) ...[
              const SizedBox(height: Space.m),
              Text(tr('Your block rules or filters hide this video, so it is not played here.'),
                  style: TextStyle(color: context.colors.error)),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Close'))),
        if (!hidden)
          FilledButton.icon(
            onPressed: () {
              Navigator.pop(context);
              unawaited(controller.play(item, from: [item], at: at));
            },
            icon: Icon(AppIcons.playCircle),
            label: Text(tr('Play from {0}', [moment])),
          ),
      ],
    );
  }
}
