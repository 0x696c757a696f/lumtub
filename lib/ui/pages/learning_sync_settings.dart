import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../l10n/l10n.dart';
import '../../learning/learning_sync.dart';
import '../../widgets/settings_tiles.dart';
import '../app_icons.dart';

/// 同步学习数据: the row of Settings that keeps the learning data in step
/// with the learner's other devices through a folder of their own.
class LearningSyncSettings extends StatelessWidget {
  const LearningSyncSettings({super.key, required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final sync = controller.learningSync;
    if (sync == null) {
      return NormalItem(
          title: tr('Sync learning data'),
          subtitle: tr('Preparing…'),
          leading: Icon(AppIcons.arrowsClockwise));
    }
    return ListenableBuilder(
      listenable: sync,
      builder: (context, _) => NormalItem(
        title: tr('Sync learning data'),
        subtitle: _status(context, sync),
        leading: Icon(AppIcons.arrowsClockwise),
        onTap: () => unawaited(sync.on ? _manage(context, sync) : _setUp(context)),
      ),
    );
  }

  String _status(BuildContext context, LearningSync sync) {
    final storage = sync.storage;
    if (storage == null) {
      return tr(
          'Off. Keeps your vocabulary book, reviews and known words the same on all your devices, encrypted in storage of your own (WebDAV such as Jianguoyun or Nextcloud, OneDrive, Dropbox); Lumtub never sees it');
    }
    final where =
        storage == SyncStorage.webdav ? Uri.tryParse(sync.url)?.host ?? sync.url : storage.label;
    if (sync.syncing) return tr('Syncing with {0}…', [where]);
    if (sync.problem case final problem?) return problem;
    final last = sync.lastSync;
    if (last == null) return tr('On, with {0}', [where]);
    final time = MaterialLocalizations.of(context).formatTimeOfDay(TimeOfDay.fromDateTime(last));
    return tr('On, with {0} · last synced {1}', [where, time]);
  }

  Future<void> _setUp(BuildContext context) async {
    final done = await showDialog<bool>(
        context: context, builder: (context) => _SetUpDialog(controller: controller));
    if ((done ?? false) && context.mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(tr('Learning data sync is on'))));
    }
  }

  Future<void> _manage(BuildContext context, LearningSync sync) async {
    final choice = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(tr('Sync learning data')),
        content: Text(tr(
            'Your learning data syncs by itself: soon after Lumtub starts, half a minute after a change, every ten minutes and when Lumtub closes. Everything is encrypted with your sync password before it leaves this device.')),
        actions: [
          TextButton(
              onPressed: () => Navigator.pop(context, 'everywhere'),
              child: Text(tr('Delete the synced copy'))),
          TextButton(
              onPressed: () => Navigator.pop(context, 'here'),
              child: Text(tr('Stop on this device'))),
          FilledButton(onPressed: () => Navigator.pop(context, 'now'), child: Text(tr('Sync now'))),
        ],
      ),
    );
    switch (choice) {
      case 'now':
        await sync.syncNow();
      case 'here':
        await sync.disconnect();
      case 'everywhere':
        if (!context.mounted) return;
        final sure = await showDialog<bool>(
          context: context,
          builder: (context) => AlertDialog(
            title: Text(tr('Delete the synced copy?')),
            content: Text(tr(
                'The encrypted copy in your storage is deleted and sync stops on every device. What each device has stays on it.')),
            actions: [
              TextButton(onPressed: () => Navigator.pop(context, false), child: Text(tr('Cancel'))),
              FilledButton(
                  onPressed: () => Navigator.pop(context, true), child: Text(tr('Delete'))),
            ],
          ),
        );
        if (!(sure ?? false)) return;
        try {
          await sync.disconnect(everywhere: true);
        } catch (e) {
          if (context.mounted) {
            ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('$e')));
          }
        }
    }
  }
}

class _SetUpDialog extends StatefulWidget {
  const _SetUpDialog({required this.controller});
  final AppController controller;

  @override
  State<_SetUpDialog> createState() => _SetUpDialogState();
}

class _SetUpDialogState extends State<_SetUpDialog> {
  final _storages = [
    for (final s in SyncStorage.values)
      if (s.available) s
  ];
  SyncStorage _storage = SyncStorage.webdav;
  final _url = TextEditingController();
  final _user = TextEditingController();
  final _davPassword = TextEditingController();
  final _password = TextEditingController();
  bool _working = false;
  String? _error;

  @override
  void dispose() {
    for (final c in [_url, _user, _davPassword, _password]) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _connect() async {
    if (_working) return;
    if (_password.text.length < 8) {
      setState(() => _error = tr('Use a sync password of at least 8 characters'));
      return;
    }
    setState(() {
      _working = true;
      _error = null;
    });
    try {
      await widget.controller.connectLearningSync(_storage, _password.text,
          url: _url.text, user: _user.text, davPassword: _davPassword.text);
      if (mounted) Navigator.pop(context, true);
    } catch (e) {
      if (mounted) {
        setState(() {
          _working = false;
          _error = e is StateError ? e.message : '$e';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final dav = _storage == SyncStorage.webdav;
    return AlertDialog(
      title: Text(tr('Sync learning data')),
      content: SizedBox(
        width: 440,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // A storage whose app id this build lacks is left out rather
              // than shown greyed, and with WebDAV alone there is no choice.
              if (_storages.length > 1) ...[
                SizedBox(
                  width: double.infinity,
                  child: SegmentedButton<SyncStorage>(
                    showSelectedIcon: false,
                    segments: [
                      for (final s in _storages)
                        ButtonSegment(value: s, label: Text(s.label, maxLines: 1, softWrap: false)),
                    ],
                    selected: {_storage},
                    onSelectionChanged: _working ? null : (v) => setState(() => _storage = v.first),
                  ),
                ),
                const SizedBox(height: 12),
              ],
              if (dav) ...[
                TextField(
                  controller: _url,
                  enabled: !_working,
                  keyboardType: TextInputType.url,
                  decoration: InputDecoration(
                      labelText: tr('WebDAV address'), hintText: 'https://dav.jianguoyun.com/dav/'),
                ),
                TextField(
                  controller: _user,
                  enabled: !_working,
                  decoration: InputDecoration(labelText: tr('User name')),
                ),
                TextField(
                  controller: _davPassword,
                  enabled: !_working,
                  obscureText: true,
                  decoration: InputDecoration(
                      labelText: tr('Password'),
                      helperText:
                          tr('For Jianguoyun, an app password made in its security settings')),
                ),
              ] else
                Text(tr(
                    'Lumtub opens the {0} sign-in page and asks only for a folder of its own there.',
                    [_storage.label])),
              const SizedBox(height: 12),
              TextField(
                controller: _password,
                enabled: !_working,
                obscureText: true,
                decoration: InputDecoration(
                  labelText: tr('Sync password'),
                  helperText: tr(
                      'Use the same one on all your devices. It encrypts your data before it leaves this device; if it is forgotten, nobody can open the synced copy, Lumtub included.'),
                  helperMaxLines: 4,
                  errorText: _error,
                  errorMaxLines: 3,
                ),
                onSubmitted: (_) => unawaited(_connect()),
              ),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
            onPressed: _working ? null : () => Navigator.pop(context, false),
            child: Text(tr('Cancel'))),
        FilledButton(
          onPressed: _working ? null : () => unawaited(_connect()),
          child: _working
              ? const SizedBox(
                  width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2))
              : Text(tr('Turn on sync')),
        ),
      ],
    );
  }
}
