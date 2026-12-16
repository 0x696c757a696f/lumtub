import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../cast/airplay.dart';
import '../cast/airplay_audio.dart';
import '../cast/cast_device.dart';
import '../cast/cast_discovery.dart';
import '../l10n/l10n.dart';
import 'app_icons.dart';
import 'common.dart';
import 'dialog_growth.dart';
import 'theme.dart';

/// Lists the TVs and Chromecasts on the network and casts the playing video
/// to the one picked.
///
/// [search] finds the devices; tests give their own.
Future<void> showCastDialog(BuildContext context, AppController controller,
        {Stream<CastDevice> Function()? search}) =>
    showPanel<void>(
        context,
        (_) => _CastDialog(
            controller: controller, messenger: ScaffoldMessenger.of(context), search: search));

/// Pauses the local player, hands the video to [device] at the current
/// position and tells what went wrong in a short message. An AirPlay
/// receiver that wants its PIN is paired first, in a dialog on [navigator];
/// an AirPlay 2 speaker is sent the sound by lumtub_core, alone or, as
/// [AirPlaySpeakers], with others.
Future<void> castTo(AppController controller, CastDevice device, ScaffoldMessengerState messenger,
    {NavigatorState? navigator}) async {
  final player = controller.player;
  if (player == null) return;
  if (device is AirPlayDevice && device.audioOnly && device.streamsAudio) {
    device = AirPlaySpeakers([device], pairings: controller.airPlayPairings);
  }
  final receivers = switch (device) {
    AirPlayDevice d => [d],
    AirPlaySpeakers g => g.speakers,
    _ => const <AirPlayDevice>[],
  };
  for (final receiver in receivers) {
    if (receiver.needsPin && await controller.airPlayPairings.of(receiver.id) == null) {
      if (navigator == null || !await _pairAirPlay(receiver, navigator, messenger)) return;
    }
  }
  messenger.showSnackBar(SnackBar(content: Text(tr('Casting to {0}…', [device.name]))));
  final wasPlaying = player.state.playing;
  try {
    final media = await controller.castMedia(player.state.position, device);
    await player.pause();
    try {
      await controller.cast.start(device, media, videoId: controller.playing?.id);
    } on AirPlayPinNeeded catch (e) {
      messenger.hideCurrentSnackBar();
      final receiver = e.device ?? (device is AirPlayDevice ? device : null);
      if (receiver == null ||
          navigator == null ||
          !await _pairAirPlay(receiver, navigator, messenger)) {
        if (wasPlaying) unawaited(player.play());
        return;
      }
      await controller.cast.start(device, media, videoId: controller.playing?.id);
    }
    messenger.hideCurrentSnackBar();
    if (device is AirPlaySpeakers) {
      for (final MapEntry(:key, :value) in device.failed.entries) {
        messenger
            .showSnackBar(SnackBar(content: Text(tr('{0} could not play: {1}', [key, value]))));
      }
    }
  } on CastException catch (e) {
    if (wasPlaying) unawaited(player.play());
    messenger
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(tr('Cannot cast: {0}', [e.message]))));
  }
}

/// Has [device] show a PIN and pairs with the one typed in; false when the
/// user gave up or the device would not pair.
Future<bool> _pairAirPlay(
    AirPlayDevice device, NavigatorState navigator, ScaffoldMessengerState messenger) async {
  void fail(CastException e) => messenger
    ..hideCurrentSnackBar()
    ..showSnackBar(SnackBar(content: Text(tr('Pairing failed: {0}', [e.message]))));
  int pairing;
  try {
    pairing = await device.startPairing();
  } on CastException catch (e) {
    fail(e);
    return false;
  }
  while (true) {
    if (!navigator.mounted) return false;
    final pin = await showAppDialog<String>(
        context: navigator.context, builder: (_) => _PinDialog(name: device.name));
    if (pin == null) return false;
    try {
      await device.finishPairing(pairing, pin);
      return true;
    } on CastException catch (e) {
      fail(e);
      // The PIN is used up either way; the TV shows a new one.
      try {
        pairing = await device.startPairing();
      } on CastException catch (e) {
        fail(e);
        return false;
      }
    }
  }
}

class _PinDialog extends StatefulWidget {
  const _PinDialog({required this.name});
  final String name;

  @override
  State<_PinDialog> createState() => _PinDialogState();
}

class _PinDialogState extends State<_PinDialog> {
  final _pin = TextEditingController();

  @override
  void dispose() {
    _pin.dispose();
    super.dispose();
  }

  void _done() {
    if (_pin.text.trim().isNotEmpty) Navigator.of(context).pop(_pin.text.trim());
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
        title: Text(tr('Pair with {0}', [widget.name])),
        content: SizedBox(
          width: 320,
          child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(tr('Enter the PIN shown on the TV.'),
                    style: TextStyle(color: context.colors.onSurfaceVariant, height: 1.5)),
                const SizedBox(height: 12),
                TextField(
                  controller: _pin,
                  autofocus: true,
                  keyboardType: TextInputType.number,
                  maxLength: 8,
                  style: const TextStyle(fontSize: 24, letterSpacing: 8),
                  decoration: const InputDecoration(counterText: ''),
                  onSubmitted: (_) => _done(),
                ),
              ]),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.of(context).pop(), child: Text(tr('Cancel'))),
          FilledButton(onPressed: _done, child: Text(tr('Pair'))),
        ],
      );
}

/// Ends casting; the local player waits where the device stopped.
Future<void> stopCasting(AppController controller) async {
  final at = await controller.cast.stop();
  if (at != null) await controller.player?.seek(at);
}

class _CastDialog extends StatefulWidget {
  const _CastDialog({required this.controller, required this.messenger, this.search});
  final AppController controller;
  final ScaffoldMessengerState messenger;
  final Stream<CastDevice> Function()? search;

  @override
  State<_CastDialog> createState() => _CastDialogState();
}

class _CastDialogState extends State<_CastDialog> {
  final _devices = <CastDevice>[];

  /// The AirPlay speakers ticked to play together, by id.
  final _chosen = <String, AirPlayDevice>{};
  StreamSubscription<CastDevice>? _search;
  var _searching = false;

  @override
  void initState() {
    super.initState();
    _startSearch();
  }

  @override
  void dispose() {
    unawaited(_search?.cancel());
    super.dispose();
  }

  void _startSearch() {
    unawaited(_search?.cancel());
    setState(() {
      _devices.clear();
      _chosen.clear();
      _searching = true;
    });
    final found =
        widget.search?.call() ?? discoverCastDevices(pairings: widget.controller.airPlayPairings);
    _search = found.listen(
      (device) {
        if (mounted) setState(() => _devices.add(device));
      },
      onDone: () {
        if (mounted) setState(() => _searching = false);
      },
    );
  }

  static String? _formatName(String? format) => switch (format) {
        'ts' => 'MPEG-TS',
        'hls' => 'HLS',
        'mp4' => 'MP4',
        'mkv' => 'MKV',
        _ => null,
      };

  Future<void> _setFormat(CastDevice device, String format) async {
    final prefs = widget.controller.preferences;
    final formats = {...prefs.castFormats}..remove(device.id);
    if (format.isNotEmpty) formats[device.id] = format;
    await widget.controller.savePreferences(prefs.copyWith(castFormats: formats));
    if (mounted) setState(() {});
  }

  void _pick(CastDevice device) {
    final navigator = Navigator.of(context)..pop();
    unawaited(castTo(widget.controller, device, widget.messenger, navigator: navigator));
  }

  @override
  Widget build(BuildContext context) {
    final cast = widget.controller.cast;
    return PanelDialog(
      title: Text(tr('Cast')),
      content: SizedBox(
        width: 380,
        child: ListenableBuilder(
          listenable: cast,
          builder: (context, _) => Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (cast.device case final current?)
                  ListTile(
                    leading: Icon(AppIcons.airplay),
                    title: Text(tr('Casting to {0}', [current.name])),
                    trailing: TextButton(
                      onPressed: () {
                        Navigator.of(context).pop();
                        unawaited(stopCasting(widget.controller));
                      },
                      child: Text(tr('Stop casting')),
                    ),
                  ),
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(tr('Cast quality')),
                  subtitle: Text(switch (widget.controller.preferences.castMaxHeight) {
                    > 1080 => tr(
                        'Above 1080p the picture is VP9 or AV1 at up to 60 fps, which needs a newer TV or Chromecast'),
                    < 1080 => tr('720p H.264, for a slow network or an older TV'),
                    _ => tr('1080p H.264, which nearly every TV plays'),
                  }),
                  trailing: DropdownButton<int>(
                    value: widget.controller.preferences.castMaxHeight,
                    underline: const SizedBox.shrink(),
                    items: [
                      const DropdownMenuItem(value: 720, child: Text('720p')),
                      DropdownMenuItem(value: 1080, child: Text(tr('Auto (1080p)'))),
                      const DropdownMenuItem(value: 1440, child: Text('2K (1440p)')),
                      const DropdownMenuItem(value: 2160, child: Text('4K (2160p)')),
                      const DropdownMenuItem(value: 4320, child: Text('8K (4320p)')),
                    ],
                    onChanged: (height) async {
                      if (height == null) return;
                      await widget.controller.savePreferences(
                          widget.controller.preferences.copyWith(castMaxHeight: height));
                      if (mounted) setState(() {});
                    },
                  ),
                ),
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(tr('Audio only')),
                  subtitle: Text(tr('Send only the sound, without the picture')),
                  value: widget.controller.preferences.castAudioOnly,
                  onChanged: (on) async {
                    await widget.controller
                        .savePreferences(widget.controller.preferences.copyWith(castAudioOnly: on));
                    if (mounted) setState(() {});
                  },
                ),
                if (_searching) ...[
                  const LinearProgressIndicator(),
                  Padding(
                      padding: const EdgeInsets.symmetric(vertical: 8),
                      child: Text(tr('Searching for devices…'),
                          style: TextStyle(color: context.colors.onSurfaceVariant))),
                ] else if (_devices.isEmpty)
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 8),
                    child: Text(
                        Platform.isWindows
                            ? tr(
                                'No devices found. Make sure the TV and this computer are on the same network, casting (DLNA or Chromecast) is turned on, and this app is allowed through the Windows firewall.')
                            : tr(
                                'No devices found. Make sure the TV and this computer are on the same network, casting (DLNA or Chromecast) is on on the TV, and Lumtub may use the local network.'),
                        style: TextStyle(color: context.colors.onSurfaceVariant, height: 1.5)),
                  ),
                Flexible(
                  child: ListView(shrinkWrap: true, children: [
                    for (final device in _devices)
                      ListTile(
                        leading: Icon(switch (device.protocol) {
                          CastProtocol.chromecast => AppIcons.screencast,
                          CastProtocol.airplay => AppIcons.airplay,
                          CastProtocol.dlna => AppIcons.television,
                        }),
                        title: Text(device.name, maxLines: 1, overflow: TextOverflow.ellipsis),
                        subtitle: Text([
                          const {
                            CastProtocol.chromecast: 'Chromecast',
                            CastProtocol.airplay: 'AirPlay',
                            CastProtocol.dlna: 'DLNA'
                          }[device.protocol]!,
                          if (device.audioOnly) tr('Audio only'),
                          if (_formatName(widget.controller.preferences.castFormats[device.id])
                              case final format?)
                            format
                        ].join(' · ')),
                        onTap: () => _pick(device),
                        // Speakers are ticked to play together; the format
                        // of a picture means nothing to them.
                        trailing: device is AirPlayDevice && device.audioOnly && device.streamsAudio
                            ? Checkbox(
                                value: _chosen.containsKey(device.id),
                                semanticLabel: device.name,
                                onChanged: (on) => setState(() => (on ?? false)
                                    ? _chosen[device.id] = device
                                    : _chosen.remove(device.id)))
                            : PopupMenuButton<String>(
                                tooltip: tr('Cast format'),
                                icon: Icon(AppIcons.dotsThreeVertical),
                                onSelected: (format) => _setFormat(device, format),
                                itemBuilder: (context) => [
                                  for (final format in const ['', 'ts', 'hls', 'mp4', 'mkv'])
                                    CheckedPopupMenuItem(
                                        value: format,
                                        checked:
                                            (widget.controller.preferences.castFormats[device.id] ??
                                                    '') ==
                                                format,
                                        child: Text(_formatName(format) ?? tr('Auto'))),
                                ],
                              ),
                      ),
                  ]),
                ),
              ]),
        ),
      ),
      actions: [
        if (_chosen.length > 1)
          FilledButton(
            onPressed: () => _pick(
                AirPlaySpeakers([..._chosen.values], pairings: widget.controller.airPlayPairings)),
            child: Text(tr('Play on {0} speakers', ['${_chosen.length}'])),
          ),
        TextButton(onPressed: _searching ? null : _startSearch, child: Text(tr('Refresh'))),
        TextButton(onPressed: () => Navigator.of(context).pop(), child: Text(tr('Close'))),
      ],
    );
  }
}

/// The small bar shown while casting: device, title, play or pause, a seek
/// slider and 停止投屏. Empty when nothing is cast.
class CastBar extends StatefulWidget {
  const CastBar({super.key, required this.controller});
  final AppController controller;

  @override
  State<CastBar> createState() => _CastBarState();
}

class _CastBarState extends State<CastBar> {
  /// The slider value while it is dragged, in seconds.
  double? _drag;

  @override
  Widget build(BuildContext context) {
    final cast = widget.controller.cast;
    return ListenableBuilder(
      listenable: cast,
      builder: (context, _) {
        final device = cast.device;
        if (device == null) return const SizedBox.shrink();
        final status = cast.status;
        final duration = status?.duration ?? Duration.zero;
        final max = duration.inMilliseconds / 1000;
        final seconds = (_drag ?? (status?.position.inMilliseconds ?? 0) / 1000)
            .clamp(0.0, max > 0 ? max : 1.0);
        final playing = status?.state == CastState.playing;
        final colors = context.colors;
        return Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Material(
            color: colors.secondaryContainer,
            borderRadius: AppStyle.cardRadius,
            child: Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(12, 8, 4, 8),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [
                  Icon(AppIcons.airplay, size: 20, color: colors.onSecondaryContainer),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(tr('Casting to {0}', [device.name]),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style:
                            context.text.titleSmall?.copyWith(color: colors.onSecondaryContainer)),
                  ),
                  if (device case final AirPlaySpeakers speakers)
                    IconButton(
                      tooltip: tr('Volume'),
                      icon: Icon(AppIcons.speakerHigh),
                      onPressed: () => unawaited(showAppDialog<void>(
                          context: context, builder: (_) => _SpeakerVolumes(speakers: speakers))),
                    ),
                  IconButton(
                    tooltip: playing ? tr('Pause') : tr('Play'),
                    icon: Icon(playing ? AppIcons.pauseFill : AppIcons.playFill),
                    onPressed: () => unawaited(cast.togglePlay()),
                  ),
                  TextButton.icon(
                      onPressed: () => unawaited(stopCasting(widget.controller)),
                      icon: Icon(AppIcons.screencast, size: 18),
                      label: Text(tr('Stop casting'))),
                ]),
                Row(children: [
                  Text(formatPlaybackTime(Duration(milliseconds: (seconds * 1000).round())),
                      style: context.text.labelMedium),
                  Expanded(
                    child: Slider(
                      value: seconds,
                      max: max > 0 ? max : 1.0,
                      onChanged: max > 0 ? (v) => setState(() => _drag = v) : null,
                      onChangeEnd: (v) {
                        setState(() => _drag = null);
                        unawaited(cast.seek(Duration(milliseconds: (v * 1000).round())));
                      },
                    ),
                  ),
                  Text(formatPlaybackTime(duration), style: context.text.labelMedium),
                ]),
                if (cast.error case final error?)
                  Text(tr('Cannot cast: {0}', [error]),
                      style: TextStyle(color: colors.error, fontSize: 12)),
              ]),
            ),
          ),
        );
      },
    );
  }
}

/// The volume of every speaker playing together, and of all at once.
class _SpeakerVolumes extends StatefulWidget {
  const _SpeakerVolumes({required this.speakers});
  final AirPlaySpeakers speakers;

  @override
  State<_SpeakerVolumes> createState() => _SpeakerVolumesState();
}

class _SpeakerVolumesState extends State<_SpeakerVolumes> {
  Widget _slider(String label, double value, void Function(double) changed, String? speaker) =>
      Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(label, maxLines: 1, overflow: TextOverflow.ellipsis),
        Slider(
          value: value,
          label: '${(value * 100).round()}',
          divisions: 20,
          onChanged: (v) => setState(() => changed(v)),
          onChangeEnd: (v) => unawaited(widget.speakers
              .setVolume(v, speaker: speaker)
              .catchError((Object _) {}, test: (e) => e is CastException)),
        ),
      ]);

  @override
  Widget build(BuildContext context) {
    final group = widget.speakers;
    return AlertDialog(
      title: Text(tr('Volume')),
      content: SizedBox(
        width: 320,
        child: SingleChildScrollView(
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            if (group.speakers.length > 1)
              _slider(tr('All speakers'), group.master, (v) => group.master = v, null),
            for (final s in group.speakers)
              _slider(s.name, group.volumes[s.id] ?? 1.0, (v) => group.volumes[s.id] = v, s.id),
          ]),
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.of(context).pop(), child: Text(tr('Close'))),
      ],
    );
  }
}
