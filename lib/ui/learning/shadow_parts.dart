import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../l10n/l10n.dart';
import '../../shadowing.dart';
import '../app_icons.dart';
import '../common.dart' show textGrowth;
import '../theme.dart';
import 'learning_style.dart';

/// One part of what to work on after a take: in words, with a tick when
/// it is close to the original.
class ShadowNote extends StatelessWidget {
  const ShadowNote({super.key, required this.part, required this.note, this.fit});

  final String part;
  final String note;

  /// How closely it fits, 0 to 100, drawn as a bar without its number:
  /// the scale is not calibrated against listeners yet.
  final int? fit;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final close = note == 'close';
    final accent = close ? LearningStyle.learning(colors) : LearningStyle.hard(colors);
    final stackBar = textGrowth(context) > 1.35;
    final text = switch ((part, note)) {
      ('pitch', 'close') => tr('Pitch: close to the original'),
      ('pitch', 'flat') => tr('Pitch: flatter than the original; let it rise and fall more'),
      ('pitch', 'wide') => tr('Pitch: swings more than the original'),
      ('pitch', _) => tr('Pitch: the melody goes another way'),
      ('rhythm', 'close') => tr('Rhythm: in step with the original'),
      ('rhythm', 'rushed early') => tr('Rhythm: ahead of the original in the first half'),
      ('rhythm', 'dragged early') => tr('Rhythm: behind the original in the first half'),
      ('rhythm', 'rushed late') => tr('Rhythm: ahead of the original in the second half'),
      ('rhythm', _) => tr('Rhythm: behind the original in the second half'),
      ('length', 'slow') => tr('Length: noticeably slower than the original'),
      ('length', 'fast') => tr('Length: noticeably faster than the original'),
      _ => tr('Length: about as long as the original'),
    };

    Widget buildBar(int value) => ExcludeSemantics(
          child: ClipRRect(
            borderRadius: BorderRadius.circular(Radii.xs),
            child: LinearProgressIndicator(
              value: (value / 100).clamp(0.0, 1.0),
              minHeight: 4,
              color: accent,
              backgroundColor: colors.onSurface.withValues(alpha: 0.08),
            ),
          ),
        );

    return Semantics(
      label: text,
      child: Padding(
        padding: const EdgeInsets.only(top: Space.xs),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                ExcludeSemantics(
                  child: Padding(
                    padding: const EdgeInsets.only(top: Space.xxs),
                    child: close
                        ? Icon(AppIcons.check, size: 14, color: accent)
                        : Container(
                            width: 8,
                            height: 8,
                            margin: const EdgeInsets.all(Space.xxs),
                            decoration: BoxDecoration(color: accent, shape: BoxShape.circle),
                          ),
                  ),
                ),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Text(
                    text,
                    style: context.text.bodySmall?.copyWith(color: colors.onSurface),
                  ),
                ),
                if (!stackBar && fit != null) ...[
                  const SizedBox(width: Space.s),
                  Padding(
                    padding: const EdgeInsets.only(top: Space.xs + Space.xxs),
                    child: SizedBox(width: 52, child: buildBar(fit!)),
                  ),
                ],
              ],
            ),
            if (stackBar && fit != null)
              Padding(
                padding: const EdgeInsetsDirectional.only(start: Space.xl, top: Space.xs),
                child: buildBar(fit!),
              ),
          ],
        ),
      ),
    );
  }
}

/// The take in one of three words (很像 / 比较像 / 再练练), not a number.
class ShadowVerdict extends StatelessWidget {
  const ShadowVerdict({super.key, required this.shape});

  final ShadowShape shape;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final score = shape.score;
    if (shape.incomplete || score == null) {
      return StateChip(tr('Can’t judge'), color: colors.onSurfaceVariant);
    }
    return score >= 80
        ? StateChip(tr('Very close'), color: LearningStyle.learning(colors))
        : score >= 55
            ? StateChip(tr('Fairly close'), color: LearningStyle.hard(colors))
            : StateChip(tr('Keep practising'), color: colors.onSurfaceVariant);
  }
}

/// Loudness as bars mirrored about the middle, and the pitch over them.
class ShadowWave extends StatelessWidget {
  const ShadowWave({
    super.key,
    required this.peaks,
    required this.pitch,
    required this.color,
    required this.line,
  });

  final List<double> peaks;
  final List<double?> pitch;
  final Color color;
  final Color line;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
        child: TweenAnimationBuilder<double>(
          tween: Tween(begin: 0, end: 1),
          duration: learningMotion(context, 280),
          curve: Curves.easeOutCubic,
          builder: (context, grown, _) => CustomPaint(
            size: Size.infinite,
            painter: ShadowWavePainter(peaks, pitch, color, line, grown),
          ),
        ),
      );
}

class ShadowWavePainter extends CustomPainter {
  ShadowWavePainter(this.peaks, this.pitch, this.color, this.line, this.grown);

  final List<double> peaks;
  final List<double?> pitch;
  final Color color;
  final Color line;
  final double grown;

  @override
  void paint(Canvas canvas, Size size) {
    if (peaks.isEmpty) return;
    final step = size.width / peaks.length;
    final middle = size.height / 2;
    final bar = Paint()
      ..color = color
      ..strokeWidth = math.max(1, step * 0.6)
      ..strokeCap = StrokeCap.round;
    for (final (i, p) in peaks.indexed) {
      final x = (i + 0.5) * step;
      final h = math.max(1.0, p * middle * 0.95 * grown);
      canvas.drawLine(Offset(x, middle - h), Offset(x, middle + h), bar);
    }
    // ±12 semitones from the speaker's median fill the height.
    final melody = Paint()
      ..color = line
      ..strokeWidth = 1.6
      ..style = PaintingStyle.stroke
      ..strokeJoin = StrokeJoin.round;
    final path = Path();
    var open = false;
    for (final (i, p) in pitch.indexed) {
      if (p == null) {
        open = false;
        continue;
      }
      final x = (i + 0.5) * step;
      final y = middle - (p / 12).clamp(-1.0, 1.0) * middle * 0.9 * grown;
      open ? path.lineTo(x, y) : path.moveTo(x, y);
      open = true;
    }
    canvas.drawPath(path, melody);
  }

  @override
  bool shouldRepaint(ShadowWavePainter old) =>
      old.peaks != peaks || old.grown != grown || old.color != color || old.line != line;
}
