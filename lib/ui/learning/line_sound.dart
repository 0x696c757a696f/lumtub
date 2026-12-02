import 'dart:async';
import 'dart:io';
import 'dart:isolate';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../app_log.dart';
import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../learning/vocabulary.dart';
import '../../native_core.dart';
import '../../shadowing.dart';
import '../../subtitle_cues.dart';
import '../app_icons.dart';
import '../theme.dart';
import 'learning_style.dart';
import 'shadow_parts.dart';

/// How many seconds the 16-bit PCM WAV file [bytes] holds; null when it
/// is not one that can be read, or holds none.
double? wavSeconds(List<int> bytes) {
  final data = bytes is Uint8List ? bytes : Uint8List.fromList(bytes);
  if (data.length < 44 ||
      String.fromCharCodes(data.sublist(0, 4)) != 'RIFF' ||
      String.fromCharCodes(data.sublist(8, 12)) != 'WAVE') {
    return null;
  }
  final view = ByteData.sublistView(data);
  int? byteRate;
  int? dataLength;
  var at = 12;
  while (at + 8 <= data.length) {
    final id = String.fromCharCodes(data.sublist(at, at + 4));
    final size = view.getUint32(at + 4, Endian.little);
    if (id == 'fmt ' && at + 20 <= data.length) {
      byteRate = view.getUint32(at + 16, Endian.little);
    } else if (id == 'data') {
      // A file written while it played may say 0 or too much.
      final from = at + 8;
      dataLength = size == 0 || from + size > data.length ? data.length - from : size;
      break;
    }
    at += 8 + size + (size.isOdd ? 1 : 0);
  }
  if (byteRate == null || byteRate == 0 || dataLength == null || dataLength <= 0) return null;
  return dataLength / byteRate;
}

/// 本句原声 for a saved word's card: the line the word was heard in, drawn
/// as the video said it, and (with [record]) a way to say it yourself and
/// hear the two one after the other, as the player's drawer does. The
/// take is judged in words (很像 / 接近 / 再练练) and curves, never a
/// number. Nothing is drawn while the word has no sound clip or the core
/// cannot read it; the recording buttons go when there is no microphone.
class LineSoundStrip extends StatefulWidget {
  const LineSoundStrip({
    super.key,
    required this.controller,
    required this.word,
    required this.book,
    this.record = true,
    this.microphone,
  });

  final AppController controller;
  final VocabularyWord word;
  final VocabularyBook book;

  /// Whether to offer 录音跟读; the front of a card only draws the sound.
  final bool record;

  /// Stands in for the microphone (tests).
  final Microphone? microphone;

  @override
  State<LineSoundStrip> createState() => _LineSoundStripState();
}

class _LineSoundStripState extends State<LineSoundStrip> {
  ShadowShape? _shape;
  bool _loading = true;
  bool _recording = false;
  bool _comparing = false;
  bool _noMicrophone = false;
  double _seconds = 0;
  Shadowing? _shadowing;
  ShadowTake? _take;
  int _serial = 0;

  VocabularyWord get _word => widget.word;
  File get _sound => widget.book.soundOf(_word.key);

  static const _tonal = {'zh', 'ja', 'vi', 'th', 'lo', 'my', 'yue'};

  /// The line as a cue, to name the take's file by.
  SubtitleCue get _line => (start: _word.at, end: _word.at, text: _word.sentence);

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  @override
  void didUpdateWidget(LineSoundStrip old) {
    super.didUpdateWidget(old);
    if (old.word.key != widget.word.key) {
      _forgetTake();
      unawaited(_load());
    }
  }

  @override
  void dispose() {
    _serial++;
    unawaited(_release());
    super.dispose();
  }

  Future<void> _release() async {
    final shadowing = _shadowing;
    _shadowing = null;
    try {
      await shadowing?.dispose();
    } catch (e) {
      logDebug(() => 'Could not let go of the review take: $e');
    }
  }

  void _forgetTake() {
    _take = null;
    _recording = false;
    _comparing = false;
    unawaited(_release());
  }

  Future<void> _load() async {
    final serial = ++_serial;
    setState(() {
      _loading = true;
      _shape = null;
    });
    ShadowShape? shape;
    try {
      final file = _sound;
      if (await file.exists()) {
        final seconds = wavSeconds(await file.readAsBytes());
        if (seconds != null) {
          _seconds = seconds;
          shape = await _compare(file.path, seconds, _take?.file.path ?? '');
        }
      }
    } catch (e) {
      logDebug(() => 'No sound of the word ${_word.key}: $e');
    }
    if (!mounted || serial != _serial) return;
    setState(() {
      _shape = shape;
      _loading = false;
    });
  }

  Future<ShadowShape?> _compare(String original, double seconds, String take) async {
    final tonal = _tonal.contains(_word.language);
    final answer =
        await Isolate.run(() => NativeCore.shadowCompare(original, seconds, take, tonal: tonal));
    if (answer['error'] case final error? when error != 'incomplete') {
      logDebug(() => 'No shape of the line: $error');
      return null;
    }
    return ShadowShape.fromJson(answer);
  }

  void _say(String text) {
    if (!mounted) return;
    ScaffoldMessenger.maybeOf(context)
      ?..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(text)));
  }

  Future<void> _toggleRecording() async {
    if (_comparing) {
      _stopComparing();
      return;
    }
    if (_recording) {
      await _stopRecording();
      return;
    }
    final shadowing = _shadowing ??= Shadowing(
      Directory('${Directory.systemTemp.path}${Platform.pathSeparator}Lumtub review takes'),
      microphone: widget.microphone ??
          CoreMicrophone(mixWithOthers: widget.controller.settings.mixWithOthers),
    );
    try {
      await shadowing.start(onTooLong: () => unawaited(_stopRecording()));
    } on ShadowException catch (e) {
      logWarn('Could not record: $e');
      if (!mounted) return;
      setState(() => _noMicrophone = !e.denied);
      _say(
        e.denied
            ? tr("Lumtub can't use the microphone. Allow it in the system settings.")
            : tr('Could not start recording: {0}', [e.detail]),
      );
      return;
    }
    if (mounted) setState(() => _recording = true);
  }

  Future<void> _stopRecording() async {
    if (!_recording) return;
    final shadowing = _shadowing;
    ShadowTake? take;
    try {
      take = await shadowing?.stop(_line);
    } catch (e) {
      logWarn('Could not save the recording: $e');
    }
    if (!mounted) return;
    setState(() => _recording = false);
    if (take == null) {
      _say(tr('Nothing was recorded. Check the microphone.'));
      return;
    }
    _take = take;
    await _load();
    if (mounted) unawaited(_compareTake());
  }

  /// Plays the line, then the take.
  Future<void> _compareTake() async {
    final take = _take;
    if (take == null || _recording || !mounted) return;
    final serial = ++_serial;
    setState(() => _comparing = true);
    final c = widget.controller;
    try {
      if (await c.playSoundFile(_sound)) {
        await Future<void>.delayed(Duration(milliseconds: (_seconds * 1000).round() + 300));
      }
      if (mounted && serial == _serial) await c.playSoundFile(take.file);
      if (mounted && serial == _serial) {
        await Future<void>.delayed(take.length + const Duration(milliseconds: 300));
      }
    } finally {
      if (mounted && serial == _serial) setState(() => _comparing = false);
    }
  }

  void _stopComparing() {
    _serial++;
    setState(() => _comparing = false);
  }

  @override
  Widget build(BuildContext context) {
    final shape = _shape;
    final colors = context.colors;
    final tv = Device.tv;
    if (shape == null) {
      return _loading
          ? const Padding(
              padding: EdgeInsets.symmetric(vertical: Space.s),
              child: LinearProgressIndicator(minHeight: 2),
            )
          : const SizedBox.shrink();
    }
    final record = widget.record && !_noMicrophone && NativeCore.instance != null;
    final hasTake = shape.hasTake;
    final buttonHeight = tv ? 48.0 : 40.0;

    return Container(
      key: const ValueKey('line-sound'),
      padding: EdgeInsets.all(tv ? Space.l : Space.m),
      decoration: BoxDecoration(
        color: colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Icon(AppIcons.waveform, size: tv ? 20 : 16, color: colors.onSurfaceVariant),
              const SizedBox(width: Space.s),
              Expanded(
                child: Text(
                  tr('This line as said'),
                  style: tv ? context.text.titleSmall : context.text.labelLarge,
                ),
              ),
              if (hasTake) ShadowVerdict(shape: shape),
            ],
          ),
          const SizedBox(height: Space.s),
          SizedBox(
            height: tv ? 52 : 44,
            child: ShadowWave(
              peaks: shape.original,
              pitch: shape.originalPitch,
              color: colors.onSurfaceVariant.withValues(alpha: 0.45),
              line: colors.onSurface.withValues(alpha: 0.85),
            ),
          ),
          if (hasTake) ...[
            const SizedBox(height: Space.s),
            Text(
              tr('Your take'),
              style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant),
            ),
            const SizedBox(height: Space.xxs),
            SizedBox(
              height: tv ? 52 : 44,
              child: ShadowWave(
                peaks: shape.take,
                pitch: shape.takePitch,
                color: colors.primary.withValues(alpha: 0.35),
                line: colors.primary,
              ),
            ),
            if (shape.incomplete)
              Padding(
                padding: const EdgeInsets.only(top: Space.s),
                child: Text(
                  tr(
                    'Can’t compare this take reliably: too much of the line is missing or too quiet. Record it again.',
                  ),
                  style: context.text.bodySmall?.copyWith(color: LearningStyle.hard(colors)),
                ),
              )
            else if (shape.notes.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: Space.s),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    for (final part in const ['pitch', 'rhythm', 'length'])
                      if (shape.notes[part] case final note?)
                        ShadowNote(
                          part: part,
                          note: note,
                          fit: switch (part) {
                            'pitch' => shape.pitch,
                            'rhythm' => shape.rhythm,
                            _ => shape.speed,
                          },
                        ),
                  ],
                ),
              ),
          ],
          if (record) ...[
            const SizedBox(height: Space.m),
            Wrap(
              spacing: Space.s,
              runSpacing: Space.s,
              children: [
                LearningFocusFrame(
                  child: FilledButton.icon(
                    style: (_recording
                            ? FilledButton.styleFrom(
                                backgroundColor: colors.error,
                                foregroundColor: colors.onError,
                              )
                            : LearningStyle.soft(context))
                        .copyWith(minimumSize: WidgetStatePropertyAll(Size(0, buttonHeight))),
                    onPressed: () => unawaited(_toggleRecording()),
                    icon: Icon(
                      _recording ? AppIcons.stop : AppIcons.microphoneStage,
                      size: tv ? 20 : 16,
                    ),
                    label: Text(_recording ? tr('Stop recording') : tr('Record yourself')),
                  ),
                ),
                if (_take != null && !_recording)
                  LearningFocusFrame(
                    child: OutlinedButton.icon(
                      style: OutlinedButton.styleFrom(minimumSize: Size(0, buttonHeight)),
                      onPressed: () => _comparing ? _stopComparing() : unawaited(_compareTake()),
                      icon: Icon(
                        _comparing ? AppIcons.stop : AppIcons.playFill,
                        size: tv ? 20 : 16,
                      ),
                      label: Text(tr('Compare')),
                    ),
                  ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}
