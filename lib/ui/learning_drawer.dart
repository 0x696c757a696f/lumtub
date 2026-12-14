import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../device.dart';
import '../l10n/l10n.dart';
import '../line_pause.dart';
import '../shadowing.dart';
import '../study_flow.dart';
import '../subtitle_cues.dart';
import 'app_icons.dart';
import 'close_route.dart';
import 'common.dart';
import 'haptics.dart';
import 'learning/learning_style.dart';
import 'learning/shadow_parts.dart';
import 'motion.dart';
import 'player_panel.dart';
import 'select_builder.dart';
import 'study_bar.dart';
import 'theme.dart';

/// The learning drawer's three tabs: 精学四步, 本视频生词, 字幕.
enum LearningDrawerTab { study, words, lines }

/// One part of the learning drawer: built in [order] (lower first) on its
/// [tab], under [title] when there is one. [shown] leaves it out for
/// videos it has nothing for.
class LearningDrawerSection {
  const LearningDrawerSection({
    required this.id,
    required this.order,
    required this.build,
    this.tab = LearningDrawerTab.study,
    this.title,
    this.shown,
  });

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
    build: (context, c) => _StudySection(controller: c),
  ),
  'lines': LearningDrawerSection(
    id: 'lines',
    order: 20,
    title: () => tr('This line'),
    build: (context, c) => _LineSection(controller: c),
  ),
  // Kept off the 精学 tab so the four steps and current line stay calm.
  'line-options': LearningDrawerSection(
    id: 'line-options',
    order: 90,
    tab: LearningDrawerTab.lines,
    title: () => tr('While watching'),
    build: (context, c) => _LineOptions(controller: c),
  ),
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
Future<void> showLearningDrawer(BuildContext context, AppController controller) => showPlayerPanel(
      context,
      title: tr('Learning'),
      width: Device.tv ? 460 : 400,
      builder: (context) => LearningDrawer(controller: controller),
    );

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

  void _show(LearningDrawerTab tab) {
    if (_tab == tab) return;
    Haptics.select();
    setState(() => _tab = LearningDrawer.lastTab = tab);
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    final tv = Device.tv;
    return ListenableBuilder(
      listenable: Listenable.merge([controller, controller.studyChanged, controller.shadowStage]),
      builder: (context, _) {
        final sections = [
          for (final s in learningDrawerSections)
            if (s.tab == _tab && (s.shown?.call(controller) ?? true)) s,
        ];
        return FocusTraversalGroup(
          policy: ReadingOrderTraversalPolicy(),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Padding(
                padding: EdgeInsets.fromLTRB(
                  tv ? Space.l : Space.m,
                  0,
                  tv ? Space.l : Space.m,
                  Space.s,
                ),
                child: FocusTraversalGroup(
                  policy: ReadingOrderTraversalPolicy(),
                  child: _Tabs(value: _tab, onChanged: _show),
                ),
              ),
              Expanded(
                child: AnimatedSwitcher(
                  duration: learningMotion(context, 180),
                  child: ListView(
                    key: ValueKey(_tab),
                    padding: EdgeInsets.fromLTRB(
                      tv ? Space.l : Space.m,
                      Space.xs,
                      tv ? Space.l : Space.m,
                      Space.xl,
                    ),
                    children: [
                      if (sections.isEmpty)
                        Padding(
                          padding: const EdgeInsets.symmetric(vertical: Space.xl),
                          child: Text(
                            tr('Turn on a subtitle first'),
                            textAlign: TextAlign.center,
                            style: context.text.bodySmall?.copyWith(color: context.colors.outline),
                          ),
                        ),
                      for (final (i, section) in sections.indexed) ...[
                        if (i > 0) const SizedBox(height: Space.l),
                        if (section.title?.call() case final title?)
                          Padding(
                            padding: const EdgeInsets.only(bottom: Space.s),
                            child: Semantics(
                              header: true,
                              child: Text(
                                title,
                                style: context.text.labelMedium?.copyWith(
                                  color: context.colors.onSurfaceVariant,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                          ),
                        section.build(context, controller),
                      ],
                    ],
                  ),
                ),
              ),
              if (controller.preferences.learningLegend && _tab != LearningDrawerTab.study)
                _Legend(
                  onClose: () => unawaited(
                    controller.savePreferences(
                      controller.preferences.copyWith(learningLegend: false),
                    ),
                  ),
                ),
            ],
          ),
        );
      },
    );
  }
}

/// Three equal focusable tabs with an underline in the learning accent,
/// supporting keyboard Tab and TV D-pad traversal.
class _Tabs extends StatelessWidget {
  const _Tabs({required this.value, required this.onChanged});

  final LearningDrawerTab value;
  final ValueChanged<LearningDrawerTab> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final green = LearningStyle.learning(colors);

    String label(LearningDrawerTab tab) => switch (tab) {
          LearningDrawerTab.study => tr('Four steps'),
          LearningDrawerTab.words => tr('Words in this video'),
          LearningDrawerTab.lines => tr('Subtitles'),
        };

    return DecoratedBox(
      decoration: BoxDecoration(border: Border(bottom: BorderSide(color: colors.outlineVariant))),
      child: Row(
        children: [
          for (final tab in LearningDrawerTab.values)
            Expanded(
              child: _DrawerTabButton(
                label: label(tab),
                selected: tab == value,
                accent: green,
                tv: tv,
                onTap: () => onChanged(tab),
              ),
            ),
        ],
      ),
    );
  }
}

class _DrawerTabButton extends StatefulWidget {
  const _DrawerTabButton({
    required this.label,
    required this.selected,
    required this.accent,
    required this.tv,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final Color accent;
  final bool tv;
  final VoidCallback onTap;

  @override
  State<_DrawerTabButton> createState() => _DrawerTabButtonState();
}

class _DrawerTabButtonState extends State<_DrawerTabButton> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final ring = focusRingColor(colors);
    return Semantics(
      selected: widget.selected,
      button: true,
      label: widget.label,
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: widget.onTap,
          onFocusChange: (focused) => setState(() => _focused = focused),
          borderRadius: context.controlRadius,
          child: AnimatedContainer(
            duration: learningMotion(context, 180),
            curve: Curves.easeOutCubic,
            constraints: BoxConstraints(minHeight: widget.tv ? 48 : 40),
            alignment: Alignment.center,
            padding: const EdgeInsets.symmetric(horizontal: Space.xs, vertical: Space.s),
            decoration: BoxDecoration(
              border: _focused
                  ? Border.all(color: ring, width: widget.tv ? 3 : 2)
                  : Border(
                      bottom: BorderSide(
                        color: widget.selected ? widget.accent : Colors.transparent,
                        width: 2.5,
                      ),
                    ),
              borderRadius: _focused ? context.controlRadius : null,
            ),
            child: Text(
              widget.label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              textAlign: TextAlign.center,
              style: (widget.tv ? context.text.titleSmall : context.text.labelLarge)?.copyWith(
                color: widget.selected ? colors.onSurface : colors.onSurfaceVariant,
                fontWeight: widget.selected ? FontWeight.w700 : FontWeight.w500,
              ),
            ),
          ),
        ),
      ),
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
    Widget item(String label, Color color, {bool dotted = false}) => Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            ExcludeSemantics(
              child: Container(
                width: 14,
                height: 3,
                decoration: BoxDecoration(
                  color: dotted ? null : color,
                  border: dotted ? Border(bottom: BorderSide(color: color, width: 1.5)) : null,
                  borderRadius: BorderRadius.circular(Radii.xs),
                ),
              ),
            ),
            const SizedBox(width: Space.xs),
            Text(label, style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant)),
          ],
        );

    return Container(
      padding: const EdgeInsetsDirectional.fromSTEB(Space.m, Space.xs, Space.xs, Space.xs),
      decoration: BoxDecoration(border: Border(top: BorderSide(color: colors.outlineVariant))),
      child: Row(
        children: [
          Expanded(
            child: Wrap(
              spacing: Space.m,
              runSpacing: Space.xs,
              children: [
                item(tr('Being learnt'), LearningStyle.learning(colors)),
                item(tr('Above your level'), LearningStyle.hard(colors)),
                item(tr('New word'), LearningStyle.unknown(colors), dotted: true),
              ],
            ),
          ),
          IconButton(
            tooltip: tr('Close'),
            visualDensity: VisualDensity.compact,
            iconSize: 16,
            onPressed: onClose,
            icon: Icon(AppIcons.x),
          ),
        ],
      ),
    );
  }
}

class _StudySection extends StatelessWidget {
  const _StudySection({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final run = controller.study;
    final studying = run != null;
    final resume = controller.studyResume;
    final place = controller.studyPlace;
    void close() => closeRoute(context);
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
                false,
              ),
      };
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Icon(AppIcons.graduationCap, size: tv ? 22 : 20, color: colors.primary),
            const SizedBox(width: Space.s),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Semantics(
                    header: true,
                    child: Text(
                      tr('Study this video'),
                      style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ),
                  Text(
                    tr('Learn it through, step by step'),
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                  ),
                ],
              ),
            ),
            if (studying)
              TextButton(
                onPressed: () => unawaited(controller.stopStudy()),
                child: Text(tr('Stop studying')),
              ),
          ],
        ),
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
        const SizedBox(height: Space.l),
        _Progress(
          label: run == null
              ? tr('Progress in this video')
              : tr(
                  'This part: {0}–{1}',
                  [studyClock(run.current.start), studyClock(run.current.end)],
                ),
          trailing: units == 0
              ? '0%'
              : tr(
                  'Part {0} of {1} · {2}%',
                  [math.min(unit + 1, units), units, (share * 100).round()],
                ),
          value: share,
        ),
        const SizedBox(height: Space.m),
        if (locked)
          studyLockedView?.call(context, controller) ??
              Text(tr('Study mode is part of the learning pack'), style: context.text.bodySmall)
        else if (!studying)
          Wrap(
            spacing: Space.s,
            runSpacing: Space.s,
            children: [
              LearningFocusFrame(
                child: FilledButton(
                  style: LearningStyle.action(context).copyWith(
                    minimumSize: WidgetStatePropertyAll(Size(0, tv ? 50 : 44)),
                  ),
                  onPressed: () {
                    close();
                    unawaited(
                      resume != null
                          ? controller.startStudy(resume: true)
                          : controller.startStudy(),
                    );
                  },
                  child: Text(resume != null ? tr('Go on') : tr('Start studying')),
                ),
              ),
              if (resume != null)
                LearningFocusFrame(
                  child: OutlinedButton(
                    style: OutlinedButton.styleFrom(minimumSize: Size(0, tv ? 50 : 44)),
                    onPressed: () {
                      close();
                      unawaited(controller.startStudy(fromStart: true));
                    },
                    child: Text(tr('From the start')),
                  ),
                ),
            ],
          ),
        if (!locked && !studying && resume != null)
          Padding(
            padding: const EdgeInsets.only(top: Space.s),
            child: Text(
              tr(
                'Study stopped at {0}, step {1} of 4: {2}',
                [studyClock(resume.unitStart), resume.step.index + 1, studyStepName(resume.step)],
              ),
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
          ),
      ],
    );
  }
}

/// Two-line progress bar so enlarged text never squashes the track.
class _Progress extends StatelessWidget {
  const _Progress({required this.label, required this.trailing, required this.value});

  final String label;
  final String trailing;
  final double value;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      label: '$label $trailing',
      child: ExcludeSemantics(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(
                    label,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant),
                  ),
                ),
                const SizedBox(width: Space.s),
                Text(
                  trailing,
                  style: context.text.labelMedium?.copyWith(
                    fontWeight: FontWeight.w600,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ],
            ),
            const SizedBox(height: Space.xs),
            TweenAnimationBuilder<double>(
              tween: Tween(end: value),
              duration: learningMotion(context, 260),
              curve: Curves.easeOutCubic,
              builder: (context, v, _) => ClipRRect(
                borderRadius: BorderRadius.circular(Radii.xs),
                child: LinearProgressIndicator(
                  value: v,
                  minHeight: 6,
                  color: LearningStyle.learning(colors),
                  backgroundColor: colors.onSurface.withValues(alpha: 0.10),
                ),
              ),
            ),
          ],
        ),
      ),
    );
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
      fontFeatures: const [FontFeature.tabularFigures()],
    );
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
        return Row(
          children: [
            Expanded(
              child: ClipRRect(
                borderRadius: BorderRadius.circular(Radii.xs),
                child: LinearProgressIndicator(
                  value: share,
                  minHeight: 3,
                  color: colors.primary,
                  backgroundColor: colors.onSurface.withValues(alpha: 0.08),
                ),
              ),
            ),
            const SizedBox(width: Space.s),
            Text(
              '${studyClock(into < Duration.zero ? Duration.zero : into)} / ${studyClock(unit.length)}',
              style: style,
            ),
          ],
        );
      },
    );
  }
}

/// One of the four steps: its number (a tick once done), what it asks,
/// and how much of the current part is complete.
class _StepCard extends StatelessWidget {
  const _StepCard({
    required this.step,
    required this.state,
    this.count,
    this.live,
    this.onTap,
  });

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
    final tv = Device.tv;
    final largeText = textGrowth(context) > 1.3;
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
    final noAnim = Motion.reduced || MediaQuery.disableAnimationsOf(context);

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
                  padding: const EdgeInsets.all(Space.xxs),
                  child: CircularProgressIndicator(
                    // Turns only while the step really runs and motion is enabled.
                    value: live != null && !noAnim ? null : 0.7,
                    strokeWidth: 2.5,
                    color: green,
                    backgroundColor: green.withValues(alpha: 0.18),
                  ),
                ),
              )
            : null;

    Widget? progress;
    if (count case (final a, final b, final passes) when !done) {
      final countText = passes ? tr('{0}/{1} passes', [a, b]) : tr('{0}/{1} lines', [a, b]);
      progress = Column(
        crossAxisAlignment: largeText ? CrossAxisAlignment.start : CrossAxisAlignment.end,
        children: [
          Text(
            countText,
            style: context.text.labelMedium?.copyWith(
              color: now ? colors.onSurface : colors.onSurfaceVariant,
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
          const SizedBox(height: Space.xs),
          ClipRRect(
            borderRadius: BorderRadius.circular(Radii.xs),
            child: LinearProgressIndicator(
              value: b == 0 ? 0 : a / b,
              minHeight: 4,
              color: green,
              backgroundColor: colors.onSurface.withValues(alpha: 0.10),
            ),
          ),
        ],
      );
    }

    final semanticState = done
        ? tr('Done')
        : now
            ? tr('In progress')
            : '';

    final card = AnimatedContainer(
      duration: learningMotion(context, 200),
      curve: Curves.easeOutCubic,
      padding: EdgeInsets.symmetric(horizontal: Space.m, vertical: tv ? Space.m : Space.s + 2),
      decoration: BoxDecoration(
        color: now ? green.withValues(alpha: 0.08) : colors.surfaceContainerLow,
        borderRadius: context.cardRadius,
        border: Border.all(color: edge, width: now ? 1.5 : 1),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: const EdgeInsets.only(top: Space.xxs),
            child: AnimatedContainer(
              duration: learningMotion(context, 200),
              width: tv ? 30 : 26,
              height: tv ? 30 : 26,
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
              child: Text(
                '${step.index + 1}',
                style: context.text.labelLarge?.copyWith(
                  fontWeight: FontWeight.w700,
                  color: switch (state) {
                    _StepState.done => green,
                    _StepState.now => colors.surface,
                    _StepState.later => colors.onSurfaceVariant,
                  },
                ),
              ),
            ),
          ),
          const SizedBox(width: Space.m),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  studyStepName(step),
                  style: (tv ? context.text.titleSmall : context.text.bodyMedium)?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(height: Space.xxs),
                Text(
                  detail,
                  style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                ),
                if (live case final live?) ...[const SizedBox(height: Space.xs), live],
                if (largeText && progress != null) ...[
                  const SizedBox(height: Space.s),
                  progress,
                ],
              ],
            ),
          ),
          if (!largeText && progress != null) ...[
            const SizedBox(width: Space.m),
            SizedBox(width: 76, child: progress),
          ],
          if (mark != null) ...[
            const SizedBox(width: Space.s),
            Padding(padding: const EdgeInsets.only(top: Space.xxs), child: mark),
          ],
        ],
      ),
    );

    final tap = onTap;
    final wrapped = Semantics(
      button: tap != null,
      selected: now,
      label: '${step.index + 1}. ${studyStepName(step)}, $detail'
          '${semanticState.isEmpty ? '' : ', $semanticState'}',
      child: tap == null
          ? card
          : LearningFocusFrame(
              radius: context.cardRadius,
              child: Material(
                type: MaterialType.transparency,
                child: InkWell(
                  onTap: tap,
                  borderRadius: context.cardRadius,
                  child: card,
                ),
              ),
            ),
    );
    return wrapped;
  }
}

class _LineSection extends StatelessWidget {
  const _LineSection({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = Device.tv;
    final a = controller.loopA;
    final b = controller.loopB;
    final abLabel = b != null && a != null
        ? tr('A–B {0}–{1}', [studyClock(a), studyClock(b)])
        : a != null
            ? tr('Set B')
            : tr('A-B loop');

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _LineWave(controller: controller),
        const SizedBox(height: Space.s),
        Wrap(
          spacing: Space.s,
          runSpacing: Space.s,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            LearningFocusFrame(
              child: OutlinedButton.icon(
                style: tv ? OutlinedButton.styleFrom(minimumSize: const Size(0, 48)) : null,
                onPressed: () => unawaited(controller.toggleLineLoop()),
                icon: Icon(AppIcons.repeatOnce, size: tv ? 20 : 16),
                label: Text(tr('Loop this line')),
              ),
            ),
            LearningFocusFrame(
              child: OutlinedButton.icon(
                style: OutlinedButton.styleFrom(
                  minimumSize: tv ? const Size(0, 48) : null,
                  foregroundColor: a != null ? colors.primary : null,
                  side: a != null ? BorderSide(color: colors.primary.withValues(alpha: 0.6)) : null,
                ),
                onPressed: () => unawaited(controller.markLoop()),
                icon: Icon(AppIcons.repeat, size: tv ? 20 : 16),
                label: Text(abLabel),
              ),
            ),
            if (a != null)
              LearningFocusFrame(
                child: IconButton(
                  tooltip: tr('Clear the loop'),
                  visualDensity: VisualDensity.compact,
                  onPressed: () => unawaited(controller.clearLoop()),
                  icon: Icon(AppIcons.x, size: 18),
                ),
              ),
          ],
        ),
      ],
    );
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
          dense: !Device.tv,
          contentPadding: EdgeInsets.zero,
          title: Text(title),
          subtitle: Text(
            detail,
            style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
          ),
          value: value,
          onChanged: onChanged,
        );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        toggle(
          tr('Pause after each line'),
          tr('Playback pauses as each subtitle line ends.'),
          settings.pauseEachLine,
          (on) => unawaited(
            controller.saveSettings(controller.settings.copyWith(pauseEachLine: on)),
          ),
        ),
        toggle(
          tr('Blur the translation'),
          tr('Hover over the second subtitle or tap it to see it.'),
          settings.blurSecondary,
          (on) => unawaited(controller.setBlurSecondary(on)),
        ),
        // Once a dictionary is in, the word aids are switched here too.
        ListenableBuilder(
          listenable: controller.learning,
          builder: (context, _) {
            final learning = controller.learning;
            if (!controller.learningOn || !learning.anyDictionary) return const SizedBox.shrink();
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                toggle(
                  tr('Pinyin and kana'),
                  tr('Above each Chinese or Japanese word. Tap any word to look it up.'),
                  learning.showPinyin,
                  (on) => unawaited(learning.setShowPinyin(on)),
                ),
                if (learning.unlocked)
                  toggle(
                    tr('Hard words only'),
                    tr(
                      'Only the words you may miss by ear are shown; the others wait as gaps you can tap.',
                    ),
                    learning.hardWordsOnly,
                    (on) => unawaited(learning.setHardWordsOnly(on)),
                  ),
              ],
            );
          },
        ),
      ],
    );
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
    final tv = Device.tv;
    final shape = _shape;
    final stage = _c.shadowStage.value;
    final recording = stage == ShadowStage.recording;
    final line = _line;

    if (shape == null && !recording) {
      // Compact idle strip that stacks cleanly when enlarged text would crowd it.
      final recordButton = LearningFocusFrame(
        child: OutlinedButton.icon(
          style: OutlinedButton.styleFrom(
            visualDensity: tv ? VisualDensity.standard : VisualDensity.compact,
            minimumSize: tv ? const Size(0, 48) : null,
          ),
          onPressed: () => unawaited(_c.toggleShadowing()),
          icon: Icon(AppIcons.microphoneStage, size: tv ? 20 : 16),
          label: Text(tr('Record yourself')),
        ),
      );
      return Container(
        padding: const EdgeInsets.all(Space.m),
        decoration: BoxDecoration(
          color: colors.surfaceContainerLow,
          borderRadius: context.cardRadius,
          border: Border.all(color: colors.outlineVariant),
        ),
        child: LayoutBuilder(
          builder: (context, box) {
            // Stacked once the button would leave the title less than about
            // ten characters: long translations of 录音跟读 need it too.
            final label = TextPainter(
              text: TextSpan(
                  text: tr('Record yourself'), style: Theme.of(context).textTheme.labelLarge),
              textDirection: Directionality.of(context),
              textScaler: MediaQuery.textScalerOf(context),
              maxLines: 1,
            )..layout();
            final button = label.width + (tv ? 20 : 16) + 48;
            label.dispose();
            final stack = box.maxWidth - button - 16 - Space.s * 2 < 150 * textGrowth(context);
            final header = Row(
              children: [
                Icon(AppIcons.waveform, size: 16, color: colors.onSurfaceVariant),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(tr('This line as said'), style: context.text.labelLarge),
                      const SizedBox(height: Space.xxs),
                      if (_loading)
                        const LinearProgressIndicator(minHeight: 2)
                      else
                        Text(
                          tr('Pause on a line to see its sound'),
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                        ),
                    ],
                  ),
                ),
                if (!stack) ...[const SizedBox(width: Space.s), recordButton],
              ],
            );
            if (!stack) return header;
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                header,
                const SizedBox(height: Space.s),
                recordButton,
              ],
            );
          },
        ),
      );
    }

    return Container(
      padding: const EdgeInsets.all(Space.m),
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
              Icon(AppIcons.waveform, size: 16, color: colors.onSurfaceVariant),
              const SizedBox(width: Space.s),
              Expanded(child: Text(tr('This line as said'), style: context.text.labelLarge)),
              if (shape != null && shape.hasTake) ShadowVerdict(shape: shape),
            ],
          ),
          if (line != null) ...[
            const SizedBox(height: Space.xs),
            Text(
              line.text.replaceAll('\n', ' '),
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
            ),
          ],
          const SizedBox(height: Space.s),
          ExcludeSemantics(
            child: SizedBox(
              height: 44,
              child: shape == null
                  ? Center(
                      child: _loading
                          ? const LinearProgressIndicator(minHeight: 2)
                          : Text(
                              tr('Pause on a line to see its sound'),
                              style: context.text.labelSmall?.copyWith(color: colors.outline),
                            ),
                    )
                  : ShadowWave(
                      peaks: shape.original,
                      pitch: shape.originalPitch,
                      color: colors.onSurfaceVariant.withValues(alpha: 0.45),
                      line: colors.onSurface.withValues(alpha: 0.8),
                    ),
            ),
          ),
          if (shape != null && shape.hasTake) ...[
            const SizedBox(height: Space.xs),
            Text(
              tr('Your take'),
              style: context.text.labelSmall?.copyWith(color: colors.onSurfaceVariant),
            ),
            const SizedBox(height: Space.xxs),
            ExcludeSemantics(
              child: SizedBox(
                height: 44,
                child: ShadowWave(
                  peaks: shape.take,
                  pitch: shape.takePitch,
                  color: colors.primary.withValues(alpha: 0.35),
                  line: colors.primary,
                ),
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
          const SizedBox(height: Space.m),
          Wrap(
            spacing: Space.s,
            runSpacing: Space.s,
            children: [
              LearningFocusFrame(
                child: FilledButton.icon(
                  style: (recording
                          ? FilledButton.styleFrom(
                              backgroundColor: colors.error,
                              foregroundColor: colors.onError,
                            )
                          : LearningStyle.soft(context))
                      .copyWith(
                    minimumSize: tv ? const WidgetStatePropertyAll(Size(0, 48)) : null,
                  ),
                  onPressed: () => unawaited(_c.toggleShadowing()),
                  icon: Icon(recording ? AppIcons.stop : AppIcons.microphoneStage, size: 16),
                  label: Text(recording ? tr('Stop recording') : tr('Record yourself')),
                ),
              ),
              if (line != null && _c.hasTakeOf(line))
                LearningFocusFrame(
                  child: OutlinedButton.icon(
                    style: tv ? OutlinedButton.styleFrom(minimumSize: const Size(0, 48)) : null,
                    onPressed: stage == ShadowStage.idle
                        ? () => unawaited(_c.compareShadowing(line))
                        : () => unawaited(_c.toggleShadowing()),
                    icon: Icon(stage == ShadowStage.idle ? AppIcons.playFill : AppIcons.stop,
                        size: 16),
                    label: Text(tr('Compare')),
                  ),
                ),
            ],
          ),
        ],
      ),
    );
  }
}

/// The handle on the player's edge that opens the learning drawer.
class LearningDrawerHandle extends StatelessWidget {
  const LearningDrawerHandle({super.key, required this.controller});

  final AppController controller;

  /// Built again when learning mode is turned on or off, also from
  /// Settings opened over the player, which does not rebuild the controls.
  @override
  Widget build(BuildContext context) => SelectBuilder(
      listenable: controller,
      select: () => controller.learningOn,
      builder: (context, on, _) => on ? _handle(context) : const SizedBox.shrink());

  Widget _handle(BuildContext context) {
    final tv = Device.tv;
    final radius = const BorderRadiusDirectional.horizontal(
      start: Radius.circular(Radii.xl),
    ).resolve(Directionality.of(context));

    return Tooltip(
      message: tr('Learning'),
      child: LearningFocusFrame(
        radius: radius,
        child: Semantics(
          button: true,
          label: tr('Learning'),
          child: Material(
            color: const Color(0xA6000000),
            borderRadius: radius,
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              borderRadius: radius,
              onTap: () => unawaited(showLearningDrawer(context, controller)),
              child: Padding(
                padding: EdgeInsets.symmetric(
                  horizontal: tv ? Space.s : Space.xs + 2,
                  vertical: tv ? Space.l : Space.m,
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(AppIcons.graduationCap, size: tv ? 24 : 20, color: Colors.white),
                    const SizedBox(height: Space.xs),
                    Icon(AppIcons.caretLeft, size: tv ? 16 : 12, color: Colors.white70),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
