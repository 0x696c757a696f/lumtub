// The study under the video (lib/ui/study_bar.dart): which part and step
// it is at, what the step asks and the buttons to answer it; and the
// buttons of the player's bar for learning a line.
import {type JSX, signal, Text, View} from 'nsh';
import {Shadow, Study} from 'lumtub-native';
import {grown, watchesLikePhone} from '../app/form';
import {felt} from '../app/haptics';
import {tr} from '../app/l10n';
import {learningState} from '../app/learning';
import {tv} from '../app/tv';
import {
  Button,
  Choice,
  fingers,
  Icon,
  type IconName,
  moving,
  Panel,
  Pressable,
  space,
  tint,
  type,
  VideoSelect,
} from '../ui';
import {studyClock, type LearningStudy} from './study';

/** The lengths of a part, and the speeds of shadowing, the Flutter app's. */
const PART_LENGTHS = [60, 90, 120, 150, 180];
const SLOW_RATES = [0.75, 0.8, 0.85, 0.9, 1];
const RATINGS = [30, 70, 90];
/** The widths from which the way back into a study stands beside its line,
 * and the four steps in one row. */
const BESIDE = 580;
const ONE_ROW = 420;

/** The four steps by name. */
export const STEP_NAMES = () => [
  tr('Listen blind'),
  tr('With subtitles'),
  tr('Shadow'),
  tr('Listen again'),
];

/** Where the study of a video stopped, in words. */
export const stoppedAt = (at: {unitStart: number; step: number}) =>
  tr(
    'Study stopped at {0}, step {1} of 4: {2}',
    studyClock(at.unitStart),
    at.step + 1,
    STEP_NAMES()[at.step],
  );

/** The height of the study's buttons: Material's under a finger. */
const BUTTON = 38;
const tall = () => (fingers() ? undefined : BUTTON);
/** How far round a step a finger still meets it: half the gap between two
 * rows of them, more where nothing is beside it. */
const STEP_REACH = {near: 2, far: 10};

export interface StudyBarProps {
  study: LearningStudy;
  /** Seconds into the video. */
  position: number;
}

/** The bar under the player while a part of the video is studied; or, when
 * the video's study stopped before, a line to go on with it. Nothing
 * otherwise. */
export function StudyBar(props: StudyBarProps) {
  const width = signal(0);
  const wide = (from: number) => width() >= grown(from);
  const resume = () =>
    learningState().unlocked ? props.study.idle() : undefined;
  return (
    <If when={props.study.view() ?? resume()}>
      <View style={{paddingTop: space.md}}>
        <Panel pad={watchesLikePhone() ? space.md : space.lg}>
          <View onLayout={e => width.set(e.bounds.size.width)}>
            <If
              when={props.study.view()}
              else={
                <If when={resume()}>
                  {at => (
                    <Resume
                      study={props.study}
                      text={stoppedAt(at())}
                      beside={wide(BESIDE)}
                    />
                  )}
                </If>
              }
            >
              <Studying {...props} oneRow={wide(ONE_ROW)} />
            </If>
          </View>
        </Panel>
      </View>
    </If>
  );
}

const Cap = () => (
  <Icon name="graduationCap" size={tv() ? 22 : 20} tone="primary" />
);

/** Where the study stopped, with the ways to go on. */
function Resume(props: {study: LearningStudy; text: string; beside: boolean}) {
  const {study} = props;
  return (
    <View
      style={{
        flexDirection: props.beside ? 'row' : 'column',
        alignItems: props.beside ? 'center' : 'stretch',
        gap: space.md,
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          gap: space.sm,
          flex: props.beside ? 1 : undefined,
        }}
      >
        <View style={{paddingTop: 2}}>
          <Cap />
        </View>
        <Text
          class="text-foreground"
          style={{
            flex: 1,
            fontSize: type.body,
            lineHeight: 20,
            numberOfLines: 3,
          }}
        >
          {props.text}
        </Text>
      </View>
      <Row>
        <Button
          label={tr('Go on')}
          variant="primary"
          height={tall()}
          onPress={felt(() => study.start({resume: true}))}
        />
        <Button
          label={tr('From the start')}
          height={tall()}
          onPress={felt(() => study.start({fromStart: true}))}
        />
        <Button
          label={tr('Forget')}
          icon="x"
          iconOnly
          iconSize={18}
          variant="ghost"
          onPress={felt(study.forget)}
        />
      </Row>
    </View>
  );
}

/** A wrapping row of buttons. */
function Row(props: {children?: JSX.Element}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        gap: space.sm,
        alignItems: 'center',
      }}
    >
      {props.children}
    </View>
  );
}

function Studying(props: StudyBarProps & {oneRow: boolean}) {
  const {study} = props;
  const run = () => study.view()!;
  return (
    <View style={{gap: space.md}}>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Cap />
        <Text
          role="header"
          class="text-foreground"
          style={{
            flex: 1,
            fontSize: tv() ? type.title : type.body,
            lineHeight: tv() ? 24 : 20,
            fontWeight: '700',
            numberOfLines: 2,
          }}
        >
          {tr(
            'Study · part {0} of {1} · {2}–{3}',
            run().unit + 1,
            run().units,
            studyClock(run().unitStart),
            studyClock(run().unitEnd),
          )}
        </Text>
        <Choice
          label={tr('Part length')}
          sheet
          says={tr('{0} s', run().unitSeconds)}
          items={PART_LENGTHS.map(s => ({
            value: String(s),
            title: tr('Parts of about {0} s', s),
          }))}
          value={String(run().unitSeconds)}
          onChange={s => study.setUnitLength(Number(s))}
        />
        <Button
          label={tr('Stop studying')}
          icon="x"
          iconOnly
          iconSize={18}
          variant="ghost"
          onPress={felt(study.stop)}
        />
      </View>
      <Steps study={study} oneRow={props.oneRow} />
      <Body {...props} />
    </View>
  );
}

/** The four steps in a row, or two by two where they would be cut short:
 * those done in a faint green, the one now in green; a press goes there. */
function Steps(props: {study: LearningStudy; oneRow: boolean}) {
  const run = () => props.study.view()!;
  const now = () => (run().done ? STEP_NAMES().length : run().step);
  const reach = (beside: boolean) =>
    beside && !props.oneRow ? STEP_REACH.near : STEP_REACH.far;
  const step = (name: () => string, i: () => number) => {
    const here = () => i() === now();
    const line = () =>
      here()
        ? tint('ink-learning')
        : i() < now()
          ? tint('ink-learning', 0.45)
          : tint('border');
    return (
      <Pressable
        look={fingers() ? 'inline' : 'row'}
        hitSlop={{top: reach(i() > 1), bottom: reach(i() < 2)}}
        accessibilityLabel={tr('{0}. {1}', i() + 1, name())}
        accessibilityState={{selected: here()}}
        onPress={felt(() => props.study.goTo(i()))}
        style={{
          flexGrow: 1,
          flexBasis: props.oneRow ? 0 : '40%',
          alignItems: 'stretch',
          gap: space.xs,
          padding: space.xs,
          backgroundColor: 'transparent',
        }}
      >
        <View
          class={moving('transition-colors')}
          style={{
            height: tv() ? 5 : 4,
            borderRadius: 2,
            backgroundColor: line(),
          }}
        />
        <Text
          class={here() ? 'text-foreground' : 'text-muted-foreground'}
          style={{
            fontSize: tv() ? type.body : type.caption,
            lineHeight: tv() ? 20 : 16,
            fontWeight: here() ? '700' : '500',
            numberOfLines: 1,
          }}
        >
          {tr('{0}. {1}', i() + 1, name())}
        </Text>
      </Pressable>
    );
  };
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: props.oneRow ? 'nowrap' : 'wrap',
        columnGap: space.sm,
        rowGap: space.xs,
      }}
    >
      <Each of={STEP_NAMES()}>{step}</Each>
    </View>
  );
}

/** What a step asks, over its buttons. */
function Ask(props: {text: string; children?: JSX.Element}) {
  return (
    <View style={{gap: space.sm}}>
      <Text
        class="text-foreground"
        style={{fontSize: type.body, lineHeight: 20}}
      >
        {props.text}
      </Text>
      {props.children}
    </View>
  );
}

function Again(props: {study: LearningStudy}) {
  return (
    <Button
      label={tr('Again')}
      icon="arrowCounterClockwise"
      iconSize={16}
      height={tall()}
      onPress={felt(props.study.replay)}
    />
  );
}

function Skip(props: {study: LearningStudy}) {
  return (
    <Button
      label={tr('Skip this step')}
      variant="ghost"
      height={tall()}
      onPress={felt(props.study.skip)}
    />
  );
}

/** What the step asks, and its buttons. */
function Body(props: StudyBarProps) {
  const {study} = props;
  const run = () => study.view()!;
  return (
    <If when={!run().done} else={<Finished study={study} />}>
      <If when={run().step === 0}>
        <Ask
          text={tr(
            'Listen to the first {0} s without subtitles, just for the gist. Then it goes on with subtitles.',
            Math.round(run().blindSeconds),
          )}
        >
          <Row>
            <If when={!run().revealed}>
              <Button
                label={tr('Show subtitles')}
                icon="eye"
                iconSize={16}
                variant="tonal"
                height={tall()}
                onPress={felt(study.reveal)}
              />
            </If>
            <Again study={study} />
            <Skip study={study} />
          </Row>
        </Ask>
      </If>
      <If when={run().step === 1}>
        <Ask
          text={tr(
            'Line by line with subtitles: it pauses after each one. Play a line again when it is unclear; a line played twice is marked hard.',
          )}
        >
          <Row>
            <Again study={study} />
            <MarkHard {...props} />
            <Text
              class="text-muted-foreground"
              style={{
                fontSize: type.caption,
                lineHeight: 16,
                fontWeight: '600',
              }}
            >
              {tr('{0} hard lines', run().hard)}
            </Text>
            <Skip study={study} />
          </Row>
        </Ask>
      </If>
      <If when={run().step === 2}>
        <Shadowing study={study} />
      </If>
      <If when={run().step === 3}>
        <Ask
          text={
            run().rating
              ? tr('How much did you understand?')
              : tr(
                  'Now the whole part once more, without subtitles and at normal speed.',
                )
          }
        >
          <Row>
            <Each of={run().rating ? RATINGS : []}>
              {percent => (
                <Button
                  label={tr('About {0}%', percent())}
                  variant="tonal"
                  height={tall()}
                  onPress={felt(() => study.rate(percent()))}
                />
              )}
            </Each>
            <Again study={study} />
            <If when={!run().rating}>
              <Skip study={study} />
            </If>
          </Row>
        </Ask>
      </If>
    </If>
  );
}

/** What was understood of a part once it is done, and what to do next. */
function Finished(props: {study: LearningStudy}) {
  const {study} = props;
  const run = () => study.view()!;
  const text = () => {
    if (run().rated < 0) return tr('This part is done.');
    return run().lastUnit
      ? tr(
          'Every part is done. You understood about {0}% of the last one.',
          run().rated,
        )
      : tr('This part is done. You understood about {0}%.', run().rated);
  };
  return (
    <Ask text={text()}>
      <Row>
        <If when={!run().lastUnit}>
          <Button
            label={tr('Next part')}
            variant="primary"
            height={tall()}
            onPress={felt(study.nextUnit)}
          />
        </If>
        <Button
          label={tr('Study this part again')}
          height={tall()}
          onPress={felt(() => study.goTo(0))}
        />
        <Button
          label={tr('Finish')}
          variant="ghost"
          height={tall()}
          onPress={felt(study.stop)}
        />
      </Row>
    </Ask>
  );
}

/** Marks the line now as hard, or no longer. */
function MarkHard(props: StudyBarProps) {
  // -1 between the part's lines, where there is nothing to mark.
  const hard = () => Study.hardAt(props.position);
  const marked = () => hard() === 1;
  return (
    <Button
      label={marked() ? tr('Hard line') : tr('Mark as hard')}
      glyph={size => (
        <Icon
          name="star"
          size={size}
          fill={marked()}
          color={marked() ? tint('ink-hard') : undefined}
          tone="foreground"
        />
      )}
      iconSize={16}
      hue={marked() ? 'ink-hard' : undefined}
      height={tall()}
      disabled={hard() < 0}
      onPress={felt(props.study.toggleHard)}
    />
  );
}

/** Shadowing: the line said from its end, a little more each time. */
function Shadowing(props: {study: LearningStudy}) {
  const {study} = props;
  const run = () => study.view()!;
  const last = () => run().shadowAt + 1 >= run().shadowLines;
  const recording = () => study.stage() === 'recording';
  return (
    <If
      when={run().shadowLines > 0 && run().chunks > 0}
      else={
        <Ask text={tr('No line to shadow.')}>
          <Row>
            <Skip study={study} />
          </Row>
        </Ask>
      }
    >
      <Ask
        text={
          run().fromHard
            ? tr(
                'Say the hard lines after the video, slower, from the end: first the last words, then a little more each time.',
              )
            : tr(
                'No hard lines, so here is the longest one. Say it after the video, slower, from the end: first the last words, then a little more each time.',
              )
        }
      >
        <View
          class="bg-muted border border-border rounded-(--radius)"
          style={{
            gap: space.xs,
            paddingHorizontal: space.md,
            paddingVertical: space.sm,
          }}
        >
          <Text
            class="text-foreground"
            style={{
              fontSize: tv() ? type.titleLarge : type.title,
              lineHeight: tv() ? 28 : 24,
              fontWeight: '700',
            }}
          >
            <If when={run().chunkBefore}>
              <Text class="text-muted-foreground" style={{fontWeight: '600'}}>
                {`${run().chunkBefore} `}
              </Text>
            </If>
            {run().chunkText}
          </Text>
          <Text
            class="text-muted-foreground"
            style={{
              fontSize: type.caption,
              lineHeight: 16,
              fontWeight: '600',
              fontVariant: ['tabular-nums'],
            }}
          >
            {tr(
              'Line {0} of {1} · part {2} of {3}',
              run().shadowAt + 1,
              run().shadowLines,
              run().chunk + 1,
              run().chunks,
            )}
          </Text>
        </View>
        <Row>
          <Again study={study} />
          <If when={run().chunk + 1 < run().chunks}>
            <Button
              label={tr('A little more')}
              icon="plus"
              iconSize={16}
              variant="tonal"
              height={tall()}
              onPress={felt(study.longer)}
            />
          </If>
          <Button
            label={last() ? tr('Done shadowing') : tr('Next line')}
            variant="tonal"
            height={tall()}
            onPress={felt(study.nextLine)}
          />
          <Button
            label={recording() ? tr('Stop recording') : tr('Record yourself')}
            glyph={size => (
              <Icon
                name={recording() ? 'stop' : 'microphoneStage'}
                size={size}
                tone={recording() ? 'destructive' : 'foreground'}
              />
            )}
            iconOnly={!tv()}
            iconSize={tv() ? 18 : 20}
            variant={tv() ? 'secondary' : 'ghost'}
            onPress={() => void study.record()}
          />
          <Choice
            label={tr('Shadowing speed')}
            sheet
            height={BUTTON}
            says={`${run().slowRate}x`}
            items={SLOW_RATES.map(rate => ({
              value: String(rate),
              title: `${rate}x`,
            }))}
            value={String(run().slowRate)}
            onChange={rate => study.setSlowRate(Number(rate))}
          />
          <Skip study={study} />
        </Row>
      </Ask>
    </If>
  );
}

export interface LineControlsProps {
  study: LearningStudy;
  /** The buttons' width and icon size, as the bar's other buttons. */
  width: number;
  iconSize: number;
  /** The line now loops. */
  looping: boolean;
  /** The line buttons show (pause after each line), not the eye alone. */
  lines: boolean;
  /** The video has a second subtitle, and whether its blur is on and it shows. */
  second: boolean;
  blur: boolean;
  revealed: boolean;
  onStep: (skip: number) => void;
  onLoop: () => void;
  onReveal: () => void;
  /** Few buttons, for a narrow bar: replaying the line, saying it and the
   * translation, not stepping or looping (`few`). */
  few?: boolean;
}

/** The player bar's buttons for learning a line: to the one before, this
 * one again, the next, its loop, saying it and hearing the take, and the
 * blurred translation. */
export function LineControls(props: LineControlsProps) {
  const {study} = props;
  const recording = () => study.stage() === 'recording';
  const button = (
    label: string,
    icon: IconName,
    onPress: () => void,
    active = false,
  ) => (
    <Button
      label={label}
      icon={icon}
      iconOnly
      variant="video"
      active={active}
      width={props.width}
      iconSize={props.iconSize}
      onPress={onPress}
    />
  );
  const saves = () => {
    const taken = (study.takes(), Shadow.takes());
    return [
      {value: '0', title: tr('Only my recording')},
      {value: '1', title: tr('The line, then my recording')},
      ...(taken > 1
        ? [
            {
              value: '2',
              title: tr('All {0} lines I recorded, each then mine', taken),
            },
          ]
        : []),
    ];
  };
  return (
    <>
      <If when={props.lines && !props.few}>
        {button(tr('Previous line'), 'skipBackFill', () => props.onStep(-1))}
      </If>
      <If when={props.lines}>
        {button(tr('Replay this line'), 'arrowCounterClockwise', () =>
          props.onStep(0),
        )}
      </If>
      <If when={props.lines && !props.few}>
        {button(tr('Next line'), 'skipForward', () => props.onStep(1))}
        {button(
          tr('Loop this line'),
          'repeatOnce',
          props.onLoop,
          props.looping,
        )}
      </If>
      <If when={props.lines}>
        {button(
          recording()
            ? tr('Stop recording')
            : tr('Record yourself saying this line'),
          recording() ? 'stop' : 'microphoneStage',
          () => void study.record(),
          recording(),
        )}
      </If>
      <If when={props.lines && (study.takes(), Shadow.takes() > 0)}>
        {button(
          tr('Compare with the original'),
          'waveform',
          () => void study.compare(),
          study.stage() === 'original' || study.stage() === 'mine',
        )}
        <VideoSelect
          label={tr('Save the recording')}
          items={saves()}
          value=""
          onChange={value => value && void study.save(Number(value))}
          style={{width: props.width, paddingHorizontal: 0}}
        >
          <Icon name="downloadSimple" size={props.iconSize} tone="on-video" />
        </VideoSelect>
      </If>
      <If when={props.second && props.blur}>
        {button(
          props.revealed
            ? tr('Hide the translation')
            : tr('Show the translation'),
          props.revealed ? 'eyeSlash' : 'eye',
          props.onReveal,
        )}
      </If>
    </>
  );
}
