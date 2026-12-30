// The word a subtitle line was pressed at (lib/ui/learning/word_card.dart
// `showWordCard`): its state for the learner, its dictionary entries and
// what can be done with it. Beside the word in a large window, a sheet on a
// phone, a wide dialog on a TV, and a dialog where no word is on screen.
// Playback waits while it is open.
import {
  Canvas,
  cleanup,
  Clipboard,
  createMotion,
  effect,
  fontScale,
  type JSX,
  Scroll,
  signal,
  Text,
  token,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {Dialog} from 'nsh/base';
import {
  type BriefMeanings,
  type CardEntry,
  Learning,
  type WordCard as Card,
  WordCards,
} from 'lumtub-native';
import {loadFontPacks, wordFace} from '../app/appearance';
import {isPhone} from '../app/form';
import {felt} from '../app/haptics';
import {tr, trMessage, trn} from '../app/l10n';
import {learningState, refreshLearning} from '../app/learning';
import {
  learningDialog,
  presaleDeadline,
  showLocked,
  trialPerDay,
} from '../app/learning-buy';
import {
  beside,
  lineAround,
  type LinePlayer,
  linePlayer,
  neighbours,
} from '../app/line-player';
import {EASE_IN_CUBIC, EASE_OUT_CUBIC} from '../app/motion';
import type {Rect} from '../app/stage';
import {tv, TvLayer} from '../app/tv';
import {
  Reveal,
  smoothWheel,
  AlertDialog,
  Button,
  type ButtonVariant,
  dismiss,
  EdgeSheet,
  escapeCloses,
  inkOf,
  Modal,
  motionReduced,
  space,
  StateChip,
  tint,
  type,
} from '../ui';
import {explainLine} from './line-explanation';

/** The words asked about. */
export interface WordAsk {
  /** The line they stand in, and which of its pieces they are
   * (`WordCards.line`). */
  sentence: string;
  first: number;
  last: number;
  /** The line's other subtitle. */
  translation?: string;
  /** The other subtitle shows beside the line already, or is hidden there:
   * the card leaves it out. */
  translationShown?: boolean;
  /** When the line is said, in seconds; now without it. */
  at?: number;
  /** Where the words are in the window. */
  anchor?: Rect;
  /** Playback had stopped for the line, and goes on with the card gone. */
  resume?: boolean;
}

interface Opened {
  ask: WordAsk;
  card: Card;
  at: number;
  player?: LinePlayer;
  resume: boolean;
  /** Where it stands: `beside` the word, in a `sheet`, or a `dialog`. */
  form: Form;
}

type Form = 'beside' | 'sheet' | 'dialog';

const opened = signal<Opened | undefined>(undefined);

/** The words of [sentence] whose card is open. */
export function openedIn(
  sentence: string,
): {first: number; last: number} | undefined {
  const ask = opened()?.ask;
  return ask?.sentence === sentence ? ask : undefined;
}

/** Opens the card of the words [ask] names; whether it opened. */
export function openWord(ask: WordAsk): boolean {
  const player = untracked(linePlayer);
  const at = ask.at ?? player?.position() ?? 0;
  const card = WordCards.open(
    ask.sentence,
    ask.first,
    ask.last,
    ask.translation ?? '',
    neighbours(player?.lines() ?? [], ask.sentence, at),
  );
  if (card.blocked === 'trial')
    showLocked(
      tr("Today's {0} free word lookups are used up", trialPerDay()),
      tr('More tomorrow.'),
    );
  if (card.blocked) return false;
  const playing = player?.playing() ?? false;
  if (playing) player?.pause(true);
  const form = isPhone() ? 'sheet' : ask.anchor && !tv() ? 'beside' : 'dialog';
  const resume = playing || !!ask.resume;
  opened.set({ask, card, at, player, resume, form});
  // A CJK face the system lacks is fetched.
  void loadFontPacks(card.language);
  return true;
}

/** Opens the card of [word], of the video being watched, in the first line
 * that says it. */
export function openVideoWord(word: string): void {
  const lines = untracked(linePlayer)?.lines() ?? [];
  const sentence = lines.find(l => l.text.includes(word))?.text ?? word;
  const pieces = WordCards.line(sentence) ?? [];
  const at = pieces.findIndex(piece => piece.isWord && piece.text === word);
  // Cut another way in its line, it is looked up alone.
  if (at >= 0) openWord({sentence, first: at, last: at});
  else openWord({sentence: word, first: 0, last: 0});
}

/** What waits for the dialog that the free trial ended with. */
let afterTold: (() => void) | undefined;

function shut(): void {
  const word = untracked(opened);
  opened.set(undefined);
  const goOn = () => {
    if (word?.resume && untracked(linePlayer) === word.player)
      word.player?.pause(false);
  };
  if (!Learning.closeTrialCard()) return goOn();
  // Told once, as it happens, rather than at the next lookup.
  refreshLearning();
  afterTold = goOn;
  showLocked(
    tr('The free trial is over'),
    tr('From now on, {0} free word lookups a day.', trialPerDay()),
  );
}

/** Marks the words as known, or not. */
function mark(word: Opened): void {
  const {ask, card} = word;
  WordCards.mark(ask.sentence, ask.first, ask.last, !card.marked);
  const marked = !card.marked;
  const status = marked ? 'known' : card.kept ? 'learning' : 'new';
  opened.set({...word, card: {...card, marked, status}});
  refreshLearning();
}

/** Puts the word in the vocabulary book. */
function add(word: Opened): void {
  const {ask, card, player} = word;
  const key = WordCards.add(
    card.language,
    card.head,
    card.draftReading,
    card.draftMeaning,
    ask.sentence,
    ask.translation ?? '',
    player?.id() ?? '',
    player?.title() ?? '',
    Math.round(word.at * 1000),
  );
  if (!key) return;
  const status = card.status === 'known' ? card.status : 'learning';
  opened.set({...word, card: {...card, kept: true, status}});
  refreshLearning();
}

/** The line the word was heard in, explained in its panel. */
function explain(player: LinePlayer, i: number): void {
  const lines = player.lines();
  const line = lines[i]!;
  explainLine({
    text: line.text,
    title: player.title(),
    around: beside(lines, i),
    video: player.id(),
    at: line.start,
  });
}

/** Text on a card, in one of the app's text styles. */
function Words(props: {
  children: JSX.Element;
  size?: number;
  line?: number;
  bold?: boolean;
  /** The words are quieter than the rest. */
  quiet?: boolean;
  lines?: number;
}) {
  return (
    <Text
      class={props.quiet ? 'text-muted-foreground' : 'text-foreground'}
      style={{
        fontSize: props.size ?? type.body,
        lineHeight: props.line ?? 20,
        fontWeight: props.bold ? '600' : '400',
        numberOfLines: props.lines,
      }}
    >
      {props.children}
    </Text>
  );
}

/** A quiet line in small print. */
const Aside = (props: {children: JSX.Element; lines?: number}) => (
  <Words quiet size={type.caption} line={16} lines={props.lines}>
    {props.children}
  </Words>
);

/** A line of a meaning (`_meaningBodyStyle`). */
const Meaning = (props: {children: JSX.Element; lines?: number}) => (
  <Words
    size={tv() ? type.title : type.body}
    line={tv() ? 24 : 20}
    lines={props.lines}
  >
    {props.children}
  </Words>
);

/** An exam's name or a level (`_Tag`). */
function Tag(props: {label: string}) {
  return (
    <View
      class="border border-border"
      style={{
        paddingHorizontal: 6,
        paddingVertical: 1,
        borderRadius: 4,
        backgroundColor: tint('foreground', 0.05),
      }}
    >
      <Aside>{props.label}</Aside>
    </View>
  );
}

/** Tags and what else stands with them, wrapping. */
function Tags(props: {gap?: number; children: JSX.Element}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        columnGap: props.gap ?? space.xs,
        rowGap: space.xs,
      }}
    >
      {props.children}
    </View>
  );
}

const Rule = () => (
  <View class="border-t border-border" style={{marginVertical: space.sm}} />
);

/** The meanings of an entry, and quieter ones of the other language. */
function MeaningLines(props: {entry: CardEntry}) {
  return (
    <>
      <If when={props.entry.note}>{note => <Aside>{tr(note())}</Aside>}</If>
      <Each of={props.entry.lines} key="index">
        {line => <Meaning>{line()}</Meaning>}
      </Each>
      <Each of={props.entry.aside} key="index">
        {line => <Aside>{line()}</Aside>}
      </Each>
    </>
  );
}

/** The most stars of the Collins dictionary. */
const STARS = 5;

/** One entry of the dictionary. */
function Entry(props: {entry: CardEntry; chinese: boolean}) {
  const entry = () => props.entry;
  return (
    <View style={{paddingBottom: space.md}}>
      <If when={entry().title || entry().reading}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, lineHeight: props.chinese ? 20 : 24}}
        >
          <If
            when={props.chinese}
            else={
              <>
                <If when={entry().title}>
                  <Text
                    class="text-foreground"
                    style={{fontSize: type.title, fontWeight: '600'}}
                  >
                    {entry().title}
                    {entry().reading ? '  ' : ''}
                  </Text>
                </If>
                {entry().reading}
              </>
            }
          >
            <Text style={{fontWeight: '600'}}>{entry().reading}</Text>
            <If when={entry().title}>
              <Text style={{fontSize: type.caption}}>
                {'  '}
                {entry().title}
              </Text>
            </If>
          </If>
        </Text>
      </If>
      <If when={entry().tags.length > 0 || entry().stars > 0}>
        <View style={{paddingTop: space.xs, paddingBottom: 2}}>
          <Tags>
            <Each of={entry().tags}>{tag => <Tag label={tr(tag())} />}</Each>
            <If when={entry().stars > 0}>
              <View accessible={false}>
                <Aside>
                  {'★'.repeat(entry().stars) +
                    '☆'.repeat(STARS - entry().stars)}
                </Aside>
              </View>
            </If>
          </Tags>
        </View>
      </If>
      <View style={{height: 2}} />
      <MeaningLines entry={entry()} />
      <If when={entry().forms.length > 0}>
        <View style={{paddingTop: space.xs}}>
          <Aside>
            {entry()
              .forms.map(f => `${tr(f.name)} ${f.form}`)
              .join(' · ')}
          </Aside>
        </View>
      </If>
    </View>
  );
}

/** A phrase the word is part of, above its own meanings (`_PhraseBlock`). */
function Phrase(props: {entry: CardEntry}) {
  return (
    <View style={{paddingBottom: space.md}}>
      <Tags gap={space.sm}>
        <Words size={type.title} line={24} bold>
          {props.entry.title}
        </Words>
        <Tag label={tr('Phrase')} />
      </Tags>
      <View style={{height: 2}} />
      <MeaningLines entry={props.entry} />
      <Rule />
    </View>
  );
}

/** The characters of a Chinese word, each with its readings. */
function Characters(props: {parts: CardEntry[]}) {
  return (
    <If when={props.parts.length > 0}>
      <Rule />
      <Each of={props.parts} key="index">
        {part => (
          <Text
            class="text-foreground"
            style={{
              fontSize: type.caption,
              lineHeight: 24,
              paddingBottom: space.sm,
            }}
          >
            <Text style={{fontSize: type.title, fontWeight: '600'}}>
              {part().title}
              {'  '}
            </Text>
            <Text class="text-muted-foreground" style={{fontSize: type.body}}>
              {part().reading}
              {'  '}
            </Text>
            {part().lines[0] ?? ''}
          </Text>
        )}
      </Each>
    </If>
  );
}

/** The width of the line at the start of a quoted one. */
const QUOTE_LINE = 3;

/** The line it was heard in, as a quiet inset (`_SentenceContext`). */
function Sentence(props: {word: Opened}) {
  const ask = () => props.word.ask;
  return (
    <If when={ask().sentence}>
      <View
        class="bg-muted rounded-(--radius)"
        style={{
          alignSelf: 'flex-start',
          marginTop: space.sm,
          // The line at its start stands on the padding.
          paddingStart: space.md - QUOTE_LINE,
          paddingEnd: space.md,
          paddingVertical: space.sm,
          borderStartWidth: QUOTE_LINE,
          borderColor: token('primary'),
        }}
      >
        <Meaning>{ask().sentence}</Meaning>
        <If when={props.word.player?.automatic()}>
          <View style={{paddingTop: 2}}>
            <Aside>
              {tr('Auto-generated subtitles: a word may be misheard')}
            </Aside>
          </View>
        </If>
        <If when={!ask().translationShown && ask().translation}>
          {text => (
            <View style={{paddingTop: space.xs}}>
              <Aside>{text()}</Aside>
            </View>
          )}
        </If>
      </View>
    </If>
  );
}

/** How many videos the word was heard in: seeing it come up again is part
 * of learning it (`_SeenNote`). */
function Heard(props: {videos: number}) {
  return (
    <If when={props.videos >= 2}>
      <View style={{paddingTop: space.sm}}>
        <Aside>
          {trn(props.videos, 'Heard in {0} video', 'Heard in {0} videos')}
        </Aside>
      </View>
    </If>
  );
}

/** This few free lookups left, the note on the trial says so plainly. */
const ENDING = 10;

/** Where the free trial stands; nothing once the pack is bought
 * (`_TrialNote`). */
function TrialNote() {
  const s = () => learningState();
  const ending = () => s().unlocked && s().trialTotalLeft <= ENDING;
  const left = () => {
    if (!s().unlocked)
      return tr(
        '{0} free lookups left today · the learning pack has no limit',
        s().trialLeft,
      );
    return s().trialTotalLeft === 0
      ? tr('This is the last free trial lookup')
      : tr(
          'Free trial: {0} word lookups left with everything on',
          s().trialTotalLeft,
        );
  };
  return (
    <If when={!s().licensed}>
      <Text
        class={ending() ? 'text-primary' : 'text-muted-foreground'}
        style={{
          paddingTop: space.md,
          fontSize: type.caption,
          lineHeight: 16,
          fontWeight: ending() ? '600' : '400',
        }}
      >
        {[left(), ending() ? presaleDeadline() : '']
          .filter(Boolean)
          .join(' · ')}
      </Text>
    </If>
  );
}

/** All the dictionary says, the line, and the notes under them. */
function Everything(props: {word: Opened}) {
  const card = () => props.word.card;
  return (
    <View>
      <Each of={card().phrases} key="index">
        {phrase => <Phrase entry={phrase()} />}
      </Each>
      <If when={card().inflection}>
        <View style={{paddingBottom: space.sm}}>
          <Aside>{card().inflection}</Aside>
        </View>
      </If>
      <If when={card().entries.length + card().phrases.length === 0}>
        <View style={{paddingBottom: space.md}}>
          <Words quiet>{tr('Not in the dictionary')}</Words>
        </View>
      </If>
      <If when={card().formOf}>
        <View style={{paddingBottom: space.sm}}>
          <Aside>{tr('A form of {0}', card().formOf)}</Aside>
        </View>
      </If>
      <Each of={card().entries} key="index">
        {entry => <Entry entry={entry()} chinese={card().language === 'zh'} />}
      </Each>
      <Each of={card().spellings} key="index">
        {line => (
          <View style={{paddingBottom: space.sm}}>
            <Aside lines={1}>{line()}</Aside>
          </View>
        )}
      </Each>
      <Characters parts={card().parts} />
      <Sentence word={props.word} />
      <If when={card().source}>
        <View style={{paddingTop: space.sm}}>
          <Aside>{tr(card().source)}</Aside>
        </View>
      </If>
      <Heard videos={card().heard} />
      <TrialNote />
    </View>
  );
}

/** A caption before a line of a card beside its word. */
const Lead = (props: {children: JSX.Element}) => (
  <View style={{paddingTop: 2, paddingEnd: space.sm}}>{props.children}</View>
);

/** An English word's first meanings on two lines, with the rest behind a
 * button (`_BesideMeanings`). */
function Brief(props: {brief: BriefMeanings; videos: number}) {
  const all = signal(false);
  const most = () => (all() ? undefined : 2);
  return (
    <Scroll
      smoothWheel={smoothWheel()}
      style={{flexShrink: 1}}
      contentStyle={{paddingTop: space.xs}}
    >
      <Each of={props.brief.phrases} key="index">
        {phrase => (
          <View style={{flexDirection: 'row', paddingBottom: space.xs}}>
            <Lead>
              <Tag label={tr('Phrase')} />
            </Lead>
            <View style={{flex: 1}}>
              <Words lines={most()}>
                <Text style={{fontWeight: '600'}}>
                  {phrase().head}
                  {'  '}
                </Text>
                {phrase().meaning}
              </Words>
            </View>
          </View>
        )}
      </Each>
      <View style={{flexDirection: 'row'}}>
        <Lead>
          <View
            style={{
              paddingHorizontal: 6,
              paddingVertical: 2,
              borderRadius: 4,
              backgroundColor: tint('foreground', 0.08),
            }}
          >
            <Aside>{tr('Meaning')}</Aside>
          </View>
        </Lead>
        <View style={{flex: 1}}>
          <Words lines={most()}>{props.brief.first}</Words>
        </View>
      </View>
      <If when={all()}>
        <Each of={props.brief.more} key="index">
          {line => (
            <View style={{paddingTop: 2}}>
              <Aside>{line()}</Aside>
            </View>
          )}
        </Each>
      </If>
      <View style={{paddingTop: space.sm}}>
        <Tags>
          <Each of={props.brief.tags}>{tag => <Tag label={tr(tag())} />}</Each>
          <If when={props.brief.more.length > 0}>
            <Button
              label={all() ? tr('Fewer meanings') : tr('All meanings')}
              size="sm"
              variant="ghost"
              muted
              onPress={() => all.set(!all())}
            />
          </If>
        </Tags>
      </View>
      <Heard videos={props.videos} />
    </Scroll>
  );
}

/** The height a card beside its word folds its meanings to, and how much of
 * it larger text may add (`_Fold`). */
const FOLDED = {height: 136, grows: 1.6};

/** [children] folded to a few lines, until asked for all of them. */
function Fold(props: {children: () => JSX.Element}) {
  const open = signal(false);
  const tall = signal(false);
  const most = () => FOLDED.height * Math.min(fontScale(), FOLDED.grows);
  return (
    <If
      when={!open()}
      else={
        <Scroll smoothWheel={smoothWheel()} style={{flexShrink: 1}}>
          {props.children()}
        </Scroll>
      }
    >
      <View
        style={{
          maxHeight: most(),
          overflow: 'hidden',
          maskImage: tall()
            ? 'linear-gradient(to bottom, #000 72%, transparent)'
            : undefined,
        }}
      >
        <View
          style={{flexShrink: 0}}
          onLayout={e => tall.set(e.bounds.size.height > most())}
        >
          {props.children()}
        </View>
      </View>
      <If when={tall()}>
        {/* Its words start where the others do. */}
        <View style={{alignItems: 'flex-start', marginStart: -space.md}}>
          <Button
            label={tr('All meanings')}
            icon="caretDown"
            iconSize={14}
            size="sm"
            variant="ghost"
            muted
            onPress={() => open.set(true)}
          />
        </View>
      </If>
    </If>
  );
}

/** What each state of a word is called. */
const STATUS: Record<string, string> = {
  known: 'Known',
  learning: 'Being learnt',
  new: 'New word',
};

/** The word, its reading, level and state, and the buttons beside it
 * (`_CardHeader`); a TV has them under the card, with words. */
function Head(props: {word: Opened; form: Form}) {
  const card = () => props.word.card;
  return (
    <View style={{flexDirection: 'row', alignItems: 'flex-start'}}>
      <View style={{flex: 1}}>
        <If when={card().above}>
          <View style={{paddingBottom: 2}}>
            <Words
              quiet
              size={card().language === 'ja' ? type.body : type.caption}
              line={card().language === 'ja' ? 20 : 16}
            >
              {card().above}
            </Words>
          </View>
        </If>
        <Tags gap={space.sm}>
          <Text
            role="header"
            class="text-foreground select-text"
            style={{
              fontSize: tv() ? 30 : 24,
              lineHeight: (tv() ? 30 : 24) * 1.25,
              fontWeight: '700',
              flexShrink: 1,
              fontFamily: wordFace(card().language),
            }}
          >
            {card().text}
            <If when={props.form === 'beside' && card().phonetic}>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.body, fontWeight: '400'}}
              >
                {'  '}
                {card().phonetic}
              </Text>
            </If>
          </Text>
          <If when={card().status}>
            {status => (
              <>
                <If when={card().level}>
                  {level => (
                    <StateChip
                      label={level()}
                      color={token('muted-foreground')}
                    />
                  )}
                </If>
                <Each of={[status()]}>
                  {() => (
                    <Reveal>
                      <StateChip
                        label={tr(STATUS[status()] ?? '')}
                        color={
                          status() === 'learning'
                            ? inkOf('learning')
                            : token('muted-foreground')
                        }
                      />
                    </Reveal>
                  )}
                </Each>
              </>
            )}
          </If>
        </Tags>
      </View>
      <If when={!tv()}>
        <View style={{width: space.xs}} />
        <Speak word={props.word} />
        <Known word={props.word} />
        <If when={props.form !== 'beside'}>
          <Button
            label={tr('Copy')}
            icon="copy"
            iconOnly
            iconSize={18}
            variant="ghost"
            onPress={felt(() => void Clipboard.writeText(card().speak))}
          />
        </If>
      </If>
    </View>
  );
}

/** Reads the word aloud, in the voice chosen for the learning pack; [worded]
 * on a TV (`_SpeakButton`). */
function Speak(props: {word: Opened; worded?: boolean}) {
  const busy = signal(false);
  const unlocked = () => learningState().unlocked;
  const say = async () => {
    if (!unlocked()) return showLocked();
    const {card, player} = props.word;
    busy.set(true);
    const {problem, note} = await WordCards.say(
      card.speak,
      card.language,
      player?.heard() ?? [],
      player?.volume() ?? 100,
    );
    busy.set(false);
    if (!problem && !note) return;
    await AlertDialog.show({
      title: trMessage(problem || note),
      actions: [{id: 'ok', label: tr('OK')}],
      closeOnEscape: true,
    });
  };
  return (
    <Button
      label={
        unlocked() || props.worded
          ? tr('Read aloud')
          : tr('Read aloud: a learning pack feature')
      }
      icon={unlocked() ? 'speakerHigh' : 'lock'}
      iconOnly={!props.worded}
      iconSize={props.worded || unlocked() ? 20 : 18}
      variant={props.worded ? 'secondary' : 'ghost'}
      busy={busy()}
      onPress={() => void say()}
    />
  );
}

/** 我认识这个词: a known word loses its reading above the subtitles and
 * counts as understood in a video's difficulty (`_KnownButton`). */
function Known(props: {word: Opened; worded?: boolean}) {
  const marked = () => props.word.card.marked;
  return (
    <If when={props.word.card.status}>
      <Button
        label={
          props.worded
            ? marked()
              ? tr('Known')
              : tr('Mark as known')
            : marked()
              ? tr('Known: tap to learn it again')
              : tr('I know this word: no reading above it any more')
        }
        icon="checkCircle"
        iconOnly={!props.worded}
        iconSize={20}
        fill={marked()}
        active={marked()}
        variant={props.worded ? 'secondary' : 'ghost'}
        onPress={felt(() => mark(props.word))}
      />
    </If>
  );
}

/** What can be done with the word and its line, one after the other
 * (`_LineButton`, `_AddToBookAction`, `_LockedAdd`). */
function Deeds(props: {word: Opened; form: Form; onClose: () => void}) {
  const card = () => props.word.card;
  const small = () => props.form === 'beside';
  const size = () => (small() ? 'sm' : undefined);
  /** A phone's are a finger high. */
  const height = () => (props.form === 'sheet' ? 48 : undefined);
  const lines = () => props.word.player?.lines() ?? [];
  const line = () => lineAround(lines(), props.word.at);
  const hear = (): ButtonVariant =>
    small() ? 'outline' : tv() ? 'secondary' : 'ghost';
  return (
    <>
      <If when={lines().length > 0 ? props.word.player : undefined}>
        {player => (
          <Button
            label={tr('Hear the line')}
            icon="playCircle"
            size={size()}
            height={height()}
            iconSize={tv() ? 20 : 16}
            variant={hear()}
            onPress={() => player().hear(props.word.at)}
          />
        )}
      </If>
      <If when={line() >= 0 ? props.word.player : undefined}>
        {player => (
          <Button
            label={tr('Explain this line with AI')}
            icon="sparkle"
            size={size()}
            height={height()}
            iconSize={tv() ? 20 : 16}
            hue={small() ? 'ink-learning' : undefined}
            variant={small() ? 'even' : 'quiet'}
            onPress={() => explain(player(), line())}
          />
        )}
      </If>
      <If when={!small()}>
        <Button
          label={tr('Close')}
          height={height()}
          variant="ghost"
          onPress={props.onClose}
        />
      </If>
      <If
        when={learningState().unlocked}
        else={
          <Button
            label={tr('Add to vocabulary book')}
            icon="lock"
            size={size()}
            height={height()}
            iconSize={tv() ? 20 : 16}
            variant="tonal"
            focus={focus => setTimeout(focus, 0)}
            onPress={() => showLocked()}
          />
        }
      >
        <If when={card().canAdd}>
          {/* Made anew once the word is kept, so that it comes in. */}
          <Each of={[card().kept]}>
            {() => (
              <Reveal>
                <Button
                  label={
                    card().kept
                      ? tr('In vocabulary book')
                      : tr('Add to vocabulary book')
                  }
                  icon={card().kept ? 'check' : 'plus'}
                  size={size()}
                  height={height()}
                  iconSize={tv() ? 20 : 18}
                  variant={small() ? 'even' : 'primary'}
                  disabled={card().kept}
                  focus={focus => !card().kept && setTimeout(focus, 0)}
                  onPress={felt(() => add(props.word))}
                />
              </Reveal>
            )}
          </Each>
        </If>
      </If>
    </>
  );
}

/** Buttons in a row that wraps. */
function Row(props: {children: JSX.Element; end?: boolean}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        justifyContent: props.end ? 'flex-end' : 'flex-start',
        gap: space.sm,
      }}
    >
      {props.children}
    </View>
  );
}

/** The room between a card and its word, and between it and the window's
 * edge; the widest it gets; the height that is room enough above the word
 * (`_BesideWord`). */
const ROOM = {gap: 10, edge: space.sm, width: 456, enough: 260};
/** The arrow from the card to the word (`_Pointer`). */
const POINTER = {half: 9, depth: 8, corner: 12};
/** How it comes and goes, in milliseconds, and the size it comes from. */
const APPEAR = {time: 200, from: 0.96};

const between = (value: number, least: number, most: number) =>
  Math.min(Math.max(value, least), Math.max(least, most));

/** The card beside its word: above it, or below where there is no room,
 * with an arrow to it. */
function Beside(props: {word: Opened; anchor: Rect; onClose: () => void}) {
  const height = signal(0);
  const grow = createMotion();
  const move = (opening: boolean) =>
    void grow.play({
      duration: APPEAR.time,
      easing: opening ? EASE_OUT_CUBIC : EASE_IN_CUBIC,
      keyframes: {
        opacity: opening ? [0, 1] : [1, 0],
        scale: opening ? [APPEAR.from, 1] : [1, APPEAR.from],
      },
    });
  let closing: ReturnType<typeof setTimeout> | undefined;
  const close = () => {
    if (closing) return;
    if (motionReduced()) return props.onClose();
    move(false);
    closing = setTimeout(props.onClose, APPEAR.time);
  };
  cleanup(() => clearTimeout(closing));
  escapeCloses(() => true, close);
  const place = () => {
    const {anchor} = props;
    const window = windowSize();
    const bottom = anchor.y + anchor.height;
    const over = anchor.y - ROOM.gap - ROOM.edge;
    const under = window.height - bottom - ROOM.gap - ROOM.edge;
    const width = Math.min(ROOM.width, window.width - 2 * ROOM.edge);
    const middle = anchor.x + anchor.width / 2;
    const left = between(
      middle - width / 2,
      ROOM.edge,
      window.width - width - ROOM.edge,
    );
    const above = anchor.y - ROOM.gap - height();
    const top = between(
      above >= ROOM.edge ? above : bottom + ROOM.gap,
      ROOM.edge,
      window.height - height() - ROOM.edge,
    );
    return {
      width,
      left,
      top,
      most: between(
        over > ROOM.enough || over > under ? over : under,
        0,
        window.height - 2 * ROOM.edge,
      ),
      above: top + height() <= anchor.y,
      // The card covers the word where neither side has room for it.
      clear: top + height() <= anchor.y || top >= bottom,
      point: between(
        middle - left,
        POINTER.corner + POINTER.half,
        width - POINTER.corner - POINTER.half,
      ),
    };
  };
  const laid = (tall: number) => {
    const first = height() === 0;
    height.set(tall);
    if (first && !motionReduced()) move(true);
  };
  return (
    <Dialog
      open
      animation="none"
      accessibilityLabel={props.word.card.text}
      closeOnEscape={false}
      onCancel={close}
      backdropStyle={{backgroundColor: tint('video', 0.12)}}
      class="bg-transparent origin-bottom"
      style={{
        marginLeft: place().left,
        marginTop: place().top,
        marginRight: 'auto',
        marginBottom: 'auto',
        width: place().width,
        maxHeight: place().most,
        overflow: 'visible',
        opacity: height() > 0 ? grow.opacity : 0,
        transform: grow.transform,
      }}
    >
      <TvLayer.Provider value="none">
        <View
          class="bg-secondary border border-border"
          onLayout={e => laid(e.bounds.size.height)}
          style={{
            flexShrink: 1,
            borderRadius: POINTER.corner,
            boxShadow: `0 10px 28px ${tint('shadow', 0.35)}`,
            paddingStart: space.lg,
            paddingEnd: space.sm,
            paddingTop: space.sm,
            paddingBottom: space.md,
          }}
        >
          <View style={{flexDirection: 'row', alignItems: 'flex-start'}}>
            <View style={{flex: 1, paddingTop: space.xs}}>
              <Head word={props.word} form="beside" />
            </View>
            <Button
              label={tr('Close')}
              icon="x"
              iconOnly
              iconSize={16}
              size="sm"
              variant="ghost"
              onPress={close}
            />
          </View>
          <View style={{flexShrink: 1, paddingEnd: space.sm}}>
            <If
              when={props.word.card.brief}
              else={<Fold>{() => <Everything word={props.word} />}</Fold>}
            >
              {brief => (
                <Brief brief={brief()} videos={props.word.card.heard} />
              )}
            </If>
          </View>
          <View style={{paddingTop: space.md, paddingEnd: space.sm}}>
            <Row>
              <Deeds word={props.word} form="beside" onClose={close} />
            </Row>
          </View>
        </View>
        <If when={place().clear}>
          <Pointer at={place().point} down={place().above} />
        </If>
      </TvLayer.Provider>
    </Dialog>
  );
}

/** The arrow at the card's edge, [at] points from its left: under it and
 * [down] to the word, or over it. */
function Pointer(props: {at: number; down: boolean}) {
  return (
    <Canvas
      accessible={false}
      draw={(cx, {width, height}) => {
        const [edge, tip] = props.down ? [0, height - 1] : [height, 1];
        cx.beginPath();
        cx.moveTo(0, edge);
        cx.lineTo(width / 2, tip);
        cx.lineTo(width, edge);
        cx.fillStyle = token('secondary');
        cx.fill();
        cx.strokeStyle = token('border');
        cx.lineWidth = 1;
        cx.stroke();
      }}
      style={{
        position: 'absolute',
        left: props.at - POINTER.half,
        // Over the card's own edge, which it opens.
        ...(props.down ? {bottom: -POINTER.depth} : {top: -POINTER.depth}),
        width: 2 * POINTER.half,
        height: POINTER.depth + 1,
        pointerEvents: 'none',
      }}
    />
  );
}

/** The most of a phone's height the sheet takes. */
const SHEET = '68%';

/** The card in a phone's sheet. */
function InSheet(props: {word: Opened; onClose: () => void}) {
  const leaving = signal(false);
  const leave = () => leaving.set(true);
  return (
    <EdgeSheet
      open={!leaving()}
      label={props.word.card.text}
      bottom
      width={0}
      most={SHEET}
      onClose={leave}
      onGone={props.onClose}
    >
      <View
        style={{
          flexShrink: 1,
          paddingHorizontal: space.lg,
          paddingBottom: space.md,
        }}
      >
        <Head word={props.word} form="sheet" />
        <Scroll
          smoothWheel={smoothWheel()}
          style={{flexShrink: 1, marginTop: space.sm}}
        >
          <Everything word={props.word} />
        </Scroll>
        <View
          class="border-t border-border"
          style={{marginTop: space.md, paddingTop: space.sm}}
        >
          <Row end>
            <Deeds word={props.word} form="sheet" onClose={leave} />
          </Row>
        </View>
      </View>
    </EdgeSheet>
  );
}

/** The widest a dialog's words get, and a TV's card. */
const WIDEST = {dialog: 460 + 2 * space.xl, tv: 660};

/** The card in a dialog; a TV's has every button in a row under it. */
function InDialog(props: {word: Opened; onClose: () => void}) {
  const deeds = () => (
    <Deeds
      word={props.word}
      form="dialog"
      onClose={() => dismiss(props.onClose)}
    />
  );
  return (
    <Modal
      open
      title={props.word.card.text}
      head={<Head word={props.word} form="dialog" />}
      width={tv() ? WIDEST.tv : WIDEST.dialog}
      onClose={props.onClose}
      actions={
        <If when={tv()} else={deeds()}>
          <View
            class="border-t border-border"
            style={{width: '100%', paddingTop: space.md}}
          >
            <Row>
              <Speak word={props.word} worded />
              <Known word={props.word} worded />
              {deeds()}
            </Row>
          </View>
        </If>
      }
    >
      <Everything word={props.word} />
    </Modal>
  );
}

/** The card [openWord] opened; the app holds one. */
export function WordCardHost() {
  effect(() => {
    if (learningDialog() || !afterTold) return;
    const goOn = afterTold;
    afterTold = undefined;
    untracked(goOn);
  });
  return (
    <If when={opened()}>
      {word => (
        <If
          when={word().form === 'sheet'}
          else={
            <If
              when={word().form === 'beside' ? word().ask.anchor : undefined}
              else={<InDialog word={word()} onClose={shut} />}
            >
              {anchor => (
                <Beside word={word()} anchor={anchor()} onClose={shut} />
              )}
            </If>
          }
        >
          <InSheet word={word()} onClose={shut} />
        </If>
      )}
    </If>
  );
}
