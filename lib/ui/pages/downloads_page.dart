import 'dart:async';
import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../downloads/download_manager.dart';
import '../../downloads/download_models.dart';
import '../../downloads/download_selection.dart';
import '../../l10n/l10n.dart';
import '../../models.dart';
import '../../system_env.dart';
import '../../thumbnail_cache.dart';
import '../app_icons.dart';
import '../common.dart';
import '../dialog_growth.dart';
import '../download_dialog.dart';
import '../theme.dart';

/// Asks what to download [item] as, then queues it; a live stream starts
/// recording.
Future<void> showDownloadChoice(
    BuildContext context, AppController controller, VideoItem item) async {
  // A live stream is recorded as it comes, in the best the settings allow.
  if (item.isLive) return controller.download(item, DownloadQuality.best);
  final choice = await showPanel<DownloadChoice>(
    context,
    (context) => DownloadDialog(
      title: item.title,
      loadFormats: () => controller.downloadFormats(item.id),
      loadSubtitles: () => controller.downloadSubtitleChoices(item),
      subtitleLanguages: controller.downloadSubtitleLanguages,
      defaults: controller.downloads?.defaults ?? const DownloadDefaults(),
      onCover: () => unawaited(_saveExtra(context, controller, () => controller.saveCover(item))),
      onSubtitles: () => unawaited(_chooseSubtitle(context, controller, item)),
    ),
  );
  if (choice == null || !context.mounted) return;
  if (choice.defaults != null) unawaited(controller.downloads?.setDefaults(choice.defaults!));
  controller.download(item, choice.quality, selection: choice.selection);
}

/// Runs [save] and says where the file went, with a button to show it.
Future<void> _saveExtra(
    BuildContext context, AppController controller, Future<String> Function() save) async {
  final messenger = ScaffoldMessenger.maybeOf(context);
  try {
    final path = await save();
    messenger?.showSnackBar(SnackBar(
      content: Text(tr('Saved: {0}', [path.split(Platform.pathSeparator).last])),
      // With an action Flutter keeps a snack bar until it is closed.
      persist: false,
      action: Platform.isWindows || Platform.isLinux || Platform.isMacOS
          ? SnackBarAction(
              label: tr('Open folder'),
              onPressed: () => unawaited(openInExplorer(path, select: true)))
          : null,
    ));
  } catch (e) {
    messenger?.showSnackBar(
        SnackBar(content: Text(tr('Could not save: {0}', ['$e'.replaceFirst('Bad state: ', '')]))));
  }
}

/// Picks one of [item]'s subtitles and the file type, then saves it.
Future<void> _chooseSubtitle(BuildContext context, AppController controller, VideoItem item) async {
  final messenger = ScaffoldMessenger.maybeOf(context);
  List<SubtitleOption> options;
  try {
    options = await controller.subtitleOptionsFor(item);
  } catch (e) {
    messenger?.showSnackBar(SnackBar(content: Text(tr("Couldn't read the subtitle list"))));
    return;
  }
  if (!context.mounted) return;
  if (options.isEmpty) {
    messenger?.showSnackBar(SnackBar(content: Text(tr('This video has no subtitles'))));
    return;
  }
  final picked = await showAppDialog<(SubtitleOption, bool)>(
      context: context, builder: (context) => _SubtitleSaveDialog(options: options));
  if (picked == null || !context.mounted) return;
  await _saveExtra(
      context, controller, () => controller.saveSubtitle(item, picked.$1, srt: picked.$2));
}

class _SubtitleSaveDialog extends StatefulWidget {
  const _SubtitleSaveDialog({required this.options});
  final List<SubtitleOption> options;

  @override
  State<_SubtitleSaveDialog> createState() => _SubtitleSaveDialogState();
}

class _SubtitleSaveDialogState extends State<_SubtitleSaveDialog> {
  late SubtitleOption _option = widget.options.first;
  bool _srt = true;

  @override
  Widget build(BuildContext context) => AlertDialog(
        title: Text(tr('Download subtitles')),
        content: SizedBox(
          width: dialogWidth(context, 420),
          child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Flexible(
                  child: SingleChildScrollView(
                    child: RadioGroup<SubtitleOption>(
                      groupValue: _option,
                      onChanged: (v) => setState(() => _option = v ?? _option),
                      child: Column(children: [
                        for (final o in widget.options)
                          RadioListTile<SubtitleOption>(
                            dense: true,
                            value: o,
                            title: Text(o.kind == SubtitleKind.translated
                                ? tr('{0} (YouTube translation)',
                                    [SubtitleOption.languageName(o.language, o.name)])
                                : o.label),
                          ),
                      ]),
                    ),
                  ),
                ),
                const SizedBox(height: 12),
                SegmentedButton<bool>(
                  showSelectedIcon: false,
                  segments: const [
                    ButtonSegment(value: true, label: Text('SRT')),
                    ButtonSegment(value: false, label: Text('WebVTT'))
                  ],
                  selected: {_srt},
                  onSelectionChanged: (v) => setState(() => _srt = v.first),
                ),
              ]),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          FilledButton(
              onPressed: () => Navigator.pop(context, (_option, _srt)), child: Text(tr('Save'))),
        ],
      );
}

/// Shows [path] in Windows Explorer; a file is selected in its folder.
/// Elsewhere the file manager opens the folder.
Future<void> openInExplorer(String path, {bool select = false}) async {
  // Finder shows the file selected in its folder with open -R.
  if (Platform.isMacOS && select) {
    await Process.start('open', ['-R', path], mode: ProcessStartMode.detached);
    return;
  }
  if (!Platform.isWindows) return openWithDesktop(select ? File(path).parent.path : path);
  await Process.start(_explorer(), [select ? '/select,$path' : path]);
}

/// explorer.exe by its full path under %SystemRoot%, so a program of the
/// same name in the working folder or on PATH is never started instead.
String _explorer() {
  final root = Platform.environment['SystemRoot'] ?? '';
  final windows =
      RegExp(r'^[A-Za-z]:\\[^<>:"/|?*\x00-\x1f]*$').hasMatch(root) && !root.contains('..')
          ? root
          : r'C:\Windows';
  return '${windows.endsWith(r'\') ? windows.substring(0, windows.length - 1) : windows}\\explorer.exe';
}

/// 下载: queued, running, finished and failed downloads.
class DownloadsPage extends StatelessWidget {
  const DownloadsPage({super.key, required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final manager = controller.downloads;
    if (manager == null) return const SizedBox.shrink();
    // Progress ticks reach only this page, not the whole app.
    return ListenableBuilder(
        listenable: Listenable.merge([manager, manager.progress]),
        builder: (context, _) => _page(context, manager));
  }

  Widget _page(BuildContext context, DownloadManager manager) {
    final tasks = manager.tasks;
    return CustomScrollView(slivers: [
      SliverToBoxAdapter(
        child: PageHeader(
          tr('Downloads'),
          subtitle: tr('{0} videos · up to {1} at a time', [tasks.length, manager.maxConcurrent]),
          trailing: Wrap(spacing: 8, children: [
            // iOS has no folder picker; downloads stay in the app's folder.
            if (!manager.fixedDirectory)
              OutlinedButton.icon(
                onPressed: () => _changeDirectory(context, manager),
                icon: Icon(AppIcons.folderOpen),
                label: Text(tr('Change location')),
              ),
            // Android has no file manager to hand the folder to.
            if (!Platform.isAndroid && !Platform.isIOS)
              FilledButton.tonalIcon(
                onPressed: () => unawaited(openInExplorer(manager.directory)),
                icon: Icon(AppIcons.arrowSquareOut),
                label: Text(tr('Open folder')),
              ),
          ]),
        ),
      ),
      SliverToBoxAdapter(
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: AppStyle.pagePadding),
          child: Text(tr('Saved in: {0}', [manager.directory]), style: context.text.bodySmall),
        ),
      ),
      if (tasks.isEmpty)
        SliverFillRemaining(
          hasScrollBody: false,
          child: StatusView(
            icon: AppIcons.arrowCircleDown,
            title: tr('No downloads yet'),
            message: tr(
                'Choose "Download" in a video\'s menu or on its watch page. The video is saved on this computer and plays offline afterwards.'),
          ),
        )
      else
        SliverList.builder(
          itemCount: tasks.length,
          itemBuilder: (context, i) =>
              _DownloadTile(controller: controller, manager: manager, task: tasks[i]),
        ),
      const SliverToBoxAdapter(child: SizedBox(height: AppStyle.pagePadding)),
    ]);
  }

  Future<void> _changeDirectory(BuildContext context, DownloadManager manager) async {
    final selected = await getDirectoryPath(initialDirectory: manager.directory);
    if (selected != null) await manager.setDirectory(selected);
  }
}

/// "1.2 MB/s", or empty when yt-dlp gave no speed.
String formatSpeed(double? bytesPerSecond) =>
    bytesPerSecond == null ? '' : '${formatBytes(bytesPerSecond.round())}/s';

/// "1:05" for [seconds], or empty when unknown.
String formatEta(int? seconds) =>
    seconds == null ? '' : formatPlaybackTime(Duration(seconds: seconds));

class _DownloadTile extends StatelessWidget {
  const _DownloadTile({required this.controller, required this.manager, required this.task});
  final AppController controller;
  final DownloadManager manager;
  final DownloadTask task;

  String _status([int? size]) {
    switch (task.status) {
      case DownloadStatus.queued:
        return tr('Waiting');
      case DownloadStatus.downloading when task.item.isLive:
        if (task.finishing) return tr('Saving the recording…');
        return [tr('Recording'), formatBytes(task.downloaded), formatSpeed(task.speed)]
            .where((s) => s.isNotEmpty)
            .join(' · ');
      case DownloadStatus.downloading:
        final parts = [
          if (task.fraction != null) '${(task.fraction! * 100).toStringAsFixed(1)}%',
          if (task.total != null) '${formatBytes(task.downloaded)} / ${formatBytes(task.total!)}',
          formatSpeed(task.speed),
          if (task.eta != null) tr('{0} left', [formatEta(task.eta)]),
        ].where((s) => s.isNotEmpty);
        return parts.isEmpty ? tr('Downloading…') : parts.join(' · ');
      case DownloadStatus.paused:
        return tr('Paused');
      case DownloadStatus.done:
        return '${tr('Completed')} · ${task.qualityLabel}${size == null ? '' : ' · ${formatBytes(size)}'}';
      case DownloadStatus.failed:
        return tr('Download failed: {0}', [task.error ?? '']);
      case DownloadStatus.cancelled:
        return tr('Canceled');
    }
  }

  // The list rebuilds twice a second while a download runs; a finished
  // file is measured once, off the UI thread, missing files included.
  static final _sizes = <String, Future<int?>>{};
  static final _knownSizes = <String, int?>{};

  static Future<int?> _sizeOf(String path) {
    if (_sizes.length > 500) {
      _sizes.clear();
      _knownSizes.clear();
    }
    return _sizes[path] ??= () async {
      int? size;
      try {
        size = await File(path).length();
      } catch (_) {}
      return _knownSizes[path] = size;
    }();
  }

  static void _forget(String? path) {
    unawaited(_sizes.remove(path));
    _knownSizes.remove(path);
  }

  Widget _statusText(TextStyle style) {
    final path = task.filePath;
    if (task.status != DownloadStatus.done || path == null) {
      return Text(_status(), maxLines: 2, overflow: TextOverflow.ellipsis, style: style);
    }
    return FutureBuilder<int?>(
      future: _sizeOf(path),
      initialData: _knownSizes[path],
      builder: (context, size) =>
          Text(_status(size.data), maxLines: 2, overflow: TextOverflow.ellipsis, style: style),
    );
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final item = task.item;
    final failed = task.status == DownloadStatus.failed;
    final running = task.status == DownloadStatus.downloading;
    IconButton button(IconData icon, String tooltip, VoidCallback onPressed) =>
        IconButton(tooltip: tooltip, icon: Icon(icon), onPressed: onPressed);
    return ListTile(
      contentPadding: const EdgeInsets.symmetric(horizontal: AppStyle.pagePadding, vertical: 4),
      leading: ClipRRect(
        borderRadius: BorderRadius.circular(6),
        child: SizedBox(
          width: 96,
          height: 54,
          child: Image(
            color: context.pictureWarmth,
            colorBlendMode: BlendMode.multiply,
            image: ResizeImage.resizeIfNeeded((96 * MediaQuery.devicePixelRatioOf(context)).ceil(),
                null, CachedThumbnail(item.thumbnail, null)),
            fit: BoxFit.cover,
            errorBuilder: (_, __, ___) => ColoredBox(color: colors.surfaceContainerHighest),
          ),
        ),
      ),
      title: Text(item.title, maxLines: 2, overflow: TextOverflow.ellipsis),
      subtitle: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        _statusText(TextStyle(color: failed ? colors.error : null)),
        if (running || task.status == DownloadStatus.paused)
          Padding(
              padding: const EdgeInsets.only(top: 4),
              child: LinearProgressIndicator(value: task.fraction, minHeight: 3)),
      ]),
      onTap: task.status == DownloadStatus.done ? () => controller.play(item) : null,
      trailing: _actions(
          context,
          [
            if (task.active && task.item.isLive && !task.finishing)
              (AppIcons.stop, tr('Stop recording and save'), () => manager.pause(task.id)),
            if (task.active && !task.item.isLive)
              (AppIcons.pauseFill, tr('Pause'), () => manager.pause(task.id)),
            if (task.status == DownloadStatus.paused && !task.item.isLive)
              (AppIcons.playFill, tr('Resume'), () => manager.resume(task.id)),
            if ((task.active || task.status == DownloadStatus.paused) && !task.finishing)
              (AppIcons.x, tr('Cancel'), () => manager.cancel(task.id)),
            if (failed || task.status == DownloadStatus.cancelled)
              (AppIcons.arrowsClockwise, tr('Retry'), () => manager.retry(task.id)),
            if (task.status == DownloadStatus.done &&
                task.filePath != null &&
                !Platform.isAndroid &&
                !Platform.isIOS)
              (
                AppIcons.folderOpen,
                tr('Show in folder'),
                () => unawaited(openInExplorer(task.filePath!, select: true))
              ),
            if (!task.active) (AppIcons.trash, tr('Delete'), () => _confirmDelete(context)),
          ],
          button),
    );
  }

  /// The task's buttons; on a phone all but the first go in a menu, so
  /// the title keeps room to be read.
  Widget _actions(BuildContext context, List<(IconData, String, VoidCallback)> actions,
      IconButton Function(IconData, String, VoidCallback) button) {
    if (actions.length <= 2 || MediaQuery.sizeOf(context).width >= 600) {
      return Row(mainAxisSize: MainAxisSize.min, children: [
        for (final (icon, tooltip, onPressed) in actions) button(icon, tooltip, onPressed)
      ]);
    }
    final (icon, tooltip, onPressed) = actions.first;
    return Row(mainAxisSize: MainAxisSize.min, children: [
      button(icon, tooltip, onPressed),
      PopupMenuButton<VoidCallback>(
        icon: Icon(AppIcons.dotsThreeVertical),
        onSelected: (action) => action(),
        itemBuilder: (_) => [
          for (final (icon, label, onPressed) in actions.skip(1))
            PopupMenuItem(
                value: onPressed,
                child:
                    Row(children: [Icon(icon, size: 20), const SizedBox(width: 12), Text(label)])),
        ],
      ),
    ]);
  }

  Future<void> _confirmDelete(BuildContext context) async {
    // A task nothing was saved for yet goes at once; one with part of a
    // file is asked about, as a mis-tap could lose hours of downloading.
    if (task.status != DownloadStatus.done && task.downloaded <= 0) {
      return unawaited(manager.remove(task.id, deleteFiles: true));
    }
    final choice = await showAppDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(tr('Delete this download?')),
        content: Text(tr('Remove it from the list only, or also delete the video file on disk.')),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          TextButton(
              onPressed: () => Navigator.pop(context, false),
              child: Text(tr('Remove from list only'))),
          FilledButton(
              onPressed: () => Navigator.pop(context, true),
              child: Text(tr('Delete the files too'))),
        ],
      ),
    );
    if (choice == null) return;
    _forget(task.filePath);
    await manager.remove(task.id, deleteFiles: choice);
  }
}
