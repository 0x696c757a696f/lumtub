// The learning drawer (lib/ui/learning_drawer.dart, lib/ui/learning/learning_drawer_parts.dart,
// lib/ui/learning/line_sound.dart): the learning pack's drawer over the
// video, three tabs deep: the four steps of studying it with the line now
// and its sound, the words it holds and the vocabulary book, and the key
// lines and how the subtitles behave while watching.
import {cleanup, resource, Scroll, signal, Text, untracked, View} from 'nsh';
import {
  Learning,
  type LineSpan,
  Reviews,
  Shadow,
  type ShadowShape,
  Study,
  type VideoDetail,
  VideoWords,
  WordCards,
} from 'lumtub-native';
import {tr} from '../app/l10n';
import {downloadPack, learningState, refreshLearning} from '../app/learning';
import {askLearning, buyLearningPack, showLocked} from '../app/learning-buy';
import {navigate} from '../app/nav';
import {
  blurSecondary,
  learningLegend,
  pauseEachLine,
  useSwitch,
} from '../app/preferences';
import {
  Button,
  cardInk,
  cardQuiet,
  GlassCard,
  Icon,
  LearnBox,
  LearnOption,
  LearnSection,
  LearnTabs,
  LearnTap,
  Meter,
  ShadowNote,
  ShadowVerdict,
  ShadowWave,
  space,
  StateChip,
  StepCard,
  tint,
  type,
  WORD_COLORS,
} from '../ui';
import {Price} from './learning-buy';
import {packName} from './learning-settings';
import {studyClock, type LearningStudy} from './study';
import {felt, tick} from '../app/haptics';

type Tab = 'study' | 'words' | 'lines';
/** The tab open last, for the next time the drawer opens. */
const tab = signal<Tab>('study');

/** The drawer's width, in points (`showLearningDrawer`). */
export const DRAWER_WIDTH = 400;
/** How often the line under the playhead is looked at, in ms. */
const WATCHING = 400;
/** The lines a sample for the dictionary the subtitles need holds. */
const SAMPLE = 40;
/** The words and lines the study tab previews. */
const PREVIEW_WORDS = 3;
const PREVIEW_LINES = 2;
/** The words of this video the vocabulary section lists. */
const HERE = 6;
/** The key lines the subtitles tab lists. */
const KEY_LINES = 12;
/** The colours of what a video's level says, as `LearningStyle.difficulty`. */
const LEVELS = [
  WORD_COLORS.learning,
  tint('learnt'),
  WORD_COLORS.hard,
  tint('word-harder'),
  tint('word-wrong'),
];
const LEVEL_NAMES = () => [
  tr('Easy for you'),
  tr('Just right for learning'),
  tr('Challenging'),
  tr('Difficult'),
  tr('Very hard for now'),
];
const SHAPE_PARTS = ['pitch', 'rhythm', 'length'] as const;
const NOTES = {
  pitch: (s: ShadowShape) => s.notePitch,
  rhythm: (s: ShadowShape) => s.noteRhythm,
  length: (s: ShadowShape) => s.noteLength,
};
const FITS = {
  pitch: (s: ShadowShape) => s.pitch,
  rhythm: (s: ShadowShape) => s.rhythm,
  length: (s: ShadowShape) => s.speed,
};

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
  /** The video has a second subtitle. */
  second: boolean;
  maxHeight: number;
  onSeek: (seconds: number) => void;
  /** Loops [line], or the one now. */
  onLoopLine: (line?: LineSpan) => void;
  onMarkLoop: () => void;
  onClearLoop: () => void;
  onOpenList: () => void;
  /** Opens the card of the word [text]. */
  onWord: (text: string) => void;
  onClose: () => void;
}

/** What the tabs share: the video's words, read once the pack is bought. */
interface Inner extends LearningDrawerProps {
  detail: () => VideoDetail | null | undefined;
}

export function LearningDrawer(props: LearningDrawerProps) {
  const detail = resource(
    () =>
      [
        learningState().unlocked,
        props.study.lines(),
        learningState().revision,
      ] as const,
    async ([unlocked, lines]) =>
      unlocked && lines.length > 0
        ? VideoWords.detail(
            lines.map(l => l.text),
            lines.map(l => l.start),
            lines.map(l => l.end),
          )
        : null,
  );
  const items = () => [
    {value: 'study', label: tr('Four steps')},
    {value: 'words', label: tr('Words in this video')},
    {value: 'lines', label: tr('Subtitles')},
  ];
  const nothing = () => props.study.lines().length === 0 && tab() === 'lines';
  return (
    <GlassCard width={DRAWER_WIDTH} maxHeight={props.maxHeight}>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          paddingLeft: space.lg,
          paddingRight: space.xs,
          paddingVertical: space.xs,
        }}
      >
        <Text
          role="header"
          style={{
            color: cardInk(),
            fontSize: type.title,
            fontWeight: '600',
            flex: 1,
          }}
        >
          {tr('Learning')}
        </Text>
        <Button
          label={tr('Close')}
          icon="x"
          iconOnly
          variant="video"
          onPress={props.onClose}
        />
      </View>
      <LearnTabs
        items={items()}
        value={tab()}
        onChange={v => {
          if (v !== tab()) tick();
          tab.set(v as Tab);
        }}
      />
      <Scroll
        style={{flexShrink: 1}}
        contentStyle={{
          gap: space.lg,
          padding: space.md,
          paddingBottom: space.xl,
        }}
      >
        <If when={tab() === 'study'}>
          <If when={!props.live}>
            <StudySection {...props} />
          </If>
          <LearnSection title={tr('This line')}>
            <LineSection {...props} />
          </LearnSection>
          <StudyPreview {...props} detail={detail} />
        </If>
        <If when={tab() === 'words'}>
          <WordsTab {...props} detail={detail} />
        </If>
        <If when={tab() === 'lines'}>
          <LinesTab {...props} detail={detail} />
          <If when={nothing()}>
            <Text
              style={{
                color: cardQuiet(),
                fontSize: type.caption,
                textAlign: 'center',
                paddingVertical: space.xl,
              }}
            >
              {tr('Turn on a subtitle first')}
            </Text>
          </If>
        </If>
      </Scroll>
      <If when={learningLegend() && tab() !== 'study'}>
        <Legend />
      </If>
    </GlassCard>
  );
}

/** What the words' colours in the subtitles mean, until closed. */
function Legend() {
  const item = (label: string, color: string, dotted = false) => (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}>
      <View
        style={{
          width: 14,
          height: dotted ? 0 : 3,
          borderRadius: 2,
          backgroundColor: dotted ? 'transparent' : color,
          borderBottomWidth: dotted ? 1.5 : 0,
          borderBottomColor: color,
          borderStyle: dotted ? 'dotted' : 'solid',
        }}
      />
      <Text style={{color: cardQuiet(), fontSize: type.caption}}>{label}</Text>
    </View>
  );
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        paddingLeft: space.md,
        paddingRight: space.xs,
        paddingVertical: space.xs,
        borderTopWidth: 1,
        borderTopColor: tint('on-video', 0.14),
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
        {item(tr('Being learnt'), WORD_COLORS.learning)}
        {item(tr('Above your level'), WORD_COLORS.hard)}
        {item(tr('New word'), WORD_COLORS.unknown, true)}
      </View>
      <Button
        label={tr('Close')}
        icon="x"
        iconOnly
        size="sm"
        variant="video"
        onPress={() => useSwitch(learningLegend, false)}
      />
    </View>
  );
}

/** What the pack gives and costs, with the ways to buy it, where a part
 * of it is asked for without it. */
function Locked(props: {text: string; buy?: boolean}) {
  return (
    <LearnBox>
      <View
        style={{flexDirection: 'row', alignItems: 'flex-start', gap: space.sm}}
      >
        <Icon name="lock" size={16} color={cardQuiet()} />
        <Text
          style={{
            flex: 1,
            color: props.buy ? cardInk() : cardQuiet(),
            fontSize: type.body,
            fontWeight: props.buy ? '600' : '400',
          }}
        >
          {props.text}
        </Text>
      </View>
      <If when={props.buy}>
        <Price size={15} />
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <Button
            label={tr('Buy the learning pack')}
            variant="learn"
            onPress={() => void buyLearningPack()}
          />
          <Button
            label={tr('I bought it: unlock')}
            variant="soft"
            onPress={() => askLearning({name: 'claim'})}
          />
        </View>
      </If>
    </LearnBox>
  );
}

const STEP_NAMES = () => [
  tr('Listen blind'),
  tr('With subtitles'),
  tr('Shadow'),
  tr('Listen again'),
];
const STEP_DETAILS = () => [
  tr('No subtitles, for the gist'),
  tr('With subtitles, pausing after each line'),
  tr('Say the hard lines along, slower'),
  tr('Once more without subtitles, then rate it'),
];

/** The four study steps: the steps with how far each is, the progress through the
 * video and the way to start or go on. */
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
    return Math.min(
      1,
      Math.max(0, (unit() * 4 + (finished() ? 4 : now)) / (units() * 4)),
    );
  };
  /** In this part: passes for the two blind listens, lines for close listening and shadowing. */
  const count = (s: number) => {
    const r = run();
    if (!r) return undefined;
    const passed = r.done || s < r.step;
    if (s === 0 || s === 3)
      return {
        text: tr('{0}/{1} passes', passed ? 1 : 0, 1),
        value: passed ? 1 : 0,
      };
    const lines = s === 1 ? r.last - r.first + 1 : r.shadowLines;
    const done = passed ? lines : s === 2 ? r.shadowTaken : 0;
    return lines === 0
      ? undefined
      : {text: tr('{0}/{1} lines', done, lines), value: done / lines};
  };
  const live = (s: number) => {
    const r = run();
    if (!r || s !== r.step || r.done) return undefined;
    if (s === 2)
      return (
        <Text
          style={{
            color: WORD_COLORS.learning,
            fontSize: type.caption,
            fontWeight: '600',
          }}
        >
          {tr(
            'Line {0} of {1}',
            Math.min(r.shadowAt + 1, r.shadowLines),
            r.shadowLines,
          )}
        </Text>
      );
    if (s === 1)
      return (
        <Text
          style={{
            color: WORD_COLORS.learning,
            fontSize: type.caption,
            fontWeight: '600',
          }}
        >
          {tr(
            '{0}/{1} lines',
            Math.min(
              r.last - r.first + 1,
              Math.max(1, Study.lineInUnit(props.position) + 1),
            ),
            r.last - r.first + 1,
          )}
        </Text>
      );
    const length = r.unitEnd - r.unitStart;
    const into = Math.max(0, props.position - r.unitStart);
    return (
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <View style={{flex: 1}}>
          <Meter
            value={length === 0 ? 0 : into / length}
            color={WORD_COLORS.learning}
            height={3}
          />
        </View>
        <Text
          style={{
            color: WORD_COLORS.learning,
            fontSize: type.caption,
            fontVariant: ['tabular-nums'],
          }}
        >{`${studyClock(into)} / ${studyClock(length)}`}</Text>
      </View>
    );
  };
  const state = (s: number) => {
    const now = step();
    return now === undefined
      ? 'later'
      : finished() || s < now
        ? 'done'
        : s === now
          ? 'now'
          : 'later';
  };
  return (
    <View style={{gap: space.sm}}>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Icon name="graduationCap" size={20} color={WORD_COLORS.learning} />
        <View style={{flex: 1}}>
          <Text
            role="header"
            style={{color: cardInk(), fontSize: type.title, fontWeight: '700'}}
          >
            {tr('Study this video')}
          </Text>
          <Text style={{color: cardQuiet(), fontSize: type.caption}}>
            {tr('Learn it through, step by step')}
          </Text>
        </View>
        <If when={run()}>
          <Button
            label={tr('Stop studying')}
            variant="soft"
            size="sm"
            onPress={felt(study.stop)}
          />
        </If>
      </View>
      <Each of={[0, 1, 2, 3]}>
        {s => (
          <StepCard
            number={s() + 1}
            title={STEP_NAMES()[s()]}
            detail={STEP_DETAILS()[s()]}
            state={state(s())}
            count={count(s())}
            live={live(s())}
            // Every step can be gone to while studying: the order is only the one suggested.
            onPress={
              run() && !finished() && s() !== run()!.step
                ? () => study.goTo(s())
                : undefined
            }
          />
        )}
      </Each>
      <View style={{gap: space.xs, marginTop: space.sm}}>
        <View style={{flexDirection: 'row', gap: space.sm}}>
          <Text style={{flex: 1, color: cardQuiet(), fontSize: type.caption}}>
            {run()
              ? tr(
                  'This part: {0}–{1}',
                  studyClock(run()!.unitStart),
                  studyClock(run()!.unitEnd),
                )
              : tr('Progress in this video')}
          </Text>
          <Text
            style={{
              color: cardInk(),
              fontSize: type.caption,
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
        <Meter value={share()} color={WORD_COLORS.learning} height={6} />
      </View>
      <If when={!unlocked() && !run()}>
        <Locked text={tr('Study mode is part of the learning pack')} buy />
      </If>
      <If when={unlocked() && !run()}>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            gap: space.sm,
            marginTop: space.xs,
          }}
        >
          <Button
            label={resume() ? tr('Go on') : tr('Start studying')}
            variant="learn"
            onPress={felt(
              () => (
                props.onClose(),
                study.start({resume: resume() !== undefined})
              ),
            )}
          />
          <If when={resume()}>
            <Button
              label={tr('From the start')}
              variant="soft"
              onPress={felt(
                () => (props.onClose(), study.start({fromStart: true})),
              )}
            />
            <Button
              label={tr('Forget')}
              variant="soft"
              onPress={felt(study.forget)}
            />
          </If>
        </View>
        <If when={resume()}>
          {r => (
            <Text style={{color: cardQuiet(), fontSize: type.caption}}>
              {tr(
                'Study stopped at {0}, step {1} of 4: {2}',
                studyClock(r().unitStart),
                r().step + 1,
                STEP_NAMES()[r().step],
              )}
            </Text>
          )}
        </If>
      </If>
    </View>
  );
}

/** The original line and recorded shadowing: the line under the playhead drawn as the video
 * says it, the learner's take below it once recorded, and how close it
 * came; and the line's loop. The line is read from the cache while the
 * video is paused or looping, not on every line that plays by. */
function LineSection(props: LearningDrawerProps) {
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
  const a = () => props.loopA;
  return (
    <View style={{gap: space.sm}}>
      <LearnBox>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Icon name="waveform" size={16} color={cardQuiet()} />
          <Text
            style={{
              flex: 1,
              color: cardInk(),
              fontSize: type.body,
              fontWeight: '600',
            }}
          >
            {tr('This line as said')}
          </Text>
          <If when={shape()?.take.length}>
            <ShadowVerdict shape={shape()!} />
          </If>
        </View>
        <If
          when={shape() || recording()}
          else={
            <Text style={{color: cardQuiet(), fontSize: type.caption}}>
              {loading()
                ? tr('Loading…')
                : tr('Pause on a line to see its sound')}
            </Text>
          }
        >
          <If when={text()}>
            <Text
              style={{
                color: cardQuiet(),
                fontSize: type.caption,
                numberOfLines: 2,
              }}
            >
              {text()}
            </Text>
          </If>
          <If when={shape()}>
            {s => (
              <>
                <ShadowWave
                  peaks={s().original}
                  pitch={s().originalPitch}
                  color={tint('on-glass', 0.35)}
                  line={tint('on-glass', 0.85)}
                />
                <If when={s().take.length > 0}>
                  <Text style={{color: cardQuiet(), fontSize: type.caption}}>
                    {tr('Your take')}
                  </Text>
                  <ShadowWave
                    peaks={s().take}
                    pitch={s().takePitch}
                    color={tint('learn', 0.35)}
                    line={WORD_COLORS.learning}
                  />
                  <If
                    when={!s().incomplete}
                    else={
                      <Text
                        style={{
                          color: WORD_COLORS.hard,
                          fontSize: type.caption,
                        }}
                      >
                        {tr(
                          'Can’t compare this take reliably: too much of the line is missing or too quiet. Record it again.',
                        )}
                      </Text>
                    }
                  >
                    <Each of={SHAPE_PARTS}>
                      {part => (
                        <If when={NOTES[part()](s())}>
                          {note => (
                            <ShadowNote
                              part={part()}
                              note={note()}
                              fit={FITS[part()](s())}
                            />
                          )}
                        </If>
                      )}
                    </Each>
                  </If>
                </If>
              </>
            )}
          </If>
        </If>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <Button
            label={recording() ? tr('Stop recording') : tr('Record yourself')}
            icon={recording() ? 'stop' : 'microphoneStage'}
            variant={recording() ? 'stop' : 'soft'}
            size="sm"
            onPress={() => void study.record()}
          />
          <If when={has() && !recording()}>
            <Button
              label={tr('Compare')}
              icon={comparing() ? 'stop' : 'playFill'}
              fill={!comparing()}
              variant="soft"
              size="sm"
              onPress={() =>
                comparing()
                  ? void study.record()
                  : void study.compare(line()!.start)
              }
            />
          </If>
        </View>
      </LearnBox>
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
          variant="soft"
          size="sm"
          active={props.looping}
          onPress={() => props.onLoopLine()}
        />
        <Button
          label={
            props.loopB !== null && a() !== null
              ? tr('A–B {0}–{1}', studyClock(a()!), studyClock(props.loopB))
              : a() !== null
                ? tr('Set B')
                : tr('A-B loop')
          }
          icon="repeat"
          variant={a() !== null ? 'learn' : 'soft'}
          size="sm"
          onPress={props.onMarkLoop}
        />
        <If when={a() !== null}>
          <Button
            label={tr('Clear the loop')}
            icon="x"
            iconOnly
            variant="video"
            size="sm"
            onPress={props.onClearLoop}
          />
        </If>
      </View>
    </View>
  );
}

/** What a video's words hold at a glance on the study tab: its most said
 * words and its key lines, each with a way to the tab that lists them. */
function StudyPreview(props: Inner) {
  const {study} = props;
  const words = () => props.detail()?.often.slice(0, PREVIEW_WORDS) ?? [];
  const keys = () => (props.detail()?.keyLines ?? []).slice(0, PREVIEW_LINES);
  return (
    <>
      <If when={words().length > 0}>
        <LearnSection
          title={tr('Words in this video ({0})', props.detail()!.words)}
        >
          <Each of={words()}>
            {w => (
              <LearnTap label={w().text} onPress={() => props.onWord(w().text)}>
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.sm,
                  }}
                >
                  <Text
                    style={{
                      flex: 1,
                      color: cardInk(),
                      fontSize: type.body,
                      fontWeight: '600',
                    }}
                  >
                    {w().text}
                  </Text>
                  <StateChip
                    label={w().learning ? tr('Being learnt') : tr('New word')}
                    color={
                      w().learning ? WORD_COLORS.learning : WORD_COLORS.unknown
                    }
                  />
                </View>
              </LearnTap>
            )}
          </Each>
          <Button
            label={tr('See more')}
            variant="soft"
            size="sm"
            onPress={() => tab.set('words')}
          />
        </LearnSection>
      </If>
      <If when={keys().length > 0}>
        <LearnSection
          title={tr('Key lines ({0})', props.detail()!.keyLines.length)}
        >
          <Each of={keys()}>
            {i => (
              <LearnTap
                label={study.lines()[i()]?.text ?? ''}
                onPress={() => props.onSeek(study.lines()[i()]?.start ?? 0)}
              >
                <Text
                  style={{
                    color: cardInk(),
                    fontSize: type.body,
                    numberOfLines: 2,
                  }}
                >
                  {study.lines()[i()]?.text.replace(/\n/g, ' ') ?? ''}
                </Text>
              </LearnTap>
            )}
          </Each>
          <Button
            label={tr('See more')}
            variant="soft"
            size="sm"
            onPress={() => tab.set('lines')}
          />
        </LearnSection>
      </If>
    </>
  );
}

/** This video's words: how much of the video the learner understands, what to
 * learn first, the words kept from it, and the dictionary its subtitles need. */
function WordsTab(props: Inner) {
  const unlocked = () => learningState().unlocked;
  const kept = () => (
    learningState().wordsSaved,
    Reviews.book().filter(c => c.video === props.id)
  );
  const sample = () =>
    props.study
      .lines()
      .slice(0, SAMPLE)
      .map(l => l.text);
  const missing = () => (
    learningState().revision,
    WordCards.missing(sample().join('\n'))
  );
  return (
    <>
      <LearnSection title={tr('How much you understand')}>
        <If
          when={unlocked()}
          else={
            <Locked
              text={tr(
                'See how much of this video you understand, and its key new words, with the learning pack',
              )}
              buy
            />
          }
        >
          <If when={props.detail()}>
            {d => (
              <Understanding
                detail={d()}
                onSeek={props.onSeek}
                onWord={props.onWord}
              />
            )}
          </If>
        </If>
      </LearnSection>
      <If when={kept().length > 0}>
        <LearnSection title={tr('Vocabulary book')}>
          <Each of={kept().slice(0, HERE)}>
            {c => (
              <LearnTap
                label={c().word}
                onPress={() => props.onSeek(Math.max(0, c().atMs / 1000 - 1))}
              >
                <View style={{flexDirection: 'row', gap: space.sm}}>
                  <Text
                    style={{
                      color: cardInk(),
                      fontSize: type.body,
                      fontWeight: '600',
                    }}
                  >
                    {c().word}
                  </Text>
                  <Text
                    style={{
                      flex: 1,
                      color: cardQuiet(),
                      fontSize: type.caption,
                      numberOfLines: 1,
                    }}
                  >
                    {c().meaning}
                  </Text>
                  <Text style={{color: cardQuiet(), fontSize: type.caption}}>
                    {studyClock(c().atMs / 1000)}
                  </Text>
                </View>
              </LearnTap>
            )}
          </Each>
          <Button
            label={tr('See all {0} words', kept().length)}
            variant="soft"
            size="sm"
            onPress={() => navigate({name: 'vocabulary'})}
          />
        </LearnSection>
      </If>
      <If when={missing()}>
        {language => <Dictionary language={language()} />}
      </If>
    </>
  );
}

/** The share of the video known, how hard that makes it, its words by
 * state and the new ones said most. */
function Understanding(props: {
  detail: VideoDetail;
  onSeek: (seconds: number) => void;
  onWord: (text: string) => void;
}) {
  const d = () => props.detail;
  const percent = () => Math.round(d().known * 100);
  const parts = () => [
    {label: tr('New word'), count: d().newWords, color: WORD_COLORS.unknown},
    {
      label: tr('Being learnt'),
      count: d().learningWords,
      color: WORD_COLORS.learning,
    },
    {
      label: tr('Learnt'),
      count: Math.max(0, d().words - d().newWords - d().learningWords),
      color: tint('learnt'),
    },
  ];
  return (
    <LearnBox>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Text
          style={{color: cardInk(), fontSize: type.title, fontWeight: '700'}}
        >{`${percent()}%`}</Text>
        <Text style={{flex: 1, color: cardQuiet(), fontSize: type.caption}}>
          {tr('of what is said you know')}
        </Text>
        <StateChip label={LEVEL_NAMES()[d().level]} color={LEVELS[d().level]} />
      </View>
      <Meter value={d().known} color={LEVELS[d().level]} height={6} />
      <View
        style={{
          flexDirection: 'row',
          height: 6,
          borderRadius: 3,
          overflow: 'hidden',
        }}
      >
        <Each of={parts()}>
          {p => (
            <View
              style={{
                flex: Math.max(0.001, p().count),
                backgroundColor: p().color,
              }}
            />
          )}
        </Each>
      </View>
      <View
        style={{flexDirection: 'row', flexWrap: 'wrap', columnGap: space.md}}
      >
        <Each of={parts()}>
          {p => (
            <Text
              style={{color: p().color, fontSize: type.caption}}
            >{`${p().label} ${p().count}`}</Text>
          )}
        </Each>
      </View>
      <Text style={{color: cardQuiet(), fontSize: type.caption}}>
        {tr(
          '{0} different words, {1} new to you · {2} lines with just one new word',
          d().words,
          d().newWords,
          d().oneNew,
        )}
      </Text>
      <If when={d().perMinute >= 0}>
        <Text style={{color: cardQuiet(), fontSize: type.caption}}>
          {[
            tr('About {0} new words a minute', Math.round(d().perMinute)),
            ...(d().fast ? [tr('Fast speech')] : []),
          ].join(' · ')}
        </Text>
      </If>
      <If when={d().hardest >= 0}>
        <Button
          label={tr('Hardest from {0}', studyClock(d().hardest))}
          variant="soft"
          size="sm"
          onPress={() => props.onSeek(d().hardest)}
        />
      </If>
      <Button
        label={tr('Set your level for a truer picture')}
        variant="soft"
        size="sm"
        onPress={() => navigate({name: 'levelTest', language: d().language})}
      />
      <If when={d().often.some(w => !w.learning)}>
        <Text
          style={{color: cardInk(), fontSize: type.caption, fontWeight: '600'}}
        >
          {tr('Learn these first: the new words said most')}
        </Text>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <Each
            of={d()
              .often.filter(w => !w.learning)
              .slice(0, 8)}
          >
            {w => (
              <Button
                label={`${w().text} ×${w().count}`}
                variant="soft"
                size="sm"
                onPress={() => props.onWord(w().text)}
              />
            )}
          </Each>
        </View>
      </If>
    </LearnBox>
  );
}

/** The dictionary the video's subtitles need: to download, downloading,
 * or what went wrong. */
function Dictionary(props: {language: string}) {
  const pack = () =>
    learningState().packs.find(p => p.language === props.language);
  const name = () => packName(props.language);
  return (
    <LearnSection title={tr('Dictionary')}>
      <LearnBox>
        <Text style={{color: cardQuiet(), fontSize: type.caption}}>
          {tr(
            'These subtitles are in {0}. Download its dictionary to tap any word for its meaning, offline.',
            name(),
          )}
        </Text>
        <If
          when={pack()?.state === 'downloading' || pack()?.state === 'loading'}
        >
          <Meter
            value={Math.max(0, pack()?.progress ?? 0)}
            color={WORD_COLORS.learning}
            height={6}
          />
        </If>
        <If when={pack()?.state === 'failed'}>
          <Text style={{color: WORD_COLORS.hard, fontSize: type.caption}}>
            {tr('Failed: {0}', pack()?.error ?? '')}
          </Text>
        </If>
        <If
          when={pack()?.state !== 'downloading' && pack()?.state !== 'loading'}
        >
          <Button
            label={tr('Download the {0} dictionary', name())}
            variant="learn"
            onPress={() =>
              learningState().unlocked
                ? void downloadPack(props.language)
                : showLocked()
            }
          />
        </If>
      </LearnBox>
    </LearnSection>
  );
}

/** This video's key subtitles and how the subtitles behave while watching. */
function LinesTab(props: Inner) {
  const s = () => learningState();
  const keys = () => (props.detail()?.keyLines ?? []).slice(0, KEY_LINES);
  const flag = (name: string, on: boolean, locked = false) => {
    if (locked && !s().unlocked) return showLocked();
    Learning.setFlag(name, on);
    refreshLearning();
  };
  return (
    <>
      <LearnSection title={tr('Key lines of this video')}>
        <If
          when={s().unlocked}
          else={
            <Locked
              text={tr(
                'The key lines of each video come with the learning pack',
              )}
              buy
            />
          }
        >
          <Text style={{color: cardQuiet(), fontSize: type.caption}}>
            {keys().length > 0
              ? tr(
                  'Picked for you: one new word among words you know, in a line short enough to say along.',
                )
              : tr('No line stands out yet.')}
          </Text>
          <Each of={keys()}>
            {i => (
              <KeyLine
                index={i()}
                study={props.study}
                onSeek={props.onSeek}
                onLoop={line => props.onLoopLine(line)}
                onWord={props.onWord}
              />
            )}
          </Each>
          <Button
            label={tr('All subtitle lines')}
            icon="subtitles"
            variant="soft"
            size="sm"
            onPress={props.onOpenList}
          />
        </If>
      </LearnSection>
      <LearnSection title={tr('While watching')}>
        <LearnOption
          label={tr('Pause after each line')}
          checked={pauseEachLine()}
          onChange={on => useSwitch(pauseEachLine, on)}
        />
        <If when={props.second}>
          <LearnOption
            label={tr('Blur the translation')}
            checked={blurSecondary()}
            onChange={on => useSwitch(blurSecondary, on)}
          />
        </If>
        <LearnOption
          label={tr('Pinyin and kana')}
          checked={s().showPinyin}
          onChange={on => flag('pinyin', on)}
        />
        <LearnOption
          label={tr('Hard words only')}
          checked={s().hardWordsOnly}
          onChange={on => flag('hardWordsOnly', on, true)}
        />
      </LearnSection>
    </>
  );
}

/** A key line: when it is said, its words coloured by what is known, and a
 * way to loop it. */
function KeyLine(props: {
  index: number;
  study: LearningStudy;
  onSeek: (seconds: number) => void;
  onLoop: (line: LineSpan) => void;
  onWord: (text: string) => void;
}) {
  const line = () => props.study.lines()[props.index];
  const text = () => line()?.text.replace(/\n/g, ' ') ?? '';
  const words = () => WordCards.line(text()) ?? [];
  return (
    <LearnTap label={text()} onPress={() => props.onSeek(line()?.start ?? 0)}>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Text
          style={{
            color: cardQuiet(),
            fontSize: type.caption,
            fontVariant: ['tabular-nums'],
          }}
        >
          {studyClock(line()?.start ?? 0)}
        </Text>
        <View style={{flex: 1, flexDirection: 'row', flexWrap: 'wrap'}}>
          <Each of={words()}>
            {w => (
              <Text
                style={{
                  color: w().unknown
                    ? WORD_COLORS.unknown
                    : w().learning
                      ? WORD_COLORS.learning
                      : w().hard
                        ? WORD_COLORS.hard
                        : cardInk(),
                  fontSize: type.body,
                }}
              >
                {w().text}
              </Text>
            )}
          </Each>
        </View>
        <Button
          label={tr('Loop this line')}
          icon="repeatOnce"
          iconOnly
          size="sm"
          variant="video"
          onPress={() =>
            props.onLoop({
              index: props.index,
              start: line()?.start ?? 0,
              end: line()?.end ?? 0,
              seek: line()?.start ?? 0,
            })
          }
        />
      </View>
    </LearnTap>
  );
}
