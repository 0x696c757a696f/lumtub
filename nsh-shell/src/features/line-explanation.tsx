// A subtitle line explained by the AI, in a panel of its own or pinned
// beside the video (lib/ui/learning/line_explanation.dart
// `showLineExplanation`, `ExplanationDock`).
import {
  Clipboard,
  effect,
  Scroll,
  type ScrollRef,
  signal,
  Text,
  token,
  untracked,
  View,
} from 'nsh';
import {Reviews, WordCards} from 'lumtub-native';
import {felt} from '../app/haptics';
import {isPhone, textGrowth, touchFirst} from '../app/form';
import {learningState, refreshLearning} from '../app/learning';
import {lineAround, linePlayer} from '../app/line-player';
import {showLocked} from '../app/learning-buy';
import {language, tr, trMessage} from '../app/l10n';
import {sendToAnki} from '../app/learning-anki';
import {EASE_OUT_CUBIC_POINTS, EXPAND} from '../app/motion';
import {playing, type WatchTarget} from '../app/nav';
import {say} from '../app/say';
import {tv} from '../app/tv';
import {noteDraft} from './video-notes';
import {
  smoothWheel,
  Button,
  CARD_CLASS,
  DoneMark,
  EdgeSheet,
  ErrorBanner,
  escapeCloses,
  type Explanation,
  explanationHeadings,
  explanationOf,
  type ExplanationPart,
  ExplanationRail,
  Icon,
  inkOf,
  LineExplanation,
  motionReduced,
  OnOff,
  Pressable,
  expanding,
  Reveal,
  SideCard,
  Skeleton,
  SkeletonBox,
  space,
  tint,
  type,
} from '../ui';

/** A line to explain: with the lines on either side, and the video and the
 * second (from its start) it is said at, for what is saved of it. */
interface Line {
  text: string;
  title: string;
  around: string[];
  video: string;
  at: number;
  /** Plays the line's own sound; without it the player of its video does,
   * else the voice reads it. */
  onHear?: () => void;
}

/** The line asked about; none while the panel is closed. */
export const explained = signal<Line | undefined>(undefined);

const answer = signal<Explanation | 'busy' | undefined>(undefined);
const problem = signal('');
/** The panel stands beside the video, which plays on; asking about another
 * line explains it here. */
const docked = signal(false);
/** The docked panel stays; else a press beside it closes it. */
const pinned = signal(false);
/** The video it was docked beside. */
let dockedFor: ReturnType<typeof videoOf>;
/** A phone's sheet slides away. */
const leaving = signal(false);
/** The most of a phone's height the sheet takes. */
const SHEET = '88%';

/** The panel lies over the page, and a video waits under it. */
export const explaining = () => explained() !== undefined && !docked();

function shut(): void {
  explained.set(undefined);
  docked.set(false);
  pinned.set(false);
  leaving.set(false);
}

function pin(): void {
  if (docked()) return pinned.set(!pinned());
  dockedFor = videoOf(playing());
  docked.set(true);
  pinned.set(true);
}

/** The model's reply behind [answer], for the text of it. */
let reply = '';
/** The language of the line, "" when no dictionary reads it: its words are
 * then not read aloud or offered for the book. */
const tongue = signal('');
/** The words of the answer put in the vocabulary book here, and their keys. */
const added = signal<{word: string; key: string}[]>([]);
/** The line kept as a card of its own, "" while it is not. */
const kept = signal('');
const reviewOff = signal(false);
const sending = signal(false);

/** Reads whether the line is kept in the book. */
function readKept(text: string): void {
  const key = WordCards.lineKept(tongue() || 'en', text.trim());
  kept.set(key);
  reviewOff.set(
    key !== '' && Reviews.book().find(c => c.key === key)?.reviewOff === true,
  );
}

function saveLine(line: Line, found: Explanation | undefined): void {
  if (!learningState().unlocked) return showLocked();
  WordCards.addLine(
    tongue() || 'en',
    line.text,
    found?.translation ?? '',
    found?.meaning ?? '',
    line.video,
    line.title,
    Math.round(line.at * 1000),
  );
  refreshLearning();
  readKept(line.text);
}

function addWord(line: Line, word: Explanation['words'][number]): void {
  if (!learningState().unlocked) return showLocked();
  const found = answer();
  const key = WordCards.add(
    tongue(),
    word.word,
    word.reading,
    word.meaning,
    line.text,
    found && found !== 'busy' ? found.translation : '',
    line.video,
    line.title,
    Math.round(line.at * 1000),
  );
  added.set([...added(), {word: word.word, key}]);
  refreshLearning();
}

async function toAnki(): Promise<void> {
  sending.set(true);
  await sendToAnki(
    added()
      .map(a => a.key)
      .filter(Boolean),
  );
  sending.set(false);
}

/** The answer as text, to copy or keep in a note. */
const plain = () => WordCards.plainExplanation(reply, explanationHeadings());

function saveNote(line: Line, close: () => void): void {
  noteDraft.set({
    video: line.video,
    title: line.title,
    at: line.at,
    quote: line.text,
    body: plain(),
    onDone: saved => {
      if (saved && explained() === line) close();
    },
  });
}

/** The lines before and after [line], apart: read from its video's
 * subtitles, else what it came with, taken as following it. */
function aroundOf(line: Line): [string[], string[]] {
  const player = linePlayer();
  const lines = player?.id() === line.video ? player.lines() : [];
  const i = lineAround(lines, line.at);
  if (i < 0 || !line.around.length) return [[], line.around];
  const texts = (from: number, to: number) =>
    lines.slice(Math.max(0, from), to).map(l => l.text);
  // A part of a line is explained with its whole line too.
  const whole = lines[i]!.text === line.text ? [] : [lines[i]!.text];
  return [[...texts(i - 3, i), ...whole], texts(i + 1, i + 4)];
}

const videoOf = (target: WatchTarget | undefined) =>
  target && ('video' in target ? target.video.id : target.playable);

async function ask(fresh: boolean): Promise<void> {
  const line = explained();
  if (!line) return;
  answer.set('busy');
  problem.set('');
  try {
    const json = await WordCards.explain(
      line.text,
      language(),
      line.title,
      ...aroundOf(line),
      fresh,
    );
    if (explained() !== line) return;
    reply = json;
    // The card grows for its translation (`AnimatedSize`).
    expanding(EXPAND.description, EASE_OUT_CUBIC_POINTS);
    answer.set(explanationOf(json));
  } catch (error) {
    if (explained() !== line) return;
    answer.set(undefined);
    problem.set(trMessage(error));
  }
}

/** Explains [line], read with the lines [around] it, in the panel. */
export function explainLine(line: Line): void {
  tongue.set(WordCards.line(line.text)?.find(w => w.isWord)?.language ?? '');
  added.set([]);
  sending.set(false);
  readKept(line.text);
  leaving.set(false);
  explained.set(line);
  void ask(false);
}

/** Widths of the room beside the edges, by the screen (`horizontalPad`). */
const beside = () => (tv() ? space.xxl : isPhone() ? space.lg : space.xl);
/** The rail of the parts' icons shows in a panel this wide, unless large
 * text needs the room. */
const RAIL_FROM = 560;
const railed = (width: number) =>
  !tv() && width >= RAIL_FROM && textGrowth() <= 1.35;
/** The most a panel pinned beside the video takes. */
const DOCKED = 480;
/** The bars that stand in for the answer, in parts of the width. */
const WAITING = ['90%', '75%', '82%', '50%'] as const;

/** The round mark before the title (`_Badge`). */
function Badge() {
  return (
    <View
      accessible={false}
      style={{
        width: 32,
        height: 32,
        borderRadius: 16,
        alignItems: 'center',
        justifyContent: 'center',
        backgroundColor: tint('primary', 0.14),
      }}
    >
      <Icon name="sparkle" size={18} tone="primary" />
    </View>
  );
}

/** The line kept as a card, or the button that keeps it (`_SaveLine`). */
function SaveLine(props: {line: Line}) {
  const found = () => {
    const a = answer();
    return a && a !== 'busy' ? a : undefined;
  };
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        columnGap: space.md,
        rowGap: space.xs,
        paddingTop: space.sm,
      }}
    >
      <If
        when={kept()}
        else={
          <Button
            label={tr('Save this line')}
            icon="plus"
            size="sm"
            variant="quiet"
            onPress={felt(() => saveLine(props.line, found()))}
          />
        }
      >
        <DoneMark label={tr('Line saved')} />
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}
        >
          <Text class="text-foreground" style={{fontSize: type.caption}}>
            {tr("Save only, don't review")}
          </Text>
          <OnOff
            label={tr("Save only, don't review")}
            checked={reviewOff()}
            onChange={off => {
              Reviews.setReviewOff(kept(), off);
              reviewOff.set(off);
            }}
          />
        </View>
      </If>
    </View>
  );
}

/** The line in its card, its words to learn in green, with the translation
 * under it. */
function LineCard(props: {line: Line; found?: Explanation}) {
  const pieces = () =>
    WordCards.lit(
      props.line.text,
      (props.found?.words ?? []).map(w => w.word),
    );
  return (
    <View>
      <View
        class="bg-low border border-border rounded-(--radius-lg)"
        style={{padding: space.md}}
      >
        <Text
          class="text-foreground select-text"
          style={{
            fontSize: tv() ? type.heading + 4 : 22,
            lineHeight: (tv() ? type.heading + 4 : 22) * 1.4,
            fontWeight: '700',
          }}
        >
          <Each of={pieces()} key="index">
            {(piece, i) => (
              <Text
                style={{
                  color: i() % 2 ? inkOf('learning') : token('foreground'),
                }}
              >
                {piece()}
              </Text>
            )}
          </Each>
        </Text>
      </View>
      <If when={props.found?.translation}>
        {text => (
          <Reveal>
            <Text
              class="text-muted-foreground select-text"
              style={{
                fontSize: tv() ? type.titleLarge : type.title,
                lineHeight: (tv() ? type.titleLarge : type.title) * 1.5,
                paddingTop: space.sm,
              }}
            >
              {text()}
            </Text>
          </Reveal>
        )}
      </If>
      <SaveLine line={props.line} />
    </View>
  );
}

/** While the AI answers (`_Waiting`). */
function Waiting() {
  return (
    <View style={{gap: space.md}}>
      <Text
        class="text-muted-foreground"
        accessibilityLiveRegion="polite"
        style={{fontSize: type.body}}
      >
        {tr('Asking AI…')}
      </Text>
      <Skeleton>
        <View style={{gap: space.sm}}>
          <Each of={WAITING}>{width => <SkeletonBox width={width()} />}</Each>
        </View>
      </Skeleton>
    </View>
  );
}

/** What can be done with the answer (the panel's foot). */
function Foot(props: {line: Line; close: () => void}) {
  const size = () => (tv() ? undefined : 'sm');
  return (
    <View
      class="border-t border-border"
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        justifyContent: 'flex-end',
        gap: space.sm,
        paddingHorizontal: isPhone() ? space.md : space.lg,
        paddingTop: space.sm,
        paddingBottom: space.md,
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.xs,
          flexShrink: 1,
        }}
      >
        <Icon name="info" size={14} tone="muted-foreground" />
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, flexShrink: 1}}
        >
          {tr('Explained from this line and the lines around it')}
        </Text>
      </View>
      <Button
        label={tr('Copy')}
        icon="copy"
        size={size()}
        variant="secondary"
        onPress={() =>
          void Clipboard.writeText(plain()).then(() => say(tr('Copied')))
        }
      />
      <Button
        label={tr('Save as note')}
        icon="notePencil"
        size={size()}
        variant="secondary"
        onPress={() => saveNote(props.line, props.close)}
      />
      <If when={!touchFirst && added().some(a => a.key)}>
        <Button
          label={tr('Send {0} words to Anki', added().length)}
          icon="cards"
          size={size()}
          variant="primary"
          busy={sending()}
          onPress={() => void toAnki()}
        />
      </If>
    </View>
  );
}

/** The panel's inside, the same in a sheet, a dialog and beside the video
 * (`LineExplanationPanel`). */
function Explained(props: {line: Line; close: () => void}) {
  const found = () => {
    const a = answer();
    return a && a !== 'busy' ? a : undefined;
  };
  const width = signal(0);
  let scroll: ScrollRef | undefined;
  /** Where the answer starts in the scrolled content, and its parts in it. */
  let top = 0;
  const places: Partial<Record<ExplanationPart, number>> = {};
  const goTo = (part: ExplanationPart) =>
    scroll?.scrollTo({
      y: top + (places[part] ?? 0),
      animated: !motionReduced(),
    });
  const hear = () => {
    const {line} = props;
    if (line.onHear) return line.onHear;
    const player = linePlayer();
    if (player?.id() === line.video && lineAround(player.lines(), line.at) >= 0)
      return () => player.hear(line.at);
    return tongue()
      ? () => {
          // A video playing elsewhere would be heard over it.
          linePlayer()?.pause(true);
          const volume = linePlayer()?.volume() ?? 100;
          void WordCards.say(line.text, tongue(), [], volume);
        }
      : undefined;
  };
  return (
    <>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          paddingStart: beside(),
          paddingEnd: space.sm,
          paddingTop: isPhone() ? 0 : space.md,
          paddingBottom: space.xs,
        }}
      >
        <Badge />
        <Text
          role="header"
          class="text-popover-foreground"
          style={{
            flex: 1,
            marginStart: space.md,
            fontSize: tv() ? type.logo : type.title,
            fontWeight: '700',
          }}
        >
          {tr('AI explanation')}
        </Text>
        <If when={hear()}>
          {play => (
            <Button
              label={tr('Hear the line')}
              icon="speakerHigh"
              iconOnly
              variant="ghost"
              onPress={() => play()()}
            />
          )}
        </If>
        <Button
          label={tr('Ask again')}
          icon="arrowClockwise"
          iconOnly
          variant="ghost"
          disabled={answer() === 'busy'}
          onPress={() => void ask(true)}
        />
        <If when={!isPhone() && !tv()}>
          <Button
            label={pinned() ? tr('Unpin') : tr('Pin beside the video')}
            icon="pushPin"
            iconOnly
            fill={pinned()}
            variant="ghost"
            active={pinned()}
            onPress={pin}
          />
        </If>
        <If when={!isPhone()}>
          <Button
            label={tr('Close')}
            icon="x"
            iconOnly
            variant="ghost"
            onPress={props.close}
          />
        </If>
      </View>
      <View
        style={{flexDirection: 'row', flexShrink: 1}}
        onLayout={e => width.set(e.bounds.size.width)}
      >
        <If when={railed(width()) ? found() : undefined}>
          {e => <ExplanationRail explanation={e()} onPick={goTo} />}
        </If>
        <Scroll
          smoothWheel={smoothWheel()}
          ref={(view: ScrollRef) => (scroll = view)}
          style={{flex: 1}}
          contentStyle={{
            paddingHorizontal: beside(),
            paddingTop: space.sm,
            paddingBottom: space.lg,
            gap: space.md,
          }}
        >
          <LineCard line={props.line} found={found()} />
          <If when={answer() === 'busy'}>
            <Waiting />
          </If>
          <If when={problem()}>
            <ErrorBanner text={problem()} onRetry={() => void ask(false)} />
          </If>
          <If when={found()}>
            {e => (
              <View onLayout={l => (top = l.bounds.origin.y)}>
                <Reveal>
                  <LineExplanation
                    explanation={e()}
                    added={added().map(a => a.word)}
                    onAdd={
                      tongue()
                        ? felt(word => addWord(props.line, word))
                        : undefined
                    }
                    levelOf={tongue() === 'en' ? WordCards.cefr : undefined}
                    onPlace={(part, y) => (places[part] = y)}
                  />
                </Reveal>
              </View>
            )}
          </If>
        </Scroll>
      </View>
      <If when={found()}>
        <Foot line={props.line} close={props.close} />
      </If>
    </>
  );
}

/** On a phone a sheet from the bottom, else a card at the window's edge or
 * in the middle of a TV; pinned, a card beside the video, which plays on
 * (`showExplanationPanel`, `_Dock`). */
export function LineExplanationHost() {
  // The docked panel closes by itself when another video plays.
  effect(() => {
    const video = videoOf(playing());
    untracked(() => {
      if (docked() && video !== dockedFor) shut();
    });
  });
  escapeCloses(() => docked() && !!explained(), shut);
  return (
    <If when={explained()}>
      {line => (
        <If
          when={docked()}
          else={
            <If
              when={isPhone()}
              else={
                <SideCard label={tr('AI explanation')} onClose={shut}>
                  {close => <Explained line={line()} close={close} />}
                </SideCard>
              }
            >
              <EdgeSheet
                open={!leaving()}
                label={tr('AI explanation')}
                bottom
                width={0}
                most={SHEET}
                onClose={() => leaving.set(true)}
                onGone={shut}
              >
                <Explained line={line()} close={() => leaving.set(true)} />
              </EdgeSheet>
            </If>
          }
        >
          <If when={!pinned()}>
            <Pressable
              look="plain"
              accessibilityLabel={tr('Close')}
              onPress={shut}
              style={{
                position: 'absolute',
                left: 0,
                right: 0,
                top: 0,
                bottom: 0,
              }}
            />
          </If>
          <View
            style={{
              position: 'absolute',
              end: 0,
              top: 0,
              bottom: 0,
              padding: space.md,
              width: DOCKED + 2 * space.md,
              maxWidth: '100%',
              justifyContent: 'center',
              pointerEvents: 'box-none',
            }}
          >
            <View
              class={CARD_CLASS}
              accessibilityLabel={tr('AI explanation')}
              style={{maxHeight: '100%', overflow: 'hidden'}}
            >
              <Explained line={line()} close={shut} />
            </View>
          </View>
        </If>
      )}
    </If>
  );
}
