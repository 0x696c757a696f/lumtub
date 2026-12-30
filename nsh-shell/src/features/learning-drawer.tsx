// The learning drawer (lib/ui/learning_drawer.dart): the panel beside the
// video, three tabs deep: the four steps of studying it with the line now
// and its sound, the words it holds and the vocabulary book, and the key
// lines and how the subtitles behave while watching.
import {
  cleanup,
  computed,
  fontScale,
  type JSX,
  resource,
  Scroll,
  signal,
  Text,
  untracked,
  View,
  type ScrollRef,
} from 'nsh';
import {
  type LineSpan,
  Shadow,
  type ShadowShape,
  Study,
  VideoWords,
  WordCards,
} from 'lumtub-native';
import {felt, tick} from '../app/haptics';
import {tr} from '../app/l10n';
import {learningState} from '../app/learning';
import {unseen} from '../app/page-away';
import {learningLegend, useSwitch} from '../app/preferences';
import {tv} from '../app/tv';
import {
  smoothWheel,
  Button,
  Icon,
  Meter,
  moving,
  onPage,
  Pressable,
  ProgressBar,
  RippleButton,
  ShadowShapes,
  ShadowVerdict,
  space,
  STATE_LAYER,
  tint,
  type,
} from '../ui';
import {
  Dictionary,
  KeyLines,
  Quiet,
  StudyLocked,
  StudyPreview,
  Understanding,
  Vocabulary,
  WatchingOptions,
} from './learning-drawer-words';
import {PlayerPanel} from './panel-parts';
import {type LearningStudy, studyClock} from './study';
import {STEP_NAMES, stoppedAt} from './study-bar';

type Tab = 'study' | 'words' | 'lines';
/** The tab open last, for the next time the drawer opens. */
const tab = signal<Tab>('study');

/** The panel's width (`showLearningDrawer`), and a TV's. */
const WIDTH = 400;
const TV_WIDTH = 460;
/** How often the line under the playhead is looked at, in ms. */
const WATCHING = 400;
/** The lines a sample for the dictionary the subtitles need holds. */
const SAMPLE = 40;
/** The text size from which a step's count stands under its words. */
const LARGE_TEXT = 1.3;
/** The least room the words beside the record button have. */
const LINE_TITLE = 150;
/** The height of the main buttons of the study. */
const START = 44;

export interface LearningDrawerProps {
  study: LearningStudy;
  id: string;
  live: boolean;
  /** Seconds into the video, whether it plays, and whether the line loops (an A-B loop is set). */
  position: number;
  playing: boolean;
  looping: boolean;
  loopA: number | null;
  loopB: number | null;
  onSeek: (seconds: number) => void;
  /** Loops [line], or the one now. */
  onLoopLine: (line?: LineSpan) => void;
  onMarkLoop: () => void;
  onClearLoop: () => void;
  onOpenList: () => void;
  onClose: () => void;
}

export function LearningDrawer(props: LearningDrawerProps) {
  const {study} = props;
  const side = () => (tv() ? space.lg : space.md);
  const sample = computed(() =>
    study
      .lines()
      .slice(0, SAMPLE)
      .map(l => l.text)
      .join('\n'),
  );
  // The two things of the pack's state the counts follow: the state is
  // read again for much else (a download's progress), which must not
  // count a whole video again.
  const unlocked = computed(() => learningState().unlocked);
  const revision = computed(() => learningState().revision);
  /** The language whose dictionary the subtitles still need. */
  const missing = computed(
    () => (revision(), sample() ? WordCards.missing(sample()) : null),
  );
  const readable = () => study.lines().length > 0 && !missing();
  const detail = resource(
    () => [unlocked(), study.lines(), revision()] as const,
    async ([unlocked, lines]) =>
      unlocked && lines.length > 0
        ? VideoWords.detail(
            lines.map(l => l.text),
            lines.map(l => l.start),
            lines.map(l => l.end),
          )
        : null,
  );
  const words = () => (readable() ? (detail() ?? undefined) : undefined);
  let page: ScrollRef | undefined;
  const show = (next: Tab) => {
    if (next !== tab()) tick();
    tab.set(next);
    // Each tab starts at its top.
    page?.scrollTo({y: 0, animated: false});
  };
  return (
    <PlayerPanel
      title={tr('Learning')}
      width={tv() ? TV_WIDTH : WIDTH}
      onClose={props.onClose}
    >
      <View style={{paddingHorizontal: side(), paddingBottom: space.sm}}>
        <Tabs value={tab()} onChange={show} />
      </View>
      <Scroll
        smoothWheel={smoothWheel()}
        ref={(view: ScrollRef) => (page = view)}
        style={{flex: 1}}
        contentStyle={{
          gap: space.lg,
          paddingHorizontal: side(),
          paddingTop: space.xs,
          paddingBottom: space.xl,
        }}
      >
        <If when={detail.loading() && readable() && unlocked()}>
          <ProgressBar value={0} indeterminate label={tr('Loading…')} />
        </If>
        <If when={tab() === 'study'}>
          <If when={!props.live}>
            <StudySection {...props} />
          </If>
          <Section title={tr('This line')}>
            <LineWave {...props} />
            <LoopButtons {...props} />
          </Section>
          <StudyPreview
            study={study}
            position={props.position}
            detail={words()}
            onSeek={props.onSeek}
            onLoop={props.onLoopLine}
            onTab={show}
          />
        </If>
        <If when={tab() === 'words'}>
          <If when={readable()}>
            <Section title={tr('How much you understand')}>
              <Understanding detail={words()} />
            </Section>
          </If>
          <Section title={tr('Vocabulary book')}>
            <Vocabulary video={props.id} onSeek={props.onSeek} />
          </Section>
          <If when={missing()}>
            {language => (
              <Section title={tr('Dictionary')}>
                <Dictionary language={language()} />
              </Section>
            )}
          </If>
        </If>
        <If when={tab() === 'lines'}>
          <If when={study.lines().length > 0}>
            <Section title={tr('Key lines of this video')}>
              <KeyLines
                study={study}
                position={props.position}
                detail={words()}
                onSeek={props.onSeek}
                onLoop={props.onLoopLine}
                onAll={props.onOpenList}
              />
            </Section>
          </If>
          <Section title={tr('While watching')}>
            <WatchingOptions />
          </Section>
        </If>
      </Scroll>
      <If when={learningLegend() && tab() !== 'study'}>
        <Legend />
      </If>
    </PlayerPanel>
  );
}

/** Three equal tabs with a line in the learning green under the chosen
 * one. */
function Tabs(props: {value: Tab; onChange: (value: Tab) => void}) {
  const items = (): {value: Tab; label: string}[] => [
    {value: 'study', label: tr('Four steps')},
    {value: 'words', label: tr('Words in this video')},
    {value: 'lines', label: tr('Subtitles')},
  ];
  return (
    <View
      role="tablist"
      class="border-b border-border"
      style={{flexDirection: 'row'}}
    >
      <Each of={items()} key={item => item.value}>
        {item => {
          const on = () => props.value === item().value;
          return (
            <Pressable
              look="tab"
              role="tab"
              accessibilityLabel={item().label}
              accessibilityState={{selected: on()}}
              onPress={() => props.onChange(item().value)}
              style={{
                flex: 1,
                minHeight: tv() ? 48 : 40,
                alignItems: 'center',
                justifyContent: 'center',
                paddingHorizontal: space.xs,
                borderBottomWidth: 2.5,
                borderBottomColor: on() ? tint('ink-learning') : 'transparent',
              }}
            >
              <Text
                class={on() ? 'text-foreground' : 'text-muted-foreground'}
                style={{
                  fontSize: type.body,
                  lineHeight: 20,
                  fontWeight: on() ? '700' : '500',
                  numberOfLines: 1,
                }}
              >
                {item().label}
              </Text>
            </Pressable>
          );
        }}
      </Each>
    </View>
  );
}

/** A titled part of a tab. */
function Section(props: {title: string; children?: JSX.Element}) {
  return (
    <View style={{gap: space.sm}}>
      <Text
        role="header"
        class="text-muted-foreground"
        style={{fontSize: type.caption, lineHeight: 16, fontWeight: '600'}}
      >
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}

/** What the words' colours in the subtitles mean, until closed. */
function Legend() {
  const item = (label: string, color: string, dotted = false) => (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}>
      <View
        style={{
          width: 14,
          height: 3,
          borderRadius: 2,
          backgroundColor: dotted ? undefined : color,
          borderBottomWidth: dotted ? 1.5 : 0,
          borderBottomColor: color,
        }}
      />
      <Quiet text={label} />
    </View>
  );
  return (
    <View
      class="border-t border-border"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        paddingStart: space.md,
        paddingEnd: space.xs,
        paddingVertical: space.xs,
      }}
    >
      <View
        style={{
          flex: 1,
          flexDirection: 'row',
          flexWrap: 'wrap',
          columnGap: space.md,
          rowGap: space.xs,
        }}
      >
        {item(tr('Being learnt'), tint('ink-learning'))}
        {item(tr('Above your level'), tint('ink-hard'))}
        {item(tr('New word'), tint('muted-foreground'), true)}
      </View>
      <Button
        label={tr('Close')}
        icon="x"
        iconOnly
        iconSize={16}
        size="sm"
        variant="ghost"
        onPress={() => useSwitch(learningLegend, false)}
      />
    </View>
  );
}

const STEP_DETAILS = () => [
  tr('No subtitles, for the gist'),
  tr('With subtitles, pausing after each line'),
  tr('Say the hard lines along, slower'),
  tr('Once more without subtitles, then rate it'),
];

/** The four steps with how far each is, the progress through the video and
 * the way to start or go on. */
function StudySection(props: LearningDrawerProps) {
  const {study} = props;
  const run = study.view;
  const resume = study.idle;
  const unlocked = () => learningState().unlocked;
  const step = () => run()?.step ?? resume()?.step;
  const finished = () => run()?.done ?? false;
  const units = () => run()?.units ?? resume()?.units ?? 0;
  const unit = () => run()?.unit ?? resume()?.unit ?? 0;
  // Each unit is four steps; the share of all of them gone through.
  const share = () => {
    const now = step();
    if (now === undefined || units() === 0) return 0;
    const through = unit() * 4 + (finished() ? 4 : now);
    return Math.min(1, Math.max(0, through / (units() * 4)));
  };
  /** In this part: passes for the two blind listens, lines for close
   * listening and shadowing. */
  const count = (s: number) => {
    const r = run();
    const passes = s === 0 || s === 3;
    if (!r) return passes ? {done: 0, of: 1, passes} : undefined;
    const passed = r.done || s < r.step;
    if (passes) return {done: passed ? 1 : 0, of: 1, passes};
    const of = s === 1 ? r.last - r.first + 1 : r.shadowLines;
    const done = passed ? of : s === 2 ? r.shadowTaken : 0;
    return of === 0 ? undefined : {done, of, passes};
  };
  const state = (s: number) => {
    const now = step();
    if (now === undefined) return 'later';
    if (finished() || s < now) return 'done';
    return s === now ? 'now' : 'later';
  };
  const begin = (how: {resume?: boolean; fromStart?: boolean}) =>
    felt(() => (props.onClose(), study.start(how)));
  return (
    <View>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Icon name="graduationCap" size={tv() ? 22 : 20} tone="primary" />
        <View style={{flex: 1}}>
          <Text
            role="header"
            class="text-foreground"
            style={{
              fontSize: tv() ? type.title : type.body,
              lineHeight: tv() ? 24 : 20,
              fontWeight: '700',
            }}
          >
            {tr('Study this video')}
          </Text>
          <Quiet text={tr('Learn it through, step by step')} lines={2} />
        </View>
        <If when={run()}>
          <Button
            label={tr('Stop studying')}
            variant="ghost"
            onPress={felt(study.stop)}
          />
        </If>
      </View>
      <View style={{gap: space.sm, marginTop: space.md}}>
        <Each of={[0, 1, 2, 3]}>
          {s => (
            <StepCard
              number={s() + 1}
              title={STEP_NAMES()[s()]}
              detail={STEP_DETAILS()[s()]}
              state={state(s())}
              count={count(s())}
              live={
                run() && !finished() && s() === run()!.step ? (
                  <StepLive study={study} position={props.position} />
                ) : undefined
              }
              // Every step can be gone to while studying: the order is only the one suggested.
              onPress={
                run() && !finished() && s() !== run()!.step
                  ? () => study.goTo(s())
                  : undefined
              }
            />
          )}
        </Each>
      </View>
      <View style={{gap: space.xs, marginVertical: space.lg}}>
        <View style={{flexDirection: 'row', gap: space.sm}}>
          <View style={{flex: 1}}>
            <Quiet
              strong
              lines={2}
              text={
                run()
                  ? tr(
                      'This part: {0}–{1}',
                      studyClock(run()!.unitStart),
                      studyClock(run()!.unitEnd),
                    )
                  : tr('Progress in this video')
              }
            />
          </View>
          <Text
            class="text-foreground"
            style={{
              fontSize: type.caption,
              lineHeight: 16,
              fontWeight: '600',
              fontVariant: ['tabular-nums'],
            }}
          >
            {units() === 0
              ? '0%'
              : tr(
                  'Part {0} of {1} · {2}%',
                  Math.min(unit() + 1, units()),
                  units(),
                  Math.round(share() * 100),
                )}
          </Text>
        </View>
        <Meter value={share()} color={tint('ink-learning')} height={6} />
      </View>
      <If when={!run()}>
        <If when={unlocked()} else={<StudyLocked />}>
          <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
            <Button
              label={resume() ? tr('Go on') : tr('Start studying')}
              variant="primary"
              height={START}
              onPress={begin({resume: resume() !== undefined})}
            />
            <If when={resume()}>
              <Button
                label={tr('From the start')}
                height={START}
                onPress={begin({fromStart: true})}
              />
            </If>
          </View>
          <If when={resume()}>
            {r => (
              <View style={{marginTop: space.sm}}>
                <Quiet text={stoppedAt(r())} />
              </View>
            )}
          </If>
        </If>
      </If>
    </View>
  );
}

/** Inside the running step: line by line for close listening and shadowing,
 * the time through the part for the two listens without subtitles. */
function StepLive(props: {study: LearningStudy; position: number}) {
  const run = () => props.study.view()!;
  const lines = () => run().last - run().first + 1;
  const length = () => run().unitEnd - run().unitStart;
  const into = () => Math.max(0, props.position - run().unitStart);
  const text = () => {
    if (run().step === 2)
      return tr(
        'Line {0} of {1}',
        Math.min(run().shadowAt + 1, run().shadowLines),
        run().shadowLines,
      );
    if (run().step === 1)
      return tr(
        '{0}/{1} lines',
        Math.min(lines(), Math.max(1, Study.lineInUnit(props.position) + 1)),
        lines(),
      );
    return `${studyClock(into())} / ${studyClock(length())}`;
  };
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        marginTop: 2,
      }}
    >
      <If when={run().step === 0 || run().step === 3}>
        <View style={{flex: 1}}>
          <Meter value={length() > 0 ? into() / length() : 0} height={3} />
        </View>
      </If>
      <Text
        class="text-primary"
        style={{
          fontSize: type.caption,
          lineHeight: 16,
          fontWeight: '600',
          fontVariant: ['tabular-nums'],
        }}
      >
        {text()}
      </Text>
    </View>
  );
}

/** One of the four steps: its number, what it asks and how much of the
 * part now is complete; pressed, it goes there. */
function StepCard(props: {
  number: number;
  title: string;
  detail: string;
  state: 'done' | 'now' | 'later';
  count?: {done: number; of: number; passes: boolean};
  /** What the running step says of itself. */
  live?: JSX.Element;
  onPress?: () => void;
}) {
  const green = (alpha?: number) => tint('ink-learning', alpha);
  const done = () => props.state === 'done';
  const now = () => props.state === 'now';
  const large = () => fontScale() > LARGE_TEXT;
  const circle = tv() ? 30 : 26;
  const progress = () => {
    const c = props.count;
    if (!c || done()) return null;
    return (
      <View style={{gap: space.xs}}>
        <Text
          class={now() ? 'text-foreground' : 'text-muted-foreground'}
          style={{
            fontSize: type.caption,
            lineHeight: 16,
            fontWeight: '600',
            fontVariant: ['tabular-nums'],
            textAlign: large() ? undefined : 'right',
          }}
        >
          {c.passes
            ? tr('{0}/{1} passes', c.done, c.of)
            : tr('{0}/{1} lines', c.done, c.of)}
        </Text>
        <Meter value={c.done / c.of} color={green()} height={4} />
      </View>
    );
  };
  const name = () =>
    [
      `${props.number}. ${props.title}, ${props.detail}`,
      ...(done() ? [tr('Done')] : now() ? [tr('In progress')] : []),
    ].join(', ');
  const body = () => (
    <View
      class={`${now() ? '' : 'bg-low'} rounded-(--radius-lg) ${moving('transition-colors')}`}
      style={{
        flexDirection: 'row',
        alignItems: 'flex-start',
        gap: space.md,
        paddingHorizontal: space.md,
        paddingVertical: tv() ? space.md : 10,
        borderWidth: now() ? 1.5 : 1,
        borderColor: now() ? green() : done() ? green(0.35) : tint('border'),
        backgroundColor: now() ? green(0.08) : undefined,
      }}
    >
      <View
        class={moving('transition-colors')}
        style={{
          width: circle,
          height: circle,
          marginTop: 2,
          borderRadius: circle / 2,
          alignItems: 'center',
          justifyContent: 'center',
          borderWidth: props.state === 'later' ? 1 : 0,
          borderColor: tint('border'),
          backgroundColor: now() ? green() : done() ? green(0.14) : undefined,
        }}
      >
        <Text
          style={{
            color: now()
              ? tint('background')
              : done()
                ? green()
                : tint('muted-foreground'),
            fontSize: type.body,
            lineHeight: 20,
            fontWeight: '700',
          }}
        >
          {String(props.number)}
        </Text>
      </View>
      <View style={{flex: 1, gap: 2}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, lineHeight: 20, fontWeight: '700'}}
        >
          {props.title}
        </Text>
        <Quiet text={props.detail} />
        {props.live}
        <If when={large() && props.count && !done()}>
          <View style={{marginTop: 6}}>{progress()}</View>
        </If>
      </View>
      <If when={!large() && props.count && !done()}>
        <View style={{width: 76}}>{progress()}</View>
      </If>
      <If when={props.state !== 'later'}>
        <StepMark done={done()} turning={props.live !== undefined} />
      </If>
    </View>
  );
  return (
    <If
      when={props.onPress}
      else={
        <View accessible accessibilityLabel={name()}>
          {body()}
        </View>
      }
    >
      <RippleButton
        accessibilityLabel={name()}
        accessibilityState={{selected: now()}}
        onPress={props.onPress}
        class={`rounded-(--radius-lg) ${STATE_LAYER} focus-visible:ring-2 focus-visible:ring-ring`}
        style={{alignItems: 'stretch'}}
      >
        {body()}
      </RippleButton>
    </If>
  );
}

/** A tick once a step is done; while it is the one now a ring, which turns
 * only while the step runs and somebody sees it. */
function StepMark(props: {done: boolean; turning: boolean}) {
  const green = tint('ink-learning');
  const hidden = unseen();
  return (
    <View
      accessible={false}
      style={{
        width: 22,
        height: 22,
        marginStart: -space.xs,
        marginTop: 2,
        alignItems: 'center',
        justifyContent: 'center',
        borderRadius: 11,
        backgroundColor: props.done ? green : undefined,
      }}
    >
      <If
        when={props.done}
        else={
          <View
            class={`${props.turning && !hidden() ? 'animate-spin' : ''} rounded-full`}
            style={{
              width: 18,
              height: 18,
              borderWidth: 2.5,
              borderColor: green,
              borderLeftColor: tint('ink-learning', 0.18),
            }}
          />
        }
      >
        <Icon name="check" size={14} color={tint('background')} />
      </If>
    </View>
  );
}

/** The line under the playhead drawn as the video says it, the learner's
 * take below it once recorded, and how close it came. The line is read from
 * the cache while the video is paused or looping, not on every line that
 * plays by. */
function LineWave(props: LearningDrawerProps) {
  const {study} = props;
  const shape = signal<ShadowShape | null>(null);
  const loading = signal(false);
  const line = signal<LineSpan | undefined>(undefined);
  let seen = -1;
  let takesSeen = -1;
  let serial = 0;
  const check = async () => {
    const at = study.lineAt(0);
    const takes = untracked(study.takes);
    const settled = !props.playing || props.looping;
    if (!at || (at.index === seen && takes === takesSeen)) return;
    if (!settled && untracked(shape) && takes === takesSeen) return;
    if (untracked(study.stage) === 'recording') return;
    [seen, takesSeen] = [at.index, takes];
    line.set(at);
    const mine = (serial += 1);
    loading.set(true);
    const drawn = await study.shape(at);
    if (mine !== serial) return;
    shape.set(drawn);
    loading.set(false);
  };
  const timer = setInterval(() => void check(), WATCHING);
  void check();
  cleanup(() => clearInterval(timer));
  const recording = () => study.stage() === 'recording';
  const text = () =>
    study.lines()[line()?.index ?? -1]?.text.replace(/\n/g, ' ') ?? '';
  const has = () =>
    study.takes() >= 0 && line() !== undefined && Shadow.has(line()!.start);
  const comparing = () =>
    study.stage() === 'original' || study.stage() === 'mine';
  const record = () => void study.record();
  const title = () => (
    <Text
      class="text-foreground"
      style={{fontSize: type.body, lineHeight: 20, fontWeight: '600'}}
    >
      {tr('This line as said')}
    </Text>
  );
  const waiting = () => (
    <If
      when={loading()}
      else={<Quiet text={tr('Pause on a line to see its sound')} lines={2} />}
    >
      <ProgressBar value={0} indeterminate label={tr('Loading…')} />
    </If>
  );
  return (
    <View
      class="bg-low border border-border rounded-(--radius-lg)"
      style={{padding: space.md}}
    >
      <If
        when={shape() || recording()}
        else={
          // The button goes under the words where they would be cut short.
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              alignItems: 'center',
              gap: space.sm,
            }}
          >
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.sm,
                flexGrow: 1000,
                flexShrink: 1,
                flexBasis: LINE_TITLE * fontScale() + 16 + space.sm,
              }}
            >
              <Icon name="waveform" size={16} tone="muted-foreground" />
              <View style={{flex: 1, gap: 2}}>
                {title()}
                {waiting()}
              </View>
            </View>
            <View style={{flexGrow: 1}}>
              <Button
                label={tr('Record yourself')}
                icon="microphoneStage"
                size="sm"
                onPress={record}
              />
            </View>
          </View>
        }
      >
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Icon name="waveform" size={16} tone="muted-foreground" />
          <View style={{flex: 1}}>{title()}</View>
          <If when={shape()?.take.length ? shape() : undefined}>
            {s => <ShadowVerdict shape={s()!} ground={onPage} />}
          </If>
        </View>
        <If when={text()}>
          <View style={{marginTop: space.xs}}>
            <Quiet text={text()} lines={2} />
          </View>
        </If>
        <View style={{gap: space.xs, marginVertical: space.sm}}>
          <If when={shape()} else={waiting()}>
            {s => <ShadowShapes shape={s()} ground={onPage} />}
          </If>
        </View>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            gap: space.sm,
            marginTop: space.xs,
          }}
        >
          <Button
            label={recording() ? tr('Stop recording') : tr('Record yourself')}
            icon={recording() ? 'stop' : 'microphoneStage'}
            iconSize={16}
            variant={recording() ? 'stop' : 'quiet'}
            onPress={record}
          />
          <If when={has() && !recording()}>
            <Button
              label={tr('Compare')}
              icon={comparing() ? 'stop' : 'playFill'}
              iconSize={16}
              onPress={() =>
                comparing() ? record() : void study.compare(line()!.start)
              }
            />
          </If>
        </View>
      </If>
    </View>
  );
}

/** Repeats the line now, or a stretch from A to B. */
function LoopButtons(props: LearningDrawerProps) {
  const marked = () => props.loopA !== null;
  const label = () => {
    if (props.loopA === null) return tr('A-B loop');
    return props.loopB === null
      ? tr('Set B')
      : tr('A–B {0}–{1}', studyClock(props.loopA), studyClock(props.loopB));
  };
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        gap: space.sm,
      }}
    >
      <Button
        label={tr('Loop this line')}
        icon="repeatOnce"
        iconSize={16}
        onPress={() => props.onLoopLine()}
      />
      <Button
        label={label()}
        icon="repeat"
        iconSize={16}
        active={marked()}
        onPress={props.onMarkLoop}
      />
      <If when={marked()}>
        <Button
          label={tr('Clear the loop')}
          icon="x"
          iconOnly
          iconSize={18}
          size="sm"
          variant="ghost"
          onPress={props.onClearLoop}
        />
      </If>
    </View>
  );
}
