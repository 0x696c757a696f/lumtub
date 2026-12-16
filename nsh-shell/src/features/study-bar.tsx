// The study over the video (lib/ui/study_bar.dart): which part and step
// it is at, what the step asks and the buttons to answer it.
import {type JSX, Text, View} from 'nsh';
import {Select} from 'nsh/base';
import {Shadow, Study} from 'lumtub-native';
import {tr} from '../app/l10n';
import {
  Button,
  CARD_INK,
  Icon,
  type IconName,
  CARD_QUIET,
  GlassCard,
  LearnChoices,
  space,
  StepCard,
  type,
  WORD_COLORS,
} from '../ui';
import {studyClock, type LearningStudy} from './study';

/** The lengths of a part, and the speeds of shadowing, the Flutter app's. */
const PART_LENGTHS = [60, 90, 120, 150, 180];
const SLOW_RATES = [0.75, 0.8, 0.85, 0.9, 1];
const RATINGS = [30, 70, 90];
const STEP_NAMES = () => [
  tr('Listen blind'),
  tr('With subtitles'),
  tr('Shadow'),
  tr('Listen again'),
];

export interface StudyBarProps {
  study: LearningStudy;
  /** Seconds into the video, and whether the video is recording a take. */
  position: number;
  width: number;
}

export function StudyBar(props: StudyBarProps) {
  const {study} = props;
  const run = study.view;
  return (
    <If when={run()}>
      {r => (
        <View
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            top: space.md,
            alignItems: 'center',
            pointerEvents: 'box-none',
          }}
        >
          <GlassCard width={Math.min(560, props.width - 24)}>
            <View style={{gap: space.sm, padding: space.md}}>
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.sm,
                }}
              >
                <Text
                  role="header"
                  style={{
                    flex: 1,
                    color: CARD_INK,
                    fontSize: type.body,
                    fontWeight: '700',
                  }}
                >
                  {tr(
                    'Study · part {0} of {1} · {2}–{3}',
                    r().unit + 1,
                    r().units,
                    studyClock(r().unitStart),
                    studyClock(r().unitEnd),
                  )}
                </Text>
                <LearnChoices
                  label={tr('Part length')}
                  items={PART_LENGTHS}
                  text={s => tr('{0} s', s)}
                  chosen={s => s === r().unitSeconds}
                  onPick={study.setUnitLength}
                />
                <Button
                  label={tr('Stop studying')}
                  icon="x"
                  iconOnly
                  size="sm"
                  variant="video"
                  onPress={study.stop}
                />
              </View>
              <View style={{flexDirection: 'row', gap: space.xs}}>
                <Each of={STEP_NAMES()}>
                  {(name, i) => (
                    <View style={{flex: 1}}>
                      <StepCard
                        compact
                        number={i() + 1}
                        title={name()}
                        detail=""
                        state={
                          r().done || i() < r().step
                            ? 'done'
                            : i() === r().step
                              ? 'now'
                              : 'later'
                        }
                        onPress={
                          i() === r().step ? undefined : () => study.goTo(i())
                        }
                      />
                    </View>
                  )}
                </Each>
              </View>
              <Body {...props} />
            </View>
          </GlassCard>
        </View>
      )}
    </If>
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

function Hint(props: {text: string}) {
  return (
    <Text style={{color: CARD_QUIET, fontSize: type.caption}}>
      {props.text}
    </Text>
  );
}

/** What the step asks, and its buttons. */
function Body(props: StudyBarProps) {
  const {study} = props;
  const run = () => study.view()!;
  const step = () =>
    run().done ? 4 : run().step === 3 && run().rating ? 5 : run().step;
  const hard = () => Study.hardAt(props.position) >= 0;
  const again = () => (
    <Button
      label={tr('Again')}
      icon="arrowCounterClockwise"
      variant="soft"
      onPress={study.replay}
    />
  );
  const skip = () => (
    <Button label={tr('Skip this step')} variant="soft" onPress={study.skip} />
  );
  return (
    <View style={{gap: space.sm}}>
      <If when={step() === 4}>
        <Hint
          text={
            run().rated < 0
              ? tr('This part is done.')
              : run().lastUnit
                ? tr(
                    'Every part is done. You understood about {0}% of the last one.',
                    run().rated,
                  )
                : tr(
                    'This part is done. You understood about {0}%.',
                    run().rated,
                  )
          }
        />
        <Row>
          <If when={!run().lastUnit}>
            <Button
              label={tr('Next part')}
              variant="learn"
              onPress={study.nextUnit}
            />
          </If>
          <Button
            label={tr('Study this part again')}
            variant="soft"
            onPress={() => study.goTo(0)}
          />
          <Button label={tr('Finish')} variant="soft" onPress={study.stop} />
        </Row>
      </If>
      <If when={step() === 0}>
        <Hint
          text={tr(
            'Listen to the first {0} s without subtitles, just for the gist. Then it goes on with subtitles.',
            Math.round(run().blindSeconds),
          )}
        />
        <Row>
          <If when={!run().revealed}>
            <Button
              label={tr('Show subtitles')}
              icon="eye"
              variant="soft"
              onPress={study.reveal}
            />
          </If>
          {again()}
          {skip()}
        </Row>
      </If>
      <If when={step() === 1}>
        <Hint
          text={tr(
            'Line by line with subtitles: it pauses after each one. Play a line again when it is unclear; a line played twice is marked hard.',
          )}
        />
        <Row>
          {again()}
          <Button
            label={hard() ? tr('Hard line') : tr('Mark as hard')}
            variant={hard() ? 'stop' : 'soft'}
            onPress={study.toggleHard}
          />
          <Text style={{color: WORD_COLORS.hard, fontSize: type.caption}}>
            {tr('{0} hard lines', run().hard)}
          </Text>
          {skip()}
        </Row>
      </If>
      <If when={step() === 2}>
        <Shadowing {...props} />
      </If>
      <If when={step() === 5}>
        <Hint text={tr('How much did you understand?')} />
        <Row>
          <Each of={RATINGS}>
            {p => (
              <Button
                label={tr('About {0}%', p())}
                variant="soft"
                onPress={() => study.rate(p())}
              />
            )}
          </Each>
          {again()}
        </Row>
      </If>
      <If when={step() === 3}>
        <Hint
          text={tr(
            'Now the whole part once more, without subtitles and at normal speed.',
          )}
        />
        <Row>
          {again()}
          {skip()}
        </Row>
      </If>
    </View>
  );
}

/** 跟读: the line said from its end, a little more each time. */
function Shadowing(props: StudyBarProps) {
  const {study} = props;
  const run = () => study.view()!;
  const last = () => run().shadowAt + 1 >= run().shadowLines;
  const recording = () => study.stage() === 'recording';
  return (
    <If
      when={run().shadowLines > 0 && run().chunks > 0}
      else={
        <Text style={{color: CARD_QUIET, fontSize: type.caption}}>
          {tr('No line to shadow.')}
        </Text>
      }
    >
      <Text style={{color: CARD_QUIET, fontSize: type.caption}}>
        {run().fromHard
          ? tr(
              'Say the hard lines after the video, slower, from the end: first the last words, then a little more each time.',
            )
          : tr(
              'No hard lines, so here is the longest one. Say it after the video, slower, from the end: first the last words, then a little more each time.',
            )}
      </Text>
      <View
        style={{
          padding: space.sm,
          borderRadius: 8,
          backgroundColor: 'rgba(255, 255, 255, 0.06)',
        }}
      >
        <Text style={{color: CARD_INK, fontSize: type.title}}>
          <If when={run().chunkBefore}>
            <Text style={{color: CARD_QUIET}}>{`${run().chunkBefore} `}</Text>
          </If>
          <Text style={{fontWeight: '700'}}>{run().chunkText}</Text>
        </Text>
        <Text style={{color: CARD_QUIET, fontSize: type.caption}}>
          {tr(
            'Line {0} of {1} · part {2} of {3}',
            run().shadowAt + 1,
            run().shadowLines,
            run().chunk + 1,
            run().chunks,
          )}
        </Text>
      </View>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          gap: space.sm,
          alignItems: 'center',
        }}
      >
        <Button
          label={tr('Again')}
          icon="arrowCounterClockwise"
          variant="soft"
          onPress={study.replay}
        />
        <If when={run().chunk + 1 < run().chunks}>
          <Button
            label={tr('A little more')}
            variant="soft"
            onPress={study.longer}
          />
        </If>
        <Button
          label={last() ? tr('Done shadowing') : tr('Next line')}
          variant="learn"
          onPress={study.nextLine}
        />
        <Button
          label={recording() ? tr('Stop recording') : tr('Record yourself')}
          icon={recording() ? 'stop' : 'microphoneStage'}
          variant={recording() ? 'stop' : 'soft'}
          onPress={() => void study.record()}
        />
        <Button
          label={tr('Skip this step')}
          variant="soft"
          onPress={study.skip}
        />
      </View>
      <LearnChoices
        label={tr('Shadowing speed')}
        items={SLOW_RATES}
        text={r => `${r}x`}
        chosen={r => Math.abs(r - run().slowRate) < 1e-6}
        onPick={study.setSlowRate}
      />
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
  /** The video has a second subtitle, and whether its blur is on and it shows. */
  second: boolean;
  blur: boolean;
  revealed: boolean;
  onStep: (skip: number) => void;
  onLoop: () => void;
  onReveal: () => void;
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
  const saves = () => [
    {value: '0', title: tr('Only my recording')},
    {value: '1', title: tr('The line, then my recording')},
    {
      value: '2',
      title: tr(
        'All {0} lines I recorded, each then mine',
        (study.takes(), Shadow.takes()),
      ),
    },
  ];
  return (
    <>
      {button(tr('Previous line'), 'skipBackFill', () => props.onStep(-1))}
      {button(tr('Replay this line'), 'arrowCounterClockwise', () =>
        props.onStep(0),
      )}
      {button(tr('Next line'), 'skipForward', () => props.onStep(1))}
      {button(tr('Loop this line'), 'repeatOnce', props.onLoop, props.looping)}
      {button(
        recording()
          ? tr('Stop recording')
          : tr('Record yourself saying this line'),
        recording() ? 'stop' : 'microphoneStage',
        () => void study.record(),
        recording(),
      )}
      <If when={(study.takes(), Shadow.takes() > 0)}>
        {button(
          tr('Compare with the original'),
          'waveform',
          () => void study.compare(),
          study.stage() === 'original' || study.stage() === 'mine',
        )}
        <Select
          accessibilityLabel={tr('Save the recording')}
          tooltip={tr('Save the recording')}
          items={saves()}
          value=""
          onChange={e => e.value && void study.save(Number(e.value))}
          offset={6}
          placement="top"
          popupClass="bg-popover border border-border rounded-(--radius-lg)"
          itemClass="text-popover-foreground rounded-(--radius) hover:bg-accent"
          trigger={
            <View
              class="rounded-(--radius) hover:bg-white/15"
              style={{
                width: props.width,
                height: 36,
                alignItems: 'center',
                justifyContent: 'center',
              }}
            >
              <Icon
                name="downloadSimple"
                size={props.iconSize}
                color="#ffffff"
              />
            </View>
          }
        />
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
