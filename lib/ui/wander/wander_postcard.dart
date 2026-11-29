import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
import '../../wander/wander_controller.dart';
import '../app_icons.dart';
import '../common.dart';
import '../theme.dart';

/// A moment as `m:ss` or `h:mm:ss`.
String postcardMoment(Duration at) {
  final h = at.inHours;
  final m = at.inMinutes % 60;
  final s = (at.inSeconds % 60).toString().padLeft(2, '0');
  return h > 0 ? '$h:${m.toString().padLeft(2, '0')}:$s' : '$m:$s';
}

/// Writes a postcard for [item] at [at] (W-F13): a few words and a moment,
/// carried whole in the link that is copied. Nothing is sent anywhere.
Future<void> writePostcard(BuildContext context, VideoItem item, Duration at) async {
  final link = await showPanel<String>(
      context, (context) => _WriteDialog(item: item, at: at));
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
    _moment.text = postcardMoment(widget.at);
  }

  @override
  void dispose() {
    _message.dispose();
    _from.dispose();
    _moment.dispose();
    super.dispose();
  }

  /// `1:23`, `1:02:03` or seconds; null when it does not read.
  static Duration? _readMoment(String text) {
    final parts = text.trim().split(':');
    if (parts.isEmpty || parts.length > 3) return null;
    var seconds = 0;
    for (final part in parts) {
      final n = int.tryParse(part);
      if (n == null || n < 0) return null;
      seconds = seconds * 60 + n;
    }
    return Duration(seconds: seconds);
  }

  void _make() {
    final at = _readMoment(_moment.text);
    if (at == null) {
      setState(() => _error = tr('Write the moment as minutes:seconds, for example 1:23.'));
      return;
    }
    final (link, error) =
        WanderController.postcard(widget.item, at, _message.text, _from.text);
    if (link == null) {
      setState(() => _error = error ?? tr('The postcard could not be made.'));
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
          icon: const Icon(AppIcons.link),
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
            if (from.isNotEmpty)
              Text('— $from', style: context.text.bodyMedium),
            const SizedBox(height: Space.l),
            Text(
              tr('{0}, from {1}', [title.isEmpty ? tr('A video') : title, postcardMoment(at)]),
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
              controller.play(item, from: [item], at: at);
            },
            icon: const Icon(AppIcons.playCircle),
            label: Text(tr('Play from {0}', [postcardMoment(at)])),
          ),
      ],
    );
  }
}
