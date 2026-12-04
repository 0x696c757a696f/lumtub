import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../l10n/l10n.dart';
import '../../learning/learning_sync.dart';
import '../../widgets/settings_tiles.dart';
import '../app_icons.dart';
import '../dialog_growth.dart';

/// A service the sync folder can live on, as the set-up page lists it.
class SyncService {
  const SyncService(this.id, this.storage,
      {this.url = '', this.hint = '', this.server = false, this.help});

  /// Saved with the sync settings, to name the service again.
  final String id;
  final SyncStorage storage;

  /// The WebDAV address, filled in for the learner; editable.
  final String url;

  /// An example address, where each account has its own.
  final String hint;

  /// Asks for the server's address only; the WebDAV path is added.
  final bool server;

  /// Where to get the password, for the learner.
  final String Function()? help;

  String get name => switch (id) {
        'jianguoyun' => tr('Jianguoyun'),
        'nas' => tr('NAS (Synology, QNAP…)'),
        'webdav' => tr('Other WebDAV'),
        'nextcloud' => 'Nextcloud',
        'koofr' => 'Koofr',
        'pcloud' => 'pCloud',
        'yandex' => 'Yandex Disk',
        'infinicloud' => 'InfiniCLOUD',
        _ => storage.label,
      };

  bool get signIn => storage != SyncStorage.webdav;

  static final all = [
    for (final s in [SyncStorage.googledrive, SyncStorage.onedrive, SyncStorage.dropbox])
      if (s.available) SyncService(s.name, s),
    SyncService('jianguoyun', SyncStorage.webdav,
        url: 'https://dav.jianguoyun.com/dav/',
        help: () => tr('For Jianguoyun, an app password made in its security settings')),
    SyncService('nextcloud', SyncStorage.webdav,
        server: true,
        hint: 'cloud.example.com',
        help: () => tr('An app password made in Nextcloud under Settings › Security')),
    SyncService('koofr', SyncStorage.webdav,
        url: 'https://app.koofr.net/dav/Koofr/',
        help: () => tr("An app password made in Koofr's preferences, under Password")),
    SyncService('pcloud', SyncStorage.webdav,
        url: 'https://webdav.pcloud.com/',
        help: () => tr('Accounts kept in the EU use https://ewebdav.pcloud.com/')),
    SyncService('yandex', SyncStorage.webdav,
        url: 'https://webdav.yandex.ru/',
        help: () => tr('An app password made in Yandex ID for Files (WebDAV)')),
    SyncService('infinicloud', SyncStorage.webdav,
        hint: 'https://xxx.teracloud.jp/dav/',
        help: () => tr('The address and app password shown in My Page › Apps Connection')),
    SyncService('nas', SyncStorage.webdav,
        hint: 'https://192.168.1.10:5006/',
        help: () => tr('Turn on WebDAV on the NAS first; http:// works only on your home network')),
    const SyncService('webdav', SyncStorage.webdav, hint: 'https://example.com/dav/'),
  ];

  static SyncService? byId(String id) => all.where((s) => s.id == id).firstOrNull;
}

/// 多设备同步: the row of Settings that keeps subscriptions, favorites,
/// playlists, settings and the learning data in step with the user's
/// other devices through storage of their own.
class LearningSyncSettings extends StatelessWidget {
  const LearningSyncSettings({super.key, required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final sync = controller.learningSync;
    if (sync == null) {
      return NormalItem(
          title: tr('Sync across devices'),
          subtitle: tr('Preparing…'),
          leading: Icon(AppIcons.arrowsClockwise));
    }
    return ListenableBuilder(
      listenable: sync,
      builder: (context, _) => NormalItem(
        title: tr('Sync across devices'),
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
          'Off. Keeps subscriptions, favorites, playlists, settings and what you learn the same on all your devices, encrypted in storage of your own; Lumtub never sees it');
    }
    final service = SyncService.byId(sync.service);
    final where = storage == SyncStorage.webdav &&
            (service == null || service.id == 'webdav' || service.id == 'nas')
        ? Uri.tryParse(sync.url)?.host ?? sync.url
        : service?.name ?? storage.label;
    if (sync.syncing) return tr('Syncing with {0}…', [where]);
    if (sync.problem case final problem?) return problem;
    final last = sync.lastSync;
    if (last == null) return tr('On, with {0}', [where]);
    final time = MaterialLocalizations.of(context).formatTimeOfDay(TimeOfDay.fromDateTime(last));
    return tr('On, with {0} · last synced {1}', [where, time]);
  }

  Future<void> _setUp(BuildContext context) async {
    final done = await showAppDialog<bool>(
        context: context, builder: (context) => SyncSetUpDialog(controller: controller));
    if ((done ?? false) && context.mounted) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(tr('Sync is on'))));
    }
  }

  Future<void> _manage(BuildContext context, LearningSync sync) async {
    final choice = await showAppDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(tr('Sync across devices')),
        content: Text(tr(
            'Subscriptions and their groups, favorites, Watch later, your playlists, settings and what you learn sync by themselves: soon after Lumtub starts, half a minute after a change, every ten minutes and when Lumtub closes. Everything is encrypted with your sync password before it leaves this device. Settings that belong to one device, such as the decoder, proxy or window, stay on it.')),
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
        final sure = await showAppDialog<bool>(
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

/// Picks the service the sync folder lives on, then signs in to it.
class SyncSetUpDialog extends StatefulWidget {
  const SyncSetUpDialog({super.key, required this.controller});
  final AppController controller;

  @override
  State<SyncSetUpDialog> createState() => _SyncSetUpDialogState();
}

class _SyncSetUpDialogState extends State<SyncSetUpDialog> {
  SyncService? _service;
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

  void _pick(SyncService? service) => setState(() {
        _service = service;
        _error = null;
        _url.text = service?.url ?? '';
      });

  /// The WebDAV address [service] uses with what was typed.
  String _address(SyncService service) {
    final typed = _url.text.trim();
    if (!service.server) return typed;
    var host = typed.replaceFirst(RegExp(r'^https?://'), '').replaceFirst(RegExp(r'/+$'), '');
    if (host.isEmpty) return '';
    final scheme = typed.startsWith('http://') ? 'http' : 'https';
    host = host.replaceFirst(RegExp(r'/remote\.php/.*$'), '');
    return '$scheme://$host/remote.php/dav/files/${Uri.encodeComponent(_user.text.trim())}/';
  }

  Future<void> _connect() async {
    final service = _service;
    if (_working || service == null) return;
    if (_password.text.length < 8) {
      setState(() => _error = tr('Use a sync password of at least 8 characters'));
      return;
    }
    setState(() {
      _working = true;
      _error = null;
    });
    try {
      await widget.controller.connectLearningSync(service.storage, _password.text,
          url: service.signIn ? '' : _address(service),
          user: _user.text,
          davPassword: _davPassword.text,
          service: service.id);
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

  Widget _list(BuildContext context) {
    final theme = Theme.of(context);
    Widget header(String text) => Padding(
          padding: const EdgeInsets.fromLTRB(4, 12, 4, 4),
          child: Text(text,
              style:
                  theme.textTheme.labelMedium?.copyWith(color: theme.colorScheme.onSurfaceVariant)),
        );
    Widget tile(SyncService s) => ListTile(
          dense: true,
          visualDensity: VisualDensity.compact,
          contentPadding: const EdgeInsets.symmetric(horizontal: 4),
          leading: Icon(s.id == 'nas' ? AppIcons.hardDrives : AppIcons.cloud),
          title: Text(s.name),
          trailing: Icon(AppIcons.caretRight, size: 16),
          onTap: () => _pick(s),
        );
    final signIn = SyncService.all.where((s) => s.signIn).toList();
    final dav = SyncService.all.where((s) => !s.signIn).toList();
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(tr(
            'Subscriptions, favorites, playlists, settings and what you learn are kept the same on all your devices, in storage of your own. Pick where.')),
        if (signIn.isNotEmpty) ...[
          header(tr('Sign in')),
          for (final s in signIn) tile(s),
        ],
        header('WebDAV'),
        for (final s in dav) tile(s),
      ],
    );
  }

  Widget _form(BuildContext context, SyncService service) {
    final help = service.help?.call();
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (service.signIn)
          Text(tr('Lumtub opens the {0} sign-in page and asks only for a folder of its own there.',
              [service.name]))
        else ...[
          TextField(
            controller: _url,
            enabled: !_working,
            keyboardType: TextInputType.url,
            decoration: InputDecoration(
                labelText: service.server ? tr('Server address') : tr('WebDAV address'),
                hintText: service.hint.isEmpty ? null : service.hint),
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
            decoration:
                InputDecoration(labelText: tr('Password'), helperText: help, helperMaxLines: 3),
          ),
        ],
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
    );
  }

  @override
  Widget build(BuildContext context) {
    final service = _service;
    return AlertDialog(
      title: Row(
        children: [
          if (service != null)
            IconButton(
              tooltip: tr('Back'),
              icon: Icon(AppIcons.arrowLeft),
              onPressed: _working ? null : () => _pick(null),
            ),
          Expanded(child: Text(service?.name ?? tr('Sync across devices'))),
        ],
      ),
      content: SizedBox(
        width: 440,
        child: SingleChildScrollView(
          child: service == null ? _list(context) : _form(context, service),
        ),
      ),
      actions: [
        TextButton(
            onPressed: _working ? null : () => Navigator.pop(context, false),
            child: Text(tr('Cancel'))),
        if (service != null)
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
