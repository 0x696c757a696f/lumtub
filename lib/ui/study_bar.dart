import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show ImageFilter;

import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../device.dart';
import '../l10n/l10n.dart';
import '../shadowing.dart';
import '../study_flow.dart';
import 'app_icons.dart';
import 'common.dart' show dialogWidth, pickFromSheet, textGrowth;
import 'dialog_growth.dart';
import 'haptics.dart';
import 'learning/learning_style.dart';
import 'theme.dart';

/// 精学: the bar under the player while a stretch of the video is studied,
/// with the four steps on top; or, when the video's study stopped before,
/// a line to go on with it. Nothing otherwise.
class StudyBar extends StatelessWidget {
  const StudyBar({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: Listenable.merge(<Listenable>[controller.studyChanged, controller.shadowStage]),
      builder: (context, _) {
        final run = controller.study;
        if (run != null) return _frame(context, _Study(controller: controller, run: run));
        final resume = controller.studyResume;
        if (resume == null || !controller.studyAllowed) return const SizedBox.shrink();
        return _frame(context, _Resume(controller: controller, resume: resume));
      },
    );
  }

  Widget _frame(BuildContext context, Widget child) {
    final tv = Device.tv;
    final phone = Device.phone(context);
    return Padding(
      padding: const EdgeInsets.only(top: Space.m),
      child: FocusTraversalGroup(
        policy: ReadingOrderTraversalPolicy(),
        child: LearningSurface(
          child: Padding(
            padding: EdgeInsets.all(
              tv
                  ? Space.l
                  : phone
                      ? Space.m
                      : Space.l,
            ),
            child: child,
          ),
        ),
      ),
    );
  }
}

String studyStepName(StudyStep step) => switch (step) {
      StudyStep.blind => tr('Listen blind'),
      StudyStep.read => tr('With subtitles'),
      StudyStep.shadow => tr('Shadow'),
      StudyStep.relisten => tr('Listen again'),
    };

class _Resume extends StatelessWidget {
  const _Resume({required this.controller, required this.resume});

  final AppController controller;
  final ({Duration unitStart, StudyStep step, DateTime at}) resume;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final minHeight = tv ? 48.0 : 38.0;

    final summary = Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsets.only(top: Space.xs / 2),
          child: Icon(AppIcons.graduationCap, size: tv ? 22 : 20, color: colors.primary),
        ),
        const SizedBox(width: Space.s),
        Expanded(
          child: Text(
            tr('Study stopped at {0}, step {1} of 4: {2}', [
              studyClock(resume.unitStart),
              resume.step.index + 1,
              studyStepName(resume.step),
            ]),
            maxLines: 3,
            overflow: TextOverflow.ellipsis,
            style: tv ? context.text.bodyLarge : context.text.bodyMedium,
          ),
        ),
      ],
    );

    final actions = Wrap(
      spacing: Space.s,
      runSpacing: Space.s,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        LearningFocusFrame(
          child: FilledButton(
            style: LearningStyle.action(context).copyWith(
              minimumSize: WidgetStatePropertyAll(Size(0, minHeight)),
            ),
            onPressed: () {
              Haptics.select();
              unawaited(controller.startStudy(resume: true));
            },
            child: Text(tr('Go on')),
          ),
        ),
        LearningFocusFrame(
          child: OutlinedButton(
            style: OutlinedButton.styleFrom(minimumSize: Size(0, minHeight)),
            onPressed: () {
              Haptics.select();
              unawaited(controller.startStudy(fromStart: true));
            },
            child: Text(tr('From the start')),
          ),
        ),
        LearningFocusFrame(
          child: IconButton(
            tooltip: tr('Forget'),
            icon: Icon(AppIcons.x, size: tv ? 22 : 18),
            onPressed: () {
              Haptics.select();
              unawaited(controller.forgetStudyResume());
            },
          ),
        ),
      ],
    );

    return LayoutBuilder(
      builder: (context, constraints) {
        final stack = constraints.maxWidth < 580 * math.min(textGrowth(context), 1.35);
        if (stack) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              summary,
              const SizedBox(height: Space.m),
              actions,
            ],
          );
        }
        return Row(
          children: [
            Expanded(child: summary),
            const SizedBox(width: Space.m),
            actions,
          ],
        );
      },
    );
  }
}

String studyClock(Duration d) {
  final s = d.inSeconds;
  final h = s ~/ 3600;
  final m = s ~/ 60 % 60;
  final sec = s % 60;
  String two(int n) => n.toString().padLeft(2, '0');
  return h > 0 ? '$h:${two(m)}:${two(sec)}' : '$m:${two(sec)}';
}

class _StudyChoice<T> {
  const _StudyChoice(this.value);
  final T value;
}

class _Study extends StatelessWidget {
  const _Study({required this.controller, required this.run});

  final AppController controller;
  final StudyRun run;

  Future<void> _pickModal<T>(
    BuildContext context, {
    required String title,
    required T current,
    required List<T> values,
    required String Function(T) label,
    required ValueChanged<T> onPicked,
  }) async {
    if (Device.tv) {
      final picked = await showAppDialog<_StudyChoice<T>>(
        context: context,
        builder: (context) => AlertDialog(
          title: Text(title),
          content: SizedBox(
            width: dialogWidth(context, 420),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final v in values)
                  Padding(
                    padding: const EdgeInsets.only(bottom: Space.xs),
                    child: ListTile(
                      autofocus: v == current,
                      minTileHeight: 52,
                      selected: v == current,
                      leading: Icon(v == current ? AppIcons.check : null, size: 20),
                      title: Text(label(v)),
                      onTap: () => Navigator.pop(context, _StudyChoice<T>(v)),
                    ),
                  ),
              ],
            ),
          ),
          actions: [
            TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
          ],
        ),
      );
      if (picked != null && picked.value != current) onPicked(picked.value);
      return;
    }

    final picked = await pickFromSheet<_StudyChoice<T>>(
      context,
      [
        for (final v in values)
          (value: _StudyChoice<T>(v), icon: null, label: label(v), selected: v == current),
      ],
      title: title,
    );
    if (picked != null && picked.value != current) onPicked(picked.value);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final unit = run.current;
    final store = controller.studyStore;
    final unitSeconds = store?.unitLength.inSeconds ?? studyUnitDefault.inSeconds;
    const lengthChoices = <int>[60, 90, 120, 150, 180];

    final lengthChip = Container(
      constraints: BoxConstraints(minHeight: tv ? 42 : 32),
      padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.xs),
      decoration: BoxDecoration(
        color: colors.surfaceContainer,
        borderRadius: context.controlRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            tr('{0} s', [unitSeconds]),
            style: context.text.labelMedium?.copyWith(
              color: colors.onSurfaceVariant,
              fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
            ),
          ),
          const SizedBox(width: Space.xs),
          Icon(AppIcons.caretDown, size: 12, color: colors.onSurfaceVariant),
        ],
      ),
    );

    final lengthPicker = tv || phone
        ? LearningFocusFrame(
            child: Semantics(
              button: true,
              label: '${tr('Part length')}: ${tr('{0} s', [unitSeconds])}',
              child: InkWell(
                borderRadius: context.controlRadius,
                onTap: () => unawaited(
                  _pickModal<int>(
                    context,
                    title: tr('Part length'),
                    current: unitSeconds,
                    values: lengthChoices,
                    label: (s) => tr('Parts of about {0} s', [s]),
                    onPicked: (s) => unawaited(controller.setStudyUnitLength(Duration(seconds: s))),
                  ),
                ),
                child: lengthChip,
              ),
            ),
          )
        : PopupMenuButton<int>(
            tooltip: tr('Part length'),
            initialValue: unitSeconds,
            onSelected: (seconds) =>
                unawaited(controller.setStudyUnitLength(Duration(seconds: seconds))),
            itemBuilder: (context) => [
              for (final seconds in lengthChoices)
                PopupMenuItem(value: seconds, child: Text(tr('Parts of about {0} s', [seconds]))),
            ],
            child: lengthChip,
          );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        Row(
          children: [
            Icon(AppIcons.graduationCap, size: tv ? 22 : 20, color: colors.primary),
            const SizedBox(width: Space.s),
            Expanded(
              child: Semantics(
                header: true,
                child: Text(
                  tr('Study · part {0} of {1} · {2}–{3}', [
                    run.unit + 1,
                    run.units.length,
                    studyClock(unit.start),
                    studyClock(unit.end),
                  ]),
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
            ),
            const SizedBox(width: Space.s),
            lengthPicker,
            const SizedBox(width: Space.xs),
            LearningFocusFrame(
              child: IconButton(
                tooltip: tr('Stop studying'),
                icon: Icon(AppIcons.x, size: tv ? 22 : 18),
                onPressed: () {
                  Haptics.select();
                  unawaited(controller.stopStudy());
                },
              ),
            ),
          ],
        ),
        const SizedBox(height: Space.m),
        _Steps(
          run: run,
          onTap: (step) {
            Haptics.select();
            unawaited(controller.studyGoTo(step));
          },
        ),
        const SizedBox(height: Space.m),
        _body(context),
      ],
    );
  }

  Widget _body(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final minHeight = tv ? 48.0 : 38.0;

    Widget hint(String text) => Text(
          text,
          style: (tv ? context.text.bodyLarge : context.text.bodyMedium)?.copyWith(
            color: colors.onSurface,
          ),
        );

    Widget buttons(List<Widget> children) => Padding(
          padding: const EdgeInsets.only(top: Space.s),
          child: Wrap(
            spacing: Space.s,
            runSpacing: Space.s,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: children,
          ),
        );

    final skip = LearningFocusFrame(
      child: TextButton(
        style: TextButton.styleFrom(minimumSize: Size(0, minHeight)),
        onPressed: () {
          Haptics.select();
          unawaited(controller.studySkip());
        },
        child: Text(tr('Skip this step')),
      ),
    );

    final replay = LearningFocusFrame(
      child: OutlinedButton.icon(
        style: OutlinedButton.styleFrom(minimumSize: Size(0, minHeight)),
        onPressed: () {
          Haptics.select();
          unawaited(controller.studyReplay());
        },
        icon: Icon(AppIcons.arrowCounterClockwise, size: 16),
        label: Text(tr('Again')),
      ),
    );

    if (run.done) {
      final rated = run.rated;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          hint(
            rated == null
                ? tr('This part is done.')
                : run.lastUnit
                    ? tr('Every part is done. You understood about {0}% of the last one.', [rated])
                    : tr('This part is done. You understood about {0}%.', [rated]),
          ),
          buttons(<Widget>[
            if (!run.lastUnit)
              LearningFocusFrame(
                child: FilledButton(
                  style: LearningStyle.action(context).copyWith(
                    minimumSize: WidgetStatePropertyAll(Size(0, minHeight)),
                  ),
                  onPressed: () {
                    Haptics.select();
                    unawaited(controller.studyNextUnit());
                  },
                  child: Text(tr('Next part')),
                ),
              ),
            LearningFocusFrame(
              child: OutlinedButton(
                style: OutlinedButton.styleFrom(minimumSize: Size(0, minHeight)),
                onPressed: () {
                  Haptics.select();
                  unawaited(controller.studyGoTo(StudyStep.blind));
                },
                child: Text(tr('Study this part again')),
              ),
            ),
            LearningFocusFrame(
              child: TextButton(
                style: TextButton.styleFrom(minimumSize: Size(0, minHeight)),
                onPressed: () {
                  Haptics.select();
                  unawaited(controller.stopStudy());
                },
                child: Text(tr('Finish')),
              ),
            ),
          ]),
        ],
      );
    }

    switch (run.step) {
      case StudyStep.blind:
        final seconds = (blindEnd(run.lines, run.current) - run.current.start).inSeconds;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            hint(
              tr(
                'Listen to the first {0} s without subtitles, just for the gist. Then it goes on with subtitles.',
                [seconds],
              ),
            ),
            buttons(<Widget>[
              if (!run.revealed)
                LearningFocusFrame(
                  child: FilledButton.tonalIcon(
                    style: FilledButton.styleFrom(minimumSize: Size(0, minHeight)),
                    onPressed: () {
                      Haptics.select();
                      controller.studyReveal();
                    },
                    icon: Icon(AppIcons.eye, size: 16),
                    label: Text(tr('Show subtitles')),
                  ),
                ),
              replay,
              skip,
            ]),
          ],
        );
      case StudyStep.read:
        final hard = run.hardLines.length;
        final player = controller.player;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            hint(
              tr(
                'Line by line with subtitles: it pauses after each one. Play a line again when it is unclear; a line played twice is marked hard.',
              ),
            ),
            buttons(<Widget>[
              replay,
              StreamBuilder<Duration>(
                stream: player?.stream.position,
                builder: (context, _) {
                  final position = player?.state.position;
                  final line = position == null ? null : run.lineAt(position);
                  final marked = line != null && run.isHard(line);
                  final hardAccent = LearningStyle.hard(colors);
                  return LearningFocusFrame(
                    child: OutlinedButton.icon(
                      style: OutlinedButton.styleFrom(
                        minimumSize: Size(0, minHeight),
                        side: marked ? BorderSide(color: hardAccent) : null,
                      ),
                      onPressed: line == null
                          ? null
                          : () {
                              Haptics.select();
                              controller.studyToggleHard();
                            },
                      icon: Icon(
                        marked ? AppIcons.starFill : AppIcons.star,
                        size: 16,
                        color: marked ? hardAccent : null,
                      ),
                      label: Text(marked ? tr('Hard line') : tr('Mark as hard')),
                    ),
                  );
                },
              ),
              Text(
                tr('{0} hard lines', [hard]),
                style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant),
              ),
              skip,
            ]),
          ],
        );
      case StudyStep.shadow:
        return _shadow(context, hint, buttons, skip, minHeight);
      case StudyStep.relisten:
        if (run.rating) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              hint(tr('How much did you understand?')),
              buttons(<Widget>[
                for (final percent in const <int>[30, 70, 90])
                  LearningFocusFrame(
                    child: FilledButton.tonal(
                      style: FilledButton.styleFrom(minimumSize: Size(0, minHeight)),
                      onPressed: () {
                        Haptics.select();
                        unawaited(controller.studyRate(percent));
                      },
                      child: Text(tr('About {0}%', [percent])),
                    ),
                  ),
                replay,
              ]),
            ],
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            hint(tr('Now the whole part once more, without subtitles and at normal speed.')),
            buttons(<Widget>[replay, skip]),
          ],
        );
    }
  }

  Widget _shadow(
    BuildContext context,
    Widget Function(String) hint,
    Widget Function(List<Widget>) buttons,
    Widget skip,
    double minHeight,
  ) {
    final colors = context.colors;
    final tv = Device.tv;
    final phone = Device.phone(context);
    final line = run.shadowLine;
    final chunks = run.chunks;
    if (line == null || chunks.isEmpty) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          hint(tr('No line to shadow.')),
          buttons(<Widget>[skip])
        ],
      );
    }
    final chunk = chunks[run.chunk.clamp(0, chunks.length - 1)];
    final fromHard = run.isHard(line);
    final store = controller.studyStore;
    final rate = store?.slowRate ?? 0.85;
    final recording = controller.shadowStage.value == ShadowStage.recording;
    final whole = run.chunk >= chunks.length - 1;
    const rateChoices = <double>[0.75, 0.8, 0.85, 0.9, 1.0];

    final rateChip = Container(
      constraints: BoxConstraints(minHeight: minHeight),
      padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.xs),
      decoration: BoxDecoration(
        color: colors.surfaceContainer,
        borderRadius: context.controlRadius,
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            '${rate}x',
            style: context.text.labelLarge?.copyWith(
              fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
            ),
          ),
          const SizedBox(width: Space.xs),
          Icon(AppIcons.caretDown, size: 12, color: colors.onSurfaceVariant),
        ],
      ),
    );

    final speedPicker = tv || phone
        ? LearningFocusFrame(
            child: Semantics(
              button: true,
              label: '${tr('Shadowing speed')}: ${rate}x',
              child: InkWell(
                borderRadius: context.controlRadius,
                onTap: () => unawaited(
                  _pickModal<double>(
                    context,
                    title: tr('Shadowing speed'),
                    current: rate,
                    values: rateChoices,
                    label: (v) => '${v}x',
                    onPicked: (v) => unawaited(controller.setStudySlowRate(v)),
                  ),
                ),
                child: rateChip,
              ),
            ),
          )
        : PopupMenuButton<double>(
            tooltip: tr('Shadowing speed'),
            initialValue: rate,
            onSelected: (value) => unawaited(controller.setStudySlowRate(value)),
            itemBuilder: (context) => [
              for (final value in rateChoices)
                PopupMenuItem(value: value, child: Text('${value}x')),
            ],
            child: rateChip,
          );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        hint(
          fromHard
              ? tr(
                  'Say the hard lines after the video, slower, from the end: first the last words, then a little more each time.',
                )
              : tr(
                  'No hard lines, so here is the longest one. Say it after the video, slower, from the end: first the last words, then a little more each time.',
                ),
        ),
        const SizedBox(height: Space.s),
        Container(
          width: double.infinity,
          padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
          decoration: BoxDecoration(
            color: colors.surfaceContainer,
            borderRadius: context.controlRadius,
            border: Border.all(color: colors.outlineVariant),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text.rich(
                TextSpan(
                  children: [
                    if (chunk.before.isNotEmpty)
                      TextSpan(
                        text: '${chunk.before} ',
                        style: TextStyle(color: colors.onSurfaceVariant),
                      ),
                    TextSpan(text: chunk.text, style: const TextStyle(fontWeight: FontWeight.w700)),
                  ],
                ),
                style: tv ? context.text.titleLarge : context.text.titleMedium,
              ),
              const SizedBox(height: Space.xs),
              Text(
                tr('Line {0} of {1} · part {2} of {3}', [
                  run.shadowAt + 1,
                  run.shadowLines.length,
                  run.chunk + 1,
                  chunks.length,
                ]),
                style: context.text.labelMedium?.copyWith(
                  color: colors.onSurfaceVariant,
                  fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
                ),
              ),
            ],
          ),
        ),
        buttons(<Widget>[
          LearningFocusFrame(
            child: OutlinedButton.icon(
              style: OutlinedButton.styleFrom(minimumSize: Size(0, minHeight)),
              onPressed: () {
                Haptics.select();
                unawaited(controller.studyReplay());
              },
              icon: Icon(AppIcons.arrowCounterClockwise, size: 16),
              label: Text(tr('Again')),
            ),
          ),
          if (!whole)
            LearningFocusFrame(
              child: FilledButton.tonalIcon(
                style: FilledButton.styleFrom(minimumSize: Size(0, minHeight)),
                onPressed: () {
                  Haptics.select();
                  unawaited(controller.studyLonger());
                },
                icon: Icon(AppIcons.plus, size: 16),
                label: Text(tr('A little more')),
              ),
            ),
          LearningFocusFrame(
            child: FilledButton.tonal(
              style: FilledButton.styleFrom(minimumSize: Size(0, minHeight)),
              onPressed: () {
                Haptics.select();
                unawaited(controller.studyNextLine());
              },
              child: Text(
                run.shadowAt + 1 >= run.shadowLines.length ? tr('Done shadowing') : tr('Next line'),
              ),
            ),
          ),
          LearningFocusFrame(
            child: tv
                ? OutlinedButton.icon(
                    style: OutlinedButton.styleFrom(
                      minimumSize: Size(0, minHeight),
                      foregroundColor: recording ? colors.error : null,
                    ),
                    onPressed: () => unawaited(controller.toggleShadowing()),
                    icon: Icon(recording ? AppIcons.stop : AppIcons.microphoneStage, size: 18),
                    label: Text(recording ? tr('Stop recording') : tr('Record yourself')),
                  )
                : IconButton(
                    tooltip: recording ? tr('Stop recording') : tr('Record yourself'),
                    isSelected: recording,
                    icon: Icon(
                      recording ? AppIcons.stop : AppIcons.microphoneStage,
                      size: 20,
                      color: recording ? colors.error : null,
                    ),
                    onPressed: () => unawaited(controller.toggleShadowing()),
                  ),
          ),
          speedPicker,
          skip,
        ]),
      ],
    );
  }
}

/// The four steps in a row (or 2×2 on narrow screens / enlarged text), the
/// active step highlighted; tapping jumps directly to that step.
class _Steps extends StatelessWidget {
  const _Steps({required this.run, required this.onTap});

  final StudyRun run;
  final ValueChanged<StudyStep> onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final now = run.done ? StudyStep.values.length : run.step.index;
    final green = LearningStyle.learning(colors);

    Widget stepTile(StudyStep step) {
      final isDone = step.index < now;
      final isCurrent = step.index == now;
      final label = tr('{0}. {1}', [step.index + 1, studyStepName(step)]);

      return LearningFocusFrame(
        radius: context.controlRadius,
        child: Semantics(
          button: true,
          selected: isCurrent,
          label: label,
          child: InkWell(
            borderRadius: context.controlRadius,
            onTap: () => onTap(step),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: Space.xs, vertical: Space.xs),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  AnimatedContainer(
                    duration: learningMotion(context, 200),
                    height: tv ? 5 : 4,
                    decoration: BoxDecoration(
                      color: isDone
                          ? green.withValues(alpha: 0.45)
                          : isCurrent
                              ? green
                              : colors.outlineVariant,
                      borderRadius: BorderRadius.circular(Radii.xs),
                    ),
                  ),
                  const SizedBox(height: Space.xs),
                  Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: (tv ? context.text.labelLarge : context.text.labelSmall)?.copyWith(
                      color: isCurrent ? colors.onSurface : colors.onSurfaceVariant,
                      fontWeight: isCurrent ? FontWeight.w700 : FontWeight.w500,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      );
    }

    return LayoutBuilder(
      builder: (context, constraints) {
        final twoByTwo = constraints.maxWidth < 420 * math.min(textGrowth(context), 1.35);
        final steps = StudyStep.values;
        if (twoByTwo) {
          return Column(
            children: [
              Row(
                children: [
                  Expanded(child: stepTile(steps[0])),
                  const SizedBox(width: Space.s),
                  Expanded(child: stepTile(steps[1])),
                ],
              ),
              const SizedBox(height: Space.xs),
              Row(
                children: [
                  Expanded(child: stepTile(steps[2])),
                  const SizedBox(width: Space.s),
                  Expanded(child: stepTile(steps[3])),
                ],
              ),
            ],
          );
        }
        return Row(
          children: [
            for (final step in steps) ...[
              if (step.index > 0) const SizedBox(width: Space.s),
              Expanded(child: stepTile(step)),
            ],
          ],
        );
      },
    );
  }
}

/// Blurs [child] (the subtitle list) while 盲听 or 复听 hides the
/// subtitles, so the lines cannot be read there either.
class StudyVeil extends StatelessWidget {
  const StudyVeil({super.key, required this.controller, required this.child});

  final AppController controller;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller.studyChanged,
      child: child,
      builder: (context, child) {
        final hidden = controller.studyHidesSubtitles;
        // Always there, so the list keeps its state as it blurs.
        return ImageFiltered(
          enabled: hidden,
          imageFilter: ImageFilter.blur(sigmaX: 6, sigmaY: 6),
          child: IgnorePointer(ignoring: hidden, child: child),
        );
      },
    );
  }
}
