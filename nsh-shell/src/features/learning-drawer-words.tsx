// What the learning pack puts into the learning drawer
// (lib/ui/learning/learning_drawer_parts.dart): how much of the video the
// learner knows and its words, the vocabulary book, the dictionary its
// subtitles need, its key lines and how the subtitles behave.
import {fontScale, type JSX, signal, Text, View} from 'nsh';
import {
  Learning,
  type LineSpan,
  type OftenWord,
  Reviews,
  type VideoDetail,
  WordCards,
  type WordView,
} from 'lumtub-native';
import {clockOf} from '../app/clock';
import {tr} from '../app/l10n';
import {downloadPack, learningState, refreshLearning} from '../app/learning';
import {askLearning, buyLearningPack, showLocked} from '../app/learning-buy';
import {levelIn} from '../app/learning-study';
import {navigate} from '../app/nav';
import {blurSecondary, pauseEachLine, useSwitch} from '../app/preferences';
import {tv} from '../app/tv';
import {
  Button,
  display,
  Icon,
  type Ink,
  inkOf,
  Meter,
  OnOff,
  Panel,
  Pressable,
  ProgressBar,
  Reveal,
  space,
  StateChip,
  tint,
  type,
} from '../ui';
import {Price} from './learning-buy';
import {levelPick, packName} from './learning-settings';
import {SelectDialog} from './setting-tiles';
import {type LearningStudy, studyClock} from './study';
import {openVideoWord} from './word-card';

/** The words and lines the study tab previews. */
const PREVIEW_WORDS = 3;
const PREVIEW_LINES = 2;
/** The words of this video the vocabulary section lists. */
const HERE = 6;
/** How much before a word's moment it is played from, in seconds. */
const BEFORE = 1;
/** The text size from which a key line's time stands over it. */
const LARGE_TEXT = 1.45;
/** What each level of a video says, and its colour
 * (`LearningStyle.difficulty`). */
const LEVELS: [string, Ink][] = [
  ['Easy for you', 'learning'],
  ['Just right for learning', 'good'],
  ['Challenging', 'hard'],
  ['Difficult', 'hardest'],
  ['Very hard for now', 'forgot'],
];

/** A quiet line of small words. */
export function Quiet(props: {text: string; lines?: number; strong?: boolean}) {
  return (
    <Text
      class="text-muted-foreground"
      style={{
        fontSize: type.caption,
        lineHeight: 16,
        fontWeight: props.strong ? '600' : '400',
        numberOfLines: props.lines,
      }}
    >
      {props.text}
    </Text>
  );
}

/** What comes with the pack, under its lock. */
function Locked(props: {
  text: string;
  strong?: boolean;
  children?: JSX.Element;
}) {
  return (
    <Panel pad={space.md}>
      <View
        style={{flexDirection: 'row', alignItems: 'flex-start', gap: space.sm}}
      >
        <View style={{paddingTop: 2}}>
          <Icon name="lock" size={16} tone="muted-foreground" />
        </View>
        <View style={{flex: 1}}>
          <If when={props.strong} else={<Quiet text={props.text} />}>
            <Text
              class="text-foreground"
              style={{fontSize: type.body, lineHeight: 20, fontWeight: '600'}}
            >
              {props.text}
            </Text>
          </If>
        </View>
      </View>
      {props.children}
    </Panel>
  );
}

/** What the pack gives and costs, with the ways to buy it, in place of the
 * way to start. */
export function StudyLocked() {
  return (
    <Locked strong text={tr('Study mode is part of the learning pack')}>
      <Price size={15} />
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
        <Button
          label={tr('Buy the learning pack')}
          variant="primary"
          onPress={() => void buyLearningPack()}
        />
        <Button
          label={tr('I bought it: unlock')}
          variant="ghost"
          onPress={() => askLearning({name: 'claim'})}
        />
      </View>
    </Locked>
  );
}

/** Rows in a panel with a line between them. */
function Rows<T>(props: {of: T[]; children: (item: () => T) => JSX.Element}) {
  return (
    <Panel pad={0}>
      <View>
        <Each of={props.of}>
          {(item, i) => (
            <View class={i() > 0 ? 'border-t border-border' : ''}>
              {props.children(item)}
            </View>
          )}
        </Each>
      </View>
    </Panel>
  );
}

/** What the learner knows of a word, in words and by colour. */
const stateOf = (word: OftenWord, level: boolean) => {
  if (word.learning)
    return {label: tr('Being learnt'), color: inkOf('learning')};
  if (level && word.hard)
    return {label: tr('Above your level'), color: inkOf('hard')};
  return {label: tr('New word'), color: tint('muted-foreground')};
};

/** A new word of the video, how often it is said and what the learner knows
 * of it; pressed, it opens its card. [dot] tells a word above the level
 * too, by a mark before it. */
function OftenRow(props: {word: OftenWord; dot?: boolean}) {
  const state = () => stateOf(props.word, !!props.dot);
  const fresh = () => !props.word.learning && !props.word.hard;
  return (
    <Pressable
      look="band"
      accessibilityLabel={`${props.word.text}, ×${props.word.count}, ${state().label}`}
      onPress={() => openVideoWord(props.word.text)}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        minHeight: tv() ? 52 : 42,
        paddingHorizontal: space.md,
        paddingVertical: space.sm,
      }}
    >
      <If when={props.dot}>
        <View
          style={{
            width: 8,
            height: 8,
            borderRadius: 4,
            borderWidth: fresh() ? 1.5 : 0,
            borderColor: state().color,
            backgroundColor: fresh() ? undefined : state().color,
          }}
        />
      </If>
      <Text
        class="text-foreground"
        style={{
          flex: 1,
          fontSize: type.body,
          lineHeight: 20,
          fontWeight: props.dot ? '700' : '600',
        }}
      >
        {props.word.text}
        <Text
          class="text-muted-foreground"
          style={{
            fontSize: type.caption,
            fontWeight: '400',
            fontVariant: ['tabular-nums'],
          }}
        >{`  ×${props.word.count}`}</Text>
      </Text>
      <StateChip label={state().label} color={state().color} />
    </Pressable>
  );
}

/** What a key line needs of the drawer. */
interface LineProps {
  study: LearningStudy;
  /** Seconds into the video. */
  position: number;
  onSeek: (seconds: number) => void;
  onLoop: (line: LineSpan) => void;
}

/** Under the four steps: the first new words of the video and its first key
 * lines, each with a way to the tab that lists them. */
export function StudyPreview(
  props: LineProps & {
    detail?: VideoDetail;
    onTab: (tab: 'words' | 'lines') => void;
  },
) {
  const head = (title: string, tab: 'words' | 'lines') => (
    <View style={{flexDirection: 'row', alignItems: 'center'}}>
      <Text
        role="header"
        class="text-foreground"
        style={{
          flex: 1,
          fontSize: tv() ? type.title : type.body,
          lineHeight: tv() ? 24 : 20,
          fontWeight: '700',
        }}
      >
        {title}
      </Text>
      <View style={{marginEnd: -space.sm}}>
        <Button
          label={tr('See more')}
          icon="caretRight"
          iconAfter
          iconSize={12}
          size="sm"
          variant="ghost"
          muted
          onPress={() => props.onTab(tab)}
        />
      </View>
    </View>
  );
  return (
    <If when={props.detail}>
      {d => (
        <>
          <If when={d().often.length > 0}>
            <View style={{gap: space.xs}}>
              {head(tr('Words in this video ({0})', d().newWords), 'words')}
              <Rows of={d().often.slice(0, PREVIEW_WORDS)}>
                {word => <OftenRow word={word()} dot />}
              </Rows>
            </View>
          </If>
          <If when={d().keyLines.length > 0}>
            <View style={{gap: space.xs}}>
              {head(tr('Key lines ({0})', d().keyLines.length), 'lines')}
              <View style={{gap: space.sm}}>
                <Each of={d().keyLines.slice(0, PREVIEW_LINES)}>
                  {index => <KeyLine {...props} index={index()} />}
                </Each>
              </View>
            </View>
          </If>
        </>
      )}
    </If>
  );
}

/** How much of the video the learner knows, how hard that makes it, and the
 * new words said most: learnt first, they open up the most. */
export function Understanding(props: {detail?: VideoDetail}) {
  return (
    <If
      when={learningState().unlocked}
      else={
        <Locked
          text={tr(
            'See how much of this video you understand, and its key new words, with the learning pack',
          )}
        />
      }
    >
      <If when={props.detail}>{d => <Known detail={d()} />}</If>
    </If>
  );
}

function Known(props: {detail: VideoDetail}) {
  const d = () => props.detail;
  const picking = signal(false);
  const level = () => tr(LEVELS[d().level][0]);
  const color = () => inkOf(LEVELS[d().level][1]);
  const percent = () => `${Math.round(d().known * 100)}%`;
  const pace = () =>
    [
      tr('About {0} new words a minute', Math.round(d().perMinute)),
      ...(d().fast ? [tr('Fast speech')] : []),
      ...(d().hardest >= 0
        ? [tr('Hardest from {0}', studyClock(d().hardest))]
        : []),
    ].join(' · ');
  /** The language has levels, and the learner has none in it yet. */
  const unset = () =>
    (d().language === 'en' || Learning.levelNames(d().language).length > 0) &&
    levelIn(d().language) < 0;
  return (
    <Reveal gap={space.md}>
      <Panel pad={space.md}>
        <View
          accessible
          accessibilityLabel={`${percent()} ${tr('of what is said you know')}, ${level()}`}
          style={{gap: space.sm}}
        >
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              alignItems: 'center',
              justifyContent: 'space-between',
              columnGap: space.sm,
              rowGap: space.xs,
            }}
          >
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'baseline',
                gap: space.sm,
                flexShrink: 1,
              }}
            >
              <Text
                style={{
                  color: color(),
                  fontSize: display.sm,
                  lineHeight: 30,
                  fontWeight: '800',
                  fontVariant: ['tabular-nums'],
                }}
              >
                {percent()}
              </Text>
              <View style={{flexShrink: 1}}>
                <Quiet text={tr('of what is said you know')} />
              </View>
            </View>
            <StateChip label={level()} color={color()} />
          </View>
          <Meter value={d().known} color={color()} height={5} />
        </View>
        <WordMix detail={d()} />
        <View style={{gap: space.xs, marginTop: -space.xs}}>
          <Quiet
            text={tr(
              '{0} different words, {1} new to you · {2} lines with just one new word',
              d().words,
              d().newWords,
              d().oneNew,
            )}
          />
          <If when={d().perMinute >= 0}>
            <Quiet text={pace()} />
          </If>
          <If when={unset()}>
            <View style={{flexDirection: 'row', marginStart: -space.md}}>
              <Button
                label={tr('Set your level for a truer picture')}
                icon="graduationCap"
                size="sm"
                variant="ghost"
                onPress={() => picking.set(true)}
              />
            </View>
          </If>
        </View>
      </Panel>
      <If when={d().often.length > 0}>
        <View style={{gap: space.sm}}>
          <Quiet
            strong
            text={tr('Learn these first: the new words said most')}
          />
          <Rows of={d().often}>{word => <OftenRow word={word()} />}</Rows>
        </View>
      </If>
      <If when={picking()}>
        <SelectDialog
          title={
            d().language === 'en'
              ? tr('My English level')
              : tr('My level in {0}', packName(d().language))
          }
          {...levelPick(d().language)}
          onDone={() => picking.set(false)}
        />
      </If>
    </Reveal>
  );
}

/** The video's different words as one bar in three parts, new, being learnt
 * and learnt, with what each counts. */
function WordMix(props: {detail: VideoDetail}) {
  const parts = () => {
    const {words, newWords, learningWords} = props.detail;
    return [
      {
        label: tr('New word'),
        count: Math.max(0, newWords - learningWords),
        color: tint('muted-foreground', 0.75),
      },
      {
        label: tr('Being learnt'),
        count: learningWords,
        color: inkOf('learning'),
      },
      {
        label: tr('Learnt'),
        count: Math.max(0, words - newWords),
        color: tint('foreground', 0.16),
      },
    ];
  };
  return (
    <View
      accessible
      accessibilityLabel={parts()
        .map(p => `${p.count} ${p.label}`)
        .join(', ')}
      style={{gap: space.sm}}
    >
      <View
        style={{
          flexDirection: 'row',
          gap: 2,
          height: 8,
          borderRadius: 4,
          overflow: 'hidden',
        }}
      >
        <Each of={parts().filter(p => p.count > 0)}>
          {p => <View style={{flex: p().count, backgroundColor: p().color}} />}
        </Each>
      </View>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          columnGap: space.md,
          rowGap: space.xs,
        }}
      >
        <Each of={parts()}>
          {p => (
            <View style={{flexDirection: 'row', alignItems: 'center', gap: 6}}>
              <View
                style={{
                  width: 8,
                  height: 8,
                  borderRadius: 2,
                  backgroundColor: p().color,
                }}
              />
              <Text
                class="text-muted-foreground"
                style={{
                  fontSize: type.caption,
                  lineHeight: 16,
                  fontWeight: '600',
                }}
              >
                <Text
                  class="text-foreground"
                  style={{fontWeight: '700', fontVariant: ['tabular-nums']}}
                >
                  {`${p().count} `}
                </Text>
                {p().label}
              </Text>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

/** The words kept from this video, newest first, and the whole book. */
export function Vocabulary(props: {
  video: string;
  onSeek: (seconds: number) => void;
}) {
  const here = () => (
    learningState().wordsSaved,
    Reviews.book()
      .filter(c => c.video === props.video)
      .slice(0, HERE)
  );
  return (
    <View style={{gap: space.xs}}>
      <If
        when={here().length > 0}
        else={
          <Panel pad={space.md}>
            <Quiet
              text={tr(
                'Tap a word in the subtitles, then Add to vocabulary book: it keeps the line and the moment.',
              )}
            />
          </Panel>
        }
      >
        <Rows of={here()}>
          {card => (
            <Pressable
              look="band"
              accessibilityLabel={card().word}
              onPress={() =>
                props.onSeek(Math.max(0, card().atMs / 1000 - BEFORE))
              }
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.lg,
                minHeight: tv() ? 56 : 44,
                paddingHorizontal: space.md,
                paddingVertical: space.xs,
              }}
            >
              <View style={{flex: 1}}>
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: type.body,
                    lineHeight: 20,
                    fontWeight: '600',
                    numberOfLines: 1,
                  }}
                >
                  {card().reading
                    ? `${card().word}  ${card().reading}`
                    : card().word}
                </Text>
                <If when={card().meaning}>
                  <Quiet text={card().meaning} lines={1} />
                </If>
              </View>
              <Quiet text={clockOf(card().atMs)} />
            </Pressable>
          )}
        </Rows>
      </If>
      <View style={{flexDirection: 'row'}}>
        <Button
          label={tr('See all {0} words', learningState().wordsSaved)}
          variant="ghost"
          onPress={() => navigate({name: 'vocabulary'})}
        />
      </View>
    </View>
  );
}

/** The dictionary the video's subtitles need: to download, downloading, or
 * what went wrong. */
export function Dictionary(props: {language: string}) {
  const pack = () =>
    learningState().packs.find(p => p.language === props.language);
  const name = () => packName(props.language);
  const busy = () =>
    pack()?.state === 'downloading' || pack()?.state === 'loading';
  return (
    <Panel pad={space.md}>
      <Quiet
        text={tr(
          'These subtitles are in {0}. Download its dictionary to tap any word for its meaning, offline.',
          name(),
        )}
      />
      <If
        when={busy()}
        else={
          <View style={{flexDirection: 'row'}}>
            <Button
              label={tr('Download the {0} dictionary', name())}
              icon="downloadSimple"
              variant="primary"
              onPress={() =>
                learningState().unlocked
                  ? void downloadPack(props.language)
                  : showLocked()
              }
            />
          </View>
        }
      >
        <ProgressBar
          value={Math.max(0, pack()?.progress ?? 0)}
          indeterminate={(pack()?.progress ?? -1) < 0}
          label={tr('Downloading…')}
        />
      </If>
      <If when={pack()?.state === 'failed'}>
        <Text
          class="text-destructive"
          style={{fontSize: type.caption, lineHeight: 16}}
        >
          {tr('Failed: {0}', pack()?.error ?? '')}
        </Text>
      </If>
    </Panel>
  );
}

/** The few lines most worth studying closely, each to jump to or loop, and
 * the way to the whole list. */
export function KeyLines(
  props: LineProps & {detail?: VideoDetail; onAll: () => void},
) {
  const picks = () => props.detail?.keyLines ?? [];
  return (
    <View style={{gap: space.sm}}>
      <If
        when={learningState().unlocked}
        else={
          <Locked
            text={tr('The key lines of each video come with the learning pack')}
          />
        }
      >
        <Quiet
          text={tr(
            'Picked for you: one new word among words you know, in a line short enough to say along.',
          )}
        />
        <If
          when={picks().length > 0}
          else={
            // Still counting says so at the top of the panel, not "none".
            <If when={props.detail}>
              <Quiet text={tr('No line stands out yet.')} />
            </If>
          }
        >
          <Reveal gap={space.sm}>
            <Each of={picks()}>
              {index => <KeyLine {...props} index={index()} />}
            </Each>
          </Reveal>
        </If>
      </If>
      <View style={{flexDirection: 'row'}}>
        <Button
          label={tr('All subtitle lines')}
          icon="listDashes"
          iconSize={16}
          variant="ghost"
          onPress={props.onAll}
        />
      </View>
    </View>
  );
}

/** A key line: when it is said, the line with its new and learnt words
 * marked as in the subtitles, and a way to loop it. */
function KeyLine(props: LineProps & {index: number}) {
  const line = () => props.study.lines()[props.index];
  const start = () => line()?.start ?? 0;
  const end = () => line()?.end ?? 0;
  /** A little early, so that the first sound is not clipped. */
  const from = () => Math.max(0, start() - 0.08);
  const text = () => line()?.text.replace(/\n/g, ' ') ?? '';
  const now = () => props.position >= start() && props.position < end();
  const large = () => fontScale() > LARGE_TEXT;
  const words = (): Partial<WordView>[] =>
    WordCards.keyLine(text()) ?? [{text: text()}];
  const said = () => (
    <Text
      class="text-foreground"
      style={{
        flex: large() ? undefined : 1,
        fontSize: type.body,
        lineHeight: 20,
      }}
    >
      <Each of={words()}>
        {word => {
          const fresh = () => word().unknown && !word().learning;
          return (
            <Text
              style={{
                color: word().learning ? inkOf('learning') : undefined,
                fontWeight: fresh() || word().learning ? '600' : undefined,
                textDecorationLine: fresh() ? 'underline' : 'none',
                textDecorationStyle: 'dotted',
                textDecorationColor: tint('muted-foreground'),
              }}
            >
              {word().text}
            </Text>
          );
        }}
      </Each>
    </Text>
  );
  const loop = () => (
    <Button
      label={tr('Loop this line')}
      icon="repeatOnce"
      iconOnly
      iconSize={tv() ? 20 : 16}
      size="sm"
      variant="ghost"
      onPress={() =>
        props.onLoop({
          index: props.index,
          start: start(),
          end: end(),
          seek: from(),
        })
      }
    />
  );
  return (
    <Pressable
      look="tile"
      accessibilityLabel={text()}
      onPress={() => props.onSeek(from())}
      style={{alignItems: 'stretch'}}
    >
      <View
        class={`${now() ? '' : 'bg-low'} rounded-(--radius-lg) border`}
        style={{
          flexDirection: large() ? 'column' : 'row',
          alignItems: large() ? 'stretch' : 'flex-start',
          gap: large() ? space.xs : space.sm,
          paddingStart: space.md,
          paddingEnd: space.xs,
          paddingVertical: space.sm,
          borderColor: now() ? tint('primary', 0.6) : tint('border'),
          backgroundColor: now() ? tint('primary', 0.08) : undefined,
        }}
      >
        <If
          when={large()}
          else={
            <>
              <View style={{paddingTop: 2}}>
                <Quiet text={studyClock(start())} />
              </View>
              {said()}
              {loop()}
            </>
          }
        >
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              justifyContent: 'space-between',
            }}
          >
            <Quiet text={studyClock(start())} />
            {loop()}
          </View>
          {said()}
        </If>
      </View>
    </Pressable>
  );
}

/** A switch with what it does under its name. */
function Option(props: {
  label: string;
  detail: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  // The whole row turns it, one stop for a screen reader and a remote.
  return (
    <Pressable
      look="row"
      role="switch"
      accessibilityLabel={props.label}
      accessibilityState={{checked: props.on}}
      onPress={() => props.onChange(!props.on)}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.lg,
        minHeight: tv() ? 0 : 64,
        paddingVertical: space.sm,
      }}
    >
      <View style={{flex: 1}}>
        <Text
          class="text-foreground"
          style={
            tv()
              ? {fontSize: type.title, lineHeight: 24}
              : {fontSize: type.body, lineHeight: 20}
          }
        >
          {props.label}
        </Text>
        <Quiet text={props.detail} />
      </View>
      <View importantForAccessibility="no-hide-descendants">
        <OnOff
          inRow
          label={props.label}
          checked={props.on}
          onChange={props.onChange}
        />
      </View>
    </Pressable>
  );
}

/** How the subtitles behave while watching; the word aids are here too once
 * a dictionary is in. */
export function WatchingOptions() {
  const s = learningState;
  const flag = (name: string, on: boolean) => {
    Learning.setFlag(name, on);
    refreshLearning();
  };
  return (
    <View>
      <Option
        label={tr('Pause after each line')}
        detail={tr('Playback pauses as each subtitle line ends.')}
        on={pauseEachLine()}
        onChange={on => useSwitch(pauseEachLine, on)}
      />
      <Option
        label={tr('Blur the translation')}
        detail={tr('Hover over the second subtitle or tap it to see it.')}
        on={blurSecondary()}
        onChange={on => useSwitch(blurSecondary, on)}
      />
      <If when={s().anyDictionary}>
        <Option
          label={tr('Pinyin and kana')}
          detail={tr(
            'Above each Chinese or Japanese word. Tap any word to look it up.',
          )}
          on={s().showPinyin}
          onChange={on => flag('pinyin', on)}
        />
        <If when={s().unlocked}>
          <Option
            label={tr('Hard words only')}
            detail={tr(
              'Only the words you may miss by ear are shown; the others wait as gaps you can tap.',
            )}
            on={s().hardWordsOnly}
            onChange={on => flag('hardWordsOnly', on)}
          />
        </If>
      </If>
    </View>
  );
}
