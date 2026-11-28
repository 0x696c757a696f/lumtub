import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../l10n/l10n.dart';
import '../line_pause.dart';
import '../shadowing.dart';
import '../study_flow.dart';
import '../subtitle_cues.dart';
import 'app_icons.dart';
import 'learning/learning_style.dart';
import 'motion.dart';
import 'player_panel.dart';
import 'study_bar.dart';
import 'theme.dart';

/// The learning drawer's three tabs: 精学四步, 本视频生词, 字幕.
enum LearningDrawerTab { study, words, lines }

/// One part of the learning drawer: built in [order] (lower first) on its
/// [tab], under [title] when there is one. [shown] leaves it out for
/// videos it has nothing for.
class LearningDrawerSection {
  const LearningDrawerSection(
      {required this.id,
      required this.order,
      required this.build,
      this.tab = LearningDrawerTab.study,
      this.title,
      this.shown});
  final String id;
  final int order;
  final LearningDrawerTab tab;
  final String Function()? title;
  final bool Function(AppController controller)? shown;
  final Widget Function(BuildContext context, AppController controller) build;
}

final _sections = <String, LearningDrawerSection>{
  'study': LearningDrawerSection(
      id: 'study',
      order: 10,
      shown: (c) => c.playing?.isLive != true,
      build: (context, c) => _StudySection(controller: c)),
  'lines': LearningDrawerSection(
      id: 'lines',
      order: 20,
      title: () => tr('This line'),
      build: (context, c) => _LineSection(controller: c)),
  // Kept off the 精学 tab, so its four steps and the line stay in one
  // screen as the mockups have them.
  'line-options': LearningDrawerSection(
      id: 'line-options',
      order: 90,
      tab: LearningDrawerTab.lines,
      title: () => tr('While watching'),
      build: (context, c) => _LineOptions(controller: c)),
};

/// What the drawer's 精学 part shows while [studyUnlocked] says no: set by
/// the learning pack (its pitch and a way to buy it).
Widget Function(BuildContext context, AppController controller)? studyLockedView;

/// Adds [section] to the learning drawer, or replaces the one with its id.
/// Other learning features put their own parts in this way.
void addLearningDrawerSection(LearningDrawerSection section) => _sections[section.id] = section;

/// The parts of the learning drawer, in order.
List<LearningDrawerSection> get learningDrawerSections =>
    _sections.values.toList()..sort((a, b) => a.order.compareTo(b.order));

/// Slides the learning drawer out from the player's edge.
Future<void> showLearningDrawer(BuildContext context, AppController controller) =>
    showPlayerPanel(context,
        title: tr('Learning'),
        width: 400,
        builder: (context) => LearningDrawer(controller: controller));

class LearningDrawer extends StatefulWidget {
  const LearningDrawer({super.key, required this.controller});
  final AppController controller;

  /// The tab open last, for the next time the drawer opens.
  static LearningDrawerTab lastTab = LearningDrawerTab.study;

  /// Turns the drawer around [context] to [tab], as 查看全部 does.
  static void showTab(BuildContext context, LearningDrawerTab tab) =>
      context.findAncestorStateOfType<_LearningDrawerState>()?._show(tab);

  @override
  State<LearningDrawer> createState() => _LearningDrawerState();
}

class _LearningDrawerState extends State<LearningDrawer> {
  late var _tab = LearningDrawer.lastTab;

  void _show(LearningDrawerTab tab) => setState(() => _tab = LearningDrawer.lastTab = tab);

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    return ListenableBuilder(
      listenable: Listenable.merge([controller, controller.studyChanged, controller.shadowStage]),
      builder: (context, _) {
        final sections = [
          for (final s in learningDrawerSections)
            if (s.tab == _tab && (s.shown?.call(controller) ?? true)) s
        ];
        return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(Space.m, 0, Space.m, Space.s),
            child: _Tabs(
              value: _tab,
              onChanged: (tab) => setState(() => _tab = LearningDrawer.lastTab = tab),
            ),
          ),
          Expanded(
            child: AnimatedSwitcher(
              duration: Motion.of(const Duration(milliseconds: 180)),
              child: ListView(
                key: ValueKey(_tab),
                padding: const EdgeInsets.fromLTRB(Space.m, Space.xs, Space.m, Space.l),
                children: [
                  if (sections.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: Space.xl),
                      child: Text(tr('Turn on a subtitle first'),
                          textAlign: TextAlign.center,
                          style: context.text.bodySmall?.copyWith(color: context.colors.outline)),
                    ),
                  for (final (i, section) in sections.indexed) ...[
                    if (i > 0) const SizedBox(height: Space.m),
                    if (section.title?.call() case final title?)
                      Padding(
                        padding: const EdgeInsets.only(bottom: Space.s),
                        child: Text(title,
                            style: context.text.labelMedium?.copyWith(
                                color: context.colors.onSurfaceVariant,
                                fontWeight: FontWeight.w600)),
                      ),
                    section.build(context, controller),
                  ],
                ],
              ),
            ),
          ),
          if (controller.preferences.learningLegend && _tab != LearningDrawerTab.study)
            _Legend(
                onClose: () => unawaited(controller
                    .savePreferences(controller.preferences.copyWith(learningLegend: false)))),
        ]);
      },
    );
  }
}

/// Three equal segments; the chosen one lifts onto the page colour.
class _Tabs extends StatelessWidget {
  const _Tabs({required this.value, required this.onChanged});
  final LearningDrawerTab value;
  final ValueChanged<LearningDrawerTab> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    String label(LearningDrawerTab tab) => switch (tab) {
          LearningDrawerTab.study => tr('Four steps'),
          LearningDrawerTab.words => tr('Words in this video'),
          LearningDrawerTab.lines => tr('Subtitles'),
        };
    // Underlined, as both mockups have them: the chosen tab in the
    // learning green over a hairline across the drawer.
    final green = LearningStyle.learning(colors);
    return DecoratedBox(
      decoration: BoxDecoration(border: Border(bottom: BorderSide(color: colors.outlineVariant))),
      child: Row(children: [
        for (final tab in LearningDrawerTab.values)
          Expanded(
            child: Semantics(
              selected: tab == value,
              button: true,
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: () => onChanged(tab),
                child: AnimatedContainer(
                  duration: Motion.of(const Duration(milliseconds: 160)),
                  curve: Ease.curve,
                  padding: const EdgeInsets.fromLTRB(Space.xs, 10, Space.xs, 8),
                  decoration: BoxDecoration(
                    border: Border(
                        bottom: BorderSide(
                            color: tab == value ? green : Colors.transparent, width: 2.5)),
                  ),
                  child: Text(label(tab),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      textAlign: TextAlign.center,
                      style: context.text.labelLarge?.copyWith(
                          color: tab == value ? colors.onSurface : colors.onSurfaceVariant,
                          fontWeight: tab == value ? FontWeight.w700 : FontWeight.w500)),
                ),
              ),
            ),
          ),
      ]),
    );
  }
}

/// What the words' colours in the subtitles mean, until closed.
class _Legend extends StatelessWidget {
  const _Legend({required this.onClose});
  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    Widget item(String label, Color color, {bool dotted = false}) =>
        Row(mainAxisSize: MainAxisSize.min, children: [
          Container(
            width: 14,
            height: 3,
            decoration: BoxDecoration(
              color: dotted ? null : color,
              border: dotted ? Border(bottom: BorderSide(color: color, width: 1.5)) : null,
              borderRadius: BorderRadius.circular(2),
            ),
          ),
          const SizedBox(width: 5),
          Text(label, style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant)),
        ]);
    return Container(
      padding: const EdgeInsetsDirectional.fromSTEB(Space.m, Space.xs, Space.xs, Space.xs),
      decoration: BoxDecoration(border: Border(top: BorderSide(color: colors.outlineVariant))),
      child: Row(children: [
        Expanded(
          child: Wrap(spacing: Space.m, runSpacing: Space.xs, children: [
            item(tr('Being learnt'), LearningStyle.learning(colors)),
            item(tr('Above your level'), LearningStyle.hard(colors)),
            item(tr('New word'), LearningStyle.unknown(colors), dotted: true),
          ]),
        ),
        IconButton(
          tooltip: tr('Close'),
          visualDensity: VisualDensity.compact,
          iconSize: 14,
          onPressed: onClose,
          icon: Icon(AppIcons.x),
        ),
      ]),
    );
  }
}

class _StudySection extends StatelessWidget {
  const _StudySection({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final run = controller.study;
    final studying = run != null;
    final resume = controller.studyResume;
    final place = controller.studyPlace;
    void close() => unawaited(Navigator.of(context, rootNavigator: true).maybePop());
    final locked = !controller.studyAllowed && !studying;
    final step = run?.step ?? resume?.step;
    final finished = run?.done ?? false;
    final units = place?.units ?? 0;
    final unit = place?.unit ?? 0;
    // Each unit is four steps; the share of all of them gone through.
    final through = step == null || units == 0 ? 0 : unit * 4 + (finished ? 4 : step.index);
    final share = units == 0 ? 0.0 : (through / (units * 4)).clamp(0.0, 1.0);
    // In this part: passes for the two blind listens, lines for 精听 and
    // 跟读 (a line shadowed counts once it has a take).
    (int, int, bool)? countOf(StudyStep s) {
      final passes = s == StudyStep.blind || s == StudyStep.relisten;
      if (run == null) return passes ? (0, 1, true) : null;
      final passed = finished || s.index < run.step.index;
      final unitLines = run.current.last - run.current.first + 1;
      return switch (s) {
        StudyStep.blind || StudyStep.relisten => (passed ? 1 : 0, 1, true),
        StudyStep.read => passed ? (unitLines, unitLines, false) : (0, unitLines, false),
        StudyStep.shadow => run.shadowLines.isEmpty
            ? null
            : (
                run.shadowLines.where((i) => controller.hasTakeOf(run.lines[i])).length,
                run.shadowLines.length,
                false
              ),
      };
    }

    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Row(children: [
        Icon(AppIcons.graduationCap, size: 20, color: colors.onSurfaceVariant),
        const SizedBox(width: Space.s),
        Text(tr('Study this video'), style: context.text.titleSmall),
        const SizedBox(width: Space.s),
        Expanded(
            child: Text('·  ${tr('Learn it through, step by step')}',
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant))),
        if (studying)
          TextButton(
              onPressed: () => unawaited(controller.stopStudy()), child: Text(tr('Stop studying'))),
      ]),
      const SizedBox(height: Space.m),
      for (final s in StudyStep.values) ...[
        _StepCard(
          step: s,
          state: step == null
              ? _StepState.later
              : finished || s.index < step.index
                  ? _StepState.done
                  : s == step
                      ? _StepState.now
                      : _StepState.later,
          count: countOf(s),
          // Every step can be gone to while studying: the order is only
          // the one suggested.
          onTap: run != null && !finished && s != run.step
              ? () => unawaited(controller.studyGoTo(s))
              : null,
          live: run != null && s == run.step && !finished && controller.player != null
              ? _StepLive(controller: controller, run: run)
              : null,
        ),
        if (s != StudyStep.relisten) const SizedBox(height: Space.s),
      ],
      const SizedBox(height: Space.m),
      _Progress(
        label: run == null
            ? tr('Progress in this video')
            : tr(
                'This part: {0}–{1}', [studyClock(run.current.start), studyClock(run.current.end)]),
        trailing: units == 0
            ? '0%'
            : tr('Part {0} of {1} · {2}%',
                [math.min(unit + 1, units), units, (share * 100).round()]),
        value: share,
      ),
      const SizedBox(height: Space.m),
      if (locked)
        studyLockedView?.call(context, controller) ??
            Text(tr('Study mode is part of the learning pack'), style: context.text.bodySmall)
      else if (!studying)
        Row(children: [
          Expanded(
            child: FilledButton(
              style: LearningStyle.action(context),
              onPressed: () {
                close();
                unawaited(
                    resume != null ? controller.startStudy(resume: true) : controller.startStudy());
              },
              child: Text(resume != null ? tr('Go on') : tr('Start studying')),
            ),
          ),
          if (resume != null) ...[
            const SizedBox(width: Space.s),
            OutlinedButton(
              onPressed: () {
                close();
                unawaited(controller.startStudy(fromStart: true));
              },
              child: Text(tr('From the start')),
            ),
          ],
        ]),
      if (!locked && !studying && resume != null)
        Padding(
          padding: const EdgeInsets.only(top: Space.xs),
          child: Text(
            tr('Study stopped at {0}, step {1} of 4: {2}',
                [studyClock(resume.unitStart), resume.step.index + 1, studyStepName(resume.step)]),
            style: context.text.bodySmall?.copyWith(color: colors.outline),
          ),
        ),
    ]);
  }
}

/// A labelled bar, filled to [value] in the accent colour.
class _Progress extends StatelessWidget {
  const _Progress({required this.label, required this.trailing, required this.value});
  final String label;
  final String trailing;
  final double value;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    // One row, as the mockups drew it: what, the bar, how far.
    return Row(children: [
      Flexible(
          child: Text(label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant))),
      const SizedBox(width: Space.m),
      Expanded(
        child: TweenAnimationBuilder<double>(
          tween: Tween(end: value),
          duration: Motion.of(const Duration(milliseconds: 500)),
          curve: Ease.curve,
          builder: (context, v, _) => ClipRRect(
            borderRadius: BorderRadius.circular(3),
            child: LinearProgressIndicator(
                value: v,
                minHeight: 6,
                color: LearningStyle.learning(colors),
                backgroundColor: colors.onSurface.withValues(alpha: 0.10)),
          ),
        ),
      ),
      const SizedBox(width: Space.m),
      Text(trailing,
          style: context.text.labelMedium?.copyWith(
              fontWeight: FontWeight.w600, fontFeatures: const [FontFeature.tabularFigures()])),
    ]);
  }
}

enum _StepState { done, now, later }

/// Inside the running step: line by line for 精听 and 跟读 (2/6), the
/// time through the part for the two listens without subtitles.
class _StepLive extends StatelessWidget {
  const _StepLive({required this.controller, required this.run});
  final AppController controller;
  final StudyRun run;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final player = controller.player!;
    final unit = run.current;
    final style = context.text.labelSmall?.copyWith(
        color: colors.primary,
        fontWeight: FontWeight.w600,
        fontFeatures: const [FontFeature.tabularFigures()]);
    if (run.step == StudyStep.shadow) {
      final total = run.shadowLines.length;
      return Text(tr('Line {0} of {1}', [math.min(run.shadowAt + 1, total), total]), style: style);
    }
    return StreamBuilder<Duration>(
      stream: player.stream.position,
      initialData: player.state.position,
      builder: (context, snapshot) {
        final at = snapshot.data ?? Duration.zero;
        if (run.step == StudyStep.read) {
          final lines = unit.last - unit.first + 1;
          final i = (cueIndexAt(run.lines, at) - unit.first + 1).clamp(1, lines);
          return Text(tr('{0}/{1} lines', [i, lines]), style: style);
        }
        final into = at - unit.start;
        final share = unit.length.inMilliseconds == 0
            ? 0.0
            : (into.inMilliseconds / unit.length.inMilliseconds).clamp(0.0, 1.0);
        return Row(children: [
          Expanded(
            child: ClipRRect(
              borderRadius: BorderRadius.circular(2),
              child: LinearProgressIndicator(
                  value: share,
                  minHeight: 3,
                  color: colors.primary,
                  backgroundColor: colors.onSurface.withValues(alpha: 0.08)),
            ),
          ),
          const SizedBox(width: Space.s),
          Text(
              '${studyClock(into < Duration.zero ? Duration.zero : into)} / ${studyClock(unit.length)}',
              style: style),
        ]);
      },
    );
  }
}

/// One of the four steps: its number (a tick once done), what it asks,
/// and in how many of the video's parts it is done.
class _StepCard extends StatelessWidget {
  const _StepCard({required this.step, required this.state, this.count, this.live, this.onTap});
  final StudyStep step;
  final _StepState state;

  /// How much of it is done in this part, of how much, and whether in
  /// passes (else lines).
  final (int, int, bool)? count;

  /// How far into this part the step is, while it runs.
  final Widget? live;

  /// Goes to this step; null where there is nowhere to go.
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final now = state == _StepState.now;
    final done = state == _StepState.done;
    final green = LearningStyle.learning(colors);
    final detail = switch (step) {
      StudyStep.blind => tr('No subtitles, for the gist'),
      StudyStep.read => tr('With subtitles, pausing after each line'),
      StudyStep.shadow => tr('Say the hard lines along, slower'),
      StudyStep.relisten => tr('Once more without subtitles, then rate it'),
    };
    final edge = now ? green : (done ? green.withValues(alpha: 0.35) : colors.outlineVariant);
    // On the right: how much of it is done, over a short bar, then its
    // state: a tick once done, a turning ring while under way. What comes
    // later has no mark, only an outlined number: a lock would read as
    // barred or paid for, and any step may be gone to.
    final mark = done
        ? Container(
            width: 22,
            height: 22,
            decoration: BoxDecoration(color: green, shape: BoxShape.circle),
            child: Icon(AppIcons.check, size: 14, color: colors.surface),
          )
        : now
            ? SizedBox(
                width: 22,
                height: 22,
                child: Padding(
                  padding: const EdgeInsets.all(2),
                  child: CircularProgressIndicator(
                    // Turns only while the step really runs, so a still
                    // page stays still.
                    value: live != null && !Motion.reduced ? null : 0.7,
                    strokeWidth: 2.5,
                    color: green,
                    backgroundColor: green.withValues(alpha: 0.18),
                  ),
                ),
              )
            : null;
    Widget? side;
    if (count case (final a, final b, final passes) when !done) {
      side = SizedBox(
        width: 72,
        child: Column(crossAxisAlignment: CrossAxisAlignment.end, children: [
          Text(passes ? tr('{0}/{1} passes', [a, b]) : tr('{0}/{1} lines', [a, b]),
              style: context.text.labelMedium?.copyWith(
                  color: now ? colors.onSurface : colors.onSurfaceVariant,
                  fontFeatures: const [FontFeature.tabularFigures()])),
          const SizedBox(height: 6),
          ClipRRect(
            borderRadius: BorderRadius.circular(2),
            child: LinearProgressIndicator(
              value: b == 0 ? 0 : a / b,
              minHeight: 4,
              color: green,
              backgroundColor: colors.onSurface.withValues(alpha: 0.10),
            ),
          ),
        ]),
      );
    }
    final card = AnimatedContainer(
      duration: Motion.of(const Duration(milliseconds: 200)),
      curve: Ease.curve,
      padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s + 2),
      decoration: BoxDecoration(
        color: now ? green.withValues(alpha: 0.08) : colors.onSurface.withValues(alpha: 0.03),
        borderRadius: BorderRadius.circular(Radii.xl),
        border: Border.all(color: edge, width: now ? 1.5 : 1),
      ),
      child: Row(children: [
        AnimatedContainer(
          duration: Motion.of(const Duration(milliseconds: 200)),
          width: 26,
          height: 26,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: switch (state) {
              _StepState.done => green.withValues(alpha: 0.14),
              _StepState.now => green,
              _StepState.later => Colors.transparent,
            },
            border: state == _StepState.later ? Border.all(color: colors.outlineVariant) : null,
          ),
          child: Text('${step.index + 1}',
              style: context.text.labelLarge?.copyWith(
                  fontWeight: FontWeight.w700,
                  color: switch (state) {
                    _StepState.done => green,
                    _StepState.now => colors.surface,
                    _StepState.later => colors.onSurfaceVariant,
                  })),
        ),
        const SizedBox(width: Space.m),
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(studyStepName(step),
                style: context.text.bodyMedium?.copyWith(fontWeight: FontWeight.w700)),
            const SizedBox(height: 1),
            Text(detail, style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant)),
            if (live case final live?) ...[const SizedBox(height: Space.xs), live],
          ]),
        ),
        if (side != null) ...[const SizedBox(width: Space.m), side],
        if (mark != null) ...[const SizedBox(width: Space.m), mark],
      ]),
    );
    final tap = onTap;
    if (tap == null) return card;
    return Material(
      type: MaterialType.transparency,
      child: InkWell(
        onTap: tap,
        borderRadius: BorderRadius.circular(Radii.xl),
        child: card,
      ),
    );
  }
}

class _LineSection extends StatelessWidget {
  const _LineSection({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final a = controller.loopA, b = controller.loopB;
    final abLabel = b != null && a != null
        ? tr('A–B {0}–{1}', [studyClock(a), studyClock(b)])
        : a != null
            ? tr('Set B')
            : tr('A-B loop');
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      _LineWave(controller: controller),
      const SizedBox(height: Space.s),
      Wrap(spacing: Space.s, runSpacing: Space.xs, children: [
        OutlinedButton.icon(
          onPressed: () => unawaited(controller.toggleLineLoop()),
          icon: Icon(AppIcons.repeatOnce, size: 16),
          label: Text(tr('Loop this line')),
        ),
        OutlinedButton.icon(
          style: a != null
              ? OutlinedButton.styleFrom(
                  foregroundColor: colors.primary,
                  side: BorderSide(color: colors.primary.withValues(alpha: 0.6)))
              : null,
          onPressed: () => unawaited(controller.markLoop()),
          icon: Icon(AppIcons.repeat, size: 16),
          label: Text(abLabel),
        ),
        if (a != null)
          IconButton(
            tooltip: tr('Clear the loop'),
            visualDensity: VisualDensity.compact,
            onPressed: () => unawaited(controller.clearLoop()),
            icon: Icon(AppIcons.x, size: 16),
          ),
      ]),
    ]);
  }
}

/// 每句说完暂停 and 模糊翻译.
class _LineOptions extends StatelessWidget {
  const _LineOptions({required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final settings = controller.settings;
    final colors = context.colors;
    Widget toggle(String title, String detail, bool value, ValueChanged<bool> onChanged) =>
        SwitchListTile(
          dense: true,
          contentPadding: EdgeInsets.zero,
          title: Text(title),
          subtitle: Text(detail, style: TextStyle(fontSize: 11, color: colors.outline)),
          value: value,
          onChanged: onChanged,
        );
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      toggle(
          tr('Pause after each line'),
          tr('Playback pauses as each subtitle line ends.'),
          settings.pauseEachLine,
          (on) =>
              unawaited(controller.saveSettings(controller.settings.copyWith(pauseEachLine: on)))),
      toggle(tr('Blur the translation'), tr('Hover over the second subtitle or tap it to see it.'),
          settings.blurSecondary, (on) => unawaited(controller.setBlurSecondary(on))),
    ]);
  }
}

/// 本句原声 and 录音跟读: the line under the playhead drawn as the video
/// says it, the learner's take below it once recorded, and how close it
/// came. The line is read from the cache while the video is paused or
/// looping, not on every line that plays by.
class _LineWave extends StatefulWidget {
  const _LineWave({required this.controller});
  final AppController controller;

  @override
  State<_LineWave> createState() => _LineWaveState();
}

class _LineWaveState extends State<_LineWave> {
  Timer? _watch;
  SubtitleCue? _line;
  ShadowShape? _shape;
  bool _loading = false;
  int _serial = 0;
  int _takes = -1;

  AppController get _c => widget.controller;

  @override
  void initState() {
    super.initState();
    _watch = Timer.periodic(const Duration(milliseconds: 400), (_) => _check());
    _check();
  }

  @override
  void dispose() {
    _watch?.cancel();
    super.dispose();
  }

  void _check() {
    final player = _c.player;
    final lines = _c.learningLines;
    if (player == null || lines.isEmpty) return;
    final index = lineToStep(lines, player.state.position, 0);
    final line = index == null ? null : lines[index];
    final takes = _c.shadowTakeCount;
    final settled = !player.state.playing || _c.loopB != null;
    if (line == null || (line == _line && takes == _takes)) return;
    if (!settled && _shape != null && takes == _takes) return;
    if (_c.shadowStage.value == ShadowStage.recording) return;
    _line = line;
    _takes = takes;
    unawaited(_load(line));
  }

  Future<void> _load(SubtitleCue line) async {
    final serial = ++_serial;
    setState(() => _loading = true);
    final shape = await _c.lineShape(line);
    if (!mounted || serial != _serial) return;
    setState(() {
      _shape = shape;
      _loading = false;
    });
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final shape = _shape;
    final stage = _c.shadowStage.value;
    final recording = stage == ShadowStage.recording;
    final line = _line;
    if (shape == null && !recording) {
      // Nothing to draw yet: one row, as Gemini drew it, the line's sound
      // filling in once the video pauses on it.
      return Container(
        padding: const EdgeInsets.fromLTRB(Space.m, Space.s, Space.s, Space.s),
        decoration: BoxDecoration(
          color: colors.onSurface.withValues(alpha: 0.03),
          borderRadius: BorderRadius.circular(Radii.xl),
          border: Border.all(color: colors.outlineVariant),
        ),
        child: Row(children: [
          Icon(AppIcons.waveform, size: 16, color: colors.onSurfaceVariant),
          const SizedBox(width: Space.s),
          Text(tr('This line as said'), style: context.text.labelLarge),
          const SizedBox(width: Space.s),
          Expanded(
            child: _loading
                ? const LinearProgressIndicator(minHeight: 2)
                : Text(tr('Pause on a line to see its sound'),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.labelSmall?.copyWith(color: colors.outline)),
          ),
          const SizedBox(width: Space.s),
          OutlinedButton.icon(
            style: OutlinedButton.styleFrom(visualDensity: VisualDensity.compact),
            onPressed: () => unawaited(_c.toggleShadowing()),
            icon: Icon(AppIcons.microphoneStage, size: 16),
            label: Text(tr('Record yourself')),
          ),
        ]),
      );
    }
    return Container(
      padding: const EdgeInsets.all(Space.m),
      decoration: BoxDecoration(
        color: colors.surface,
        borderRadius: BorderRadius.circular(Radii.l),
        border: Border.all(color: colors.outlineVariant),
      ),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          Icon(AppIcons.waveform, size: 16, color: colors.onSurfaceVariant),
          const SizedBox(width: Space.s),
          Expanded(child: Text(tr('This line as said'), style: context.text.labelLarge)),
          if (shape != null && shape.hasTake) _Verdict(shape: shape),
        ]),
        if (line != null) ...[
          const SizedBox(height: Space.xs),
          Text(line.text.replaceAll('\n', ' '),
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
        ],
        const SizedBox(height: Space.s),
        SizedBox(
          height: 44,
          child: shape == null
              ? Center(
                  child: _loading
                      ? const LinearProgressIndicator(minHeight: 2)
                      : Text(tr('Pause on a line to see its sound'),
                          style: context.text.labelSmall?.copyWith(color: colors.outline)))
              : _Wave(
                  peaks: shape.original,
                  pitch: shape.originalPitch,
                  color: colors.onSurfaceVariant.withValues(alpha: 0.45),
                  line: colors.onSurface.withValues(alpha: 0.8)),
        ),
        if (shape != null && shape.hasTake) ...[
          const SizedBox(height: Space.xs),
          Text(tr('Your take'),
              style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant)),
          const SizedBox(height: Space.xxs),
          SizedBox(
            height: 44,
            child: _Wave(
                peaks: shape.take,
                pitch: shape.takePitch,
                color: colors.primary.withValues(alpha: 0.35),
                line: colors.primary),
          ),
          if (shape.incomplete)
            Padding(
              padding: const EdgeInsets.only(top: Space.s),
              child: Text(
                  tr('Can’t compare this take reliably: too much of the line is missing or too quiet. Record it again.'),
                  style: context.text.bodySmall?.copyWith(color: LearningStyle.hard(colors))),
            )
          else if (shape.notes.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(top: Space.s),
              child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                for (final part in const ['pitch', 'rhythm', 'length'])
                  if (shape.notes[part] case final note?)
                    _Note(
                        part: part,
                        note: note,
                        fit: switch (part) {
                          'pitch' => shape.pitch,
                          'rhythm' => shape.rhythm,
                          _ => shape.speed,
                        }),
              ]),
            ),
        ],
        const SizedBox(height: Space.s),
        Row(children: [
          Expanded(
            child: FilledButton.icon(
              style: recording
                  ? FilledButton.styleFrom(
                      backgroundColor: colors.error, foregroundColor: colors.onError)
                  : LearningStyle.soft(context),
              onPressed: () => unawaited(_c.toggleShadowing()),
              icon: Icon(recording ? AppIcons.stop : AppIcons.microphoneStage, size: 16),
              label: Text(recording ? tr('Stop recording') : tr('Record yourself')),
            ),
          ),
          if (line != null && _c.hasTakeOf(line)) ...[
            const SizedBox(width: Space.s),
            OutlinedButton.icon(
              onPressed: stage == ShadowStage.idle
                  ? () => unawaited(_c.compareShadowing(line))
                  : () => unawaited(_c.toggleShadowing()),
              icon: Icon(stage == ShadowStage.idle ? AppIcons.playFill : AppIcons.stop, size: 16),
              label: Text(tr('Compare')),
            ),
          ],
        ]),
      ]),
    );
  }
}

/// One part of what to work on after a take: in words, with a tick when
/// it is close to the original.
class _Note extends StatelessWidget {
  const _Note({required this.part, required this.note, this.fit});
  final String part;
  final String note;

  /// How closely it fits, 0 to 100, drawn as a bar without its number:
  /// the scale is not calibrated against listeners yet.
  final int? fit;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final close = note == 'close';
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
    return Padding(
      padding: const EdgeInsets.only(top: Space.xxs),
      child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Padding(
          padding: const EdgeInsets.only(top: 2),
          child: close
              ? Icon(AppIcons.check, size: 14, color: LearningStyle.learning(colors))
              : Container(
                  width: 8,
                  height: 8,
                  margin: const EdgeInsets.all(3),
                  decoration:
                      BoxDecoration(color: LearningStyle.hard(colors), shape: BoxShape.circle)),
        ),
        const SizedBox(width: Space.s),
        Expanded(child: Text(text, style: context.text.bodySmall)),
        if (fit case final fit?) ...[
          const SizedBox(width: Space.s),
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: SizedBox(
              width: 48,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(2),
                child: LinearProgressIndicator(
                    value: fit / 100,
                    minHeight: 4,
                    color: close ? LearningStyle.learning(colors) : LearningStyle.hard(colors),
                    backgroundColor: colors.onSurface.withValues(alpha: 0.08)),
              ),
            ),
          ),
        ],
      ]),
    );
  }
}

/// The take in one of three words (很像 / 接近 / 再练练), not a number.
class _Verdict extends StatelessWidget {
  const _Verdict({required this.shape});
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
            ? StateChip(tr('Close'), color: LearningStyle.hard(colors))
            : StateChip(tr('Keep practising'), color: colors.onSurfaceVariant);
  }
}

/// Loudness as bars mirrored about the middle, and the pitch over them.
class _Wave extends StatelessWidget {
  const _Wave({required this.peaks, required this.pitch, required this.color, required this.line});
  final List<double> peaks;
  final List<double?> pitch;
  final Color color;
  final Color line;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
        tween: Tween(begin: 0, end: 1),
        duration: Motion.of(const Duration(milliseconds: 400)),
        curve: Ease.curve,
        builder: (context, grown, _) => CustomPaint(
          size: Size.infinite,
          painter: _WavePainter(peaks, pitch, color, line, grown),
        ),
      );
}

class _WavePainter extends CustomPainter {
  _WavePainter(this.peaks, this.pitch, this.color, this.line, this.grown);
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
  bool shouldRepaint(_WavePainter old) =>
      old.peaks != peaks || old.grown != grown || old.color != color || old.line != line;
}

/// The handle on the player's edge that opens the learning drawer.
class LearningDrawerHandle extends StatelessWidget {
  const LearningDrawerHandle({super.key, required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    if (!controller.learningOn) return const SizedBox.shrink();
    return Tooltip(
      message: tr('Learning'),
      child: Material(
        color: const Color(0x99000000),
        borderRadius: const BorderRadiusDirectional.horizontal(start: Radius.circular(10))
            .resolve(Directionality.of(context)),
        child: InkWell(
          borderRadius: const BorderRadiusDirectional.horizontal(start: Radius.circular(10))
              .resolve(Directionality.of(context)),
          onTap: () => unawaited(showLearningDrawer(context, controller)),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 12),
            child: Column(mainAxisSize: MainAxisSize.min, children: [
              Icon(AppIcons.graduationCap, size: 20, color: Colors.white),
              const SizedBox(height: 4),
              Icon(AppIcons.caretLeft, size: 12, color: Colors.white70),
            ]),
          ),
        ),
      ),
    );
  }
}
