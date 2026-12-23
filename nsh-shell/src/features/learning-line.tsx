// The subtitle line while learning: its words one by one with their
// readings, a press on a word opening its card
// (lib/ui/pages/watch_page.dart `subtitleViewFor`, lib/ui/learning/word_card.dart
// `showWordCard`). Playback waits while the pointer rests on the line
// (悬停暂停) and while a card is open.
import {cleanup, effect, signal, untracked, View} from 'nsh';
import {
  Learning,
  Reviews,
  SubtitleStyle,
  type WordCard as Card,
  WordCards,
  type WordView,
} from 'lumtub-native';
import {language, tr, trMessage} from '../app/l10n';
import {
  learningDialog,
  presaleDeadline,
  showLocked,
  trialPerDay,
} from '../app/learning-buy';
import {learningState, refreshLearning} from '../app/learning';
import {say} from '../app/say';
import {subtitleLook} from '../app/preferences';
import {
  type Explanation,
  explanationOf,
  Pressable,
  RubyLine,
  WordCard,
} from '../ui';
import {
  LINE_WIDTH,
  subtitleColor,
  subtitleSizes,
  SubtitleText,
} from './ui-subtitle';

/** How long playback waits after the pointer leaves the line, in ms. */
const RESUME_AFTER = 350;
/** How often the pack is asked whether a dictionary finished loading. */
const POLL = 1000;
/** The card's widest, in points. */
const CARD_WIDTH = 460;

export interface LearningLineProps {
  /** The subtitle line playing now. */
  text: string;
  /** The second subtitle now, over the first; blurred until pointed at or
   * pressed when [blur]. */
  second: string;
  /** The languages of the two. */
  language: string;
  secondLanguage: string;
  blur: boolean;
  /** The translation was pressed to show plainly, until another line comes. */
  revealed: boolean;
  onRevealed: (on: boolean) => void;
  /** The line is drawn with its words to press (a dictionary is ready),
   * else as plain text. */
  words: boolean;
  /** A word the drawer asks the card of. */
  ask?: {sentence: string; serial: number};
  /** The lines on either side, for explaining. */
  around: () => string[];
  /** The video, for what a saved word remembers. */
  id: string;
  title: string;
  /** The picture's size. */
  width: number;
  height: number;
  /** The first subtitle is one a machine heard (`mainSubtitleAutomatic`). */
  automatic: boolean;
  /** The player's bars show. */
  bars: boolean;
  playing: boolean;
  /** Seconds into the video. */
  position: number;
  volume: number;
  onToggle: () => void;
}

/** The second subtitle's line: what it says up to a blank line. */
const cleaned = (text: string) => text.split(/\n\s*\n/)[0].trim();

/** A line as one gap-free piece, for a language with no dictionary yet. */
const plain = (text: string): WordView[] => [
  {
    text,
    reading: null,
    isWord: false,
    language: '',
    hard: false,
    known: false,
    learning: false,
    unknown: false,
    hidden: false,
  },
];

export function LearningLine(props: LearningLineProps) {
  const revision = signal(0);
  const chosen = signal<{first: number; last: number} | undefined>(undefined);
  /** The sentence the card is of: the line, or one the drawer named. */
  const sentence = signal('');
  /** The line the translation was pressed to show on. */
  let pressedOn = '';
  const card = signal<Card | undefined>(undefined);
  const explanation = signal<Explanation | 'busy' | undefined>(undefined);
  const problem = signal('');
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** Playback was stopped by the pointer or a card, and goes on after. */
  let held = false;

  const sync = () => {
    refreshLearning();
    revision.set(Learning.state().revision);
  };
  const timer = setInterval(() => {
    if (Learning.state().revision !== untracked(revision)) sync();
  }, POLL);
  cleanup(() => {
    clearInterval(timer);
    if (waiting) clearTimeout(waiting);
  });

  const words = () => (
    revision(),
    WordCards.line(props.text) ?? plain(props.text)
  );
  const look = () => subtitleLook();
  const sizes = () => subtitleSizes(props.height, false, props.bars);
  const size = () => sizes().size;
  const bottom = () => sizes().bottom;

  const hold = () => {
    if (held || !props.playing) return;
    held = true;
    props.onToggle();
  };
  const release = () => {
    if (!held) return;
    held = false;
    if (!props.playing) props.onToggle();
  };
  const hover = (over: boolean) => {
    if (waiting) clearTimeout(waiting);
    if (card() || !learningState().hoverPause) return;
    if (over) hold();
    else waiting = setTimeout(release, RESUME_AFTER);
  };

  const close = () => {
    chosen.set(undefined);
    card.set(undefined);
    explanation.set(undefined);
    problem.set('');
    if (!Learning.closeTrialCard()) return release();
    // Told once, as it happens, rather than at the next lookup; the video
    // goes on when the dialog is closed.
    refreshLearning();
    told = true;
    showLocked(
      tr('The free trial is over'),
      tr('From now on, {0} free word lookups a day.', trialPerDay()),
    );
  };
  let told = false;
  effect(() => {
    if (learningDialog() || !told) return;
    told = false;
    untracked(release);
  });
  // A new line leaves the card of the old one, unless the drawer asked for it.
  effect(() => {
    const text = props.text;
    untracked(() => card() && sentence() === text && close());
  });
  // A new translation hides the one pressed to show (模糊翻译).
  effect(() => {
    const clean = cleaned(props.second);
    untracked(() => {
      if (!props.revealed) pressedOn = '';
      else if (clean && clean !== pressedOn) {
        if (pressedOn) props.onRevealed(false);
        else pressedOn = clean;
      }
    });
  });
  const reveal = () => {
    pressedOn = cleaned(props.second);
    props.onRevealed(!props.revealed);
  };

  /** Opens the card of the words [first] to [last] of [text]'s pieces. */
  const open = (text: string, first: number, last = first) => {
    const opened = WordCards.open(
      text,
      first,
      last,
      cleaned(props.second),
      props.around(),
    );
    if (opened.blocked === 'trial') {
      say(tr("Today's {0} free word lookups are used up", trialPerDay()));
      return;
    }
    if (opened.blocked) return;
    hold();
    sentence.set(text);
    chosen.set({first, last});
    explanation.set(undefined);
    problem.set('');
    card.set(opened);
  };
  effect(() => {
    const asked = props.ask;
    if (!asked) return;
    untracked(() => {
      const index = (WordCards.line(asked.sentence) ?? []).findIndex(
        w => w.isWord,
      );
      if (index >= 0) open(asked.sentence, index);
    });
  });
  const known = () => {
    const c = card();
    const range = chosen();
    if (!c || !range) return;
    WordCards.mark(sentence(), range.first, range.last, !c.marked);
    card.set({...c, marked: !c.marked});
    sync();
  };
  const add = () => {
    const c = card();
    if (
      !c ||
      !WordCards.add(
        c.language,
        c.head,
        c.draftReading,
        c.draftMeaning,
        sentence(),
        cleaned(props.second),
        props.id,
        props.title,
        Math.round(props.position * 1000),
      )
    )
      return;
    card.set({...c, kept: true});
    sync();
  };
  /** The key of the line kept as a card, "" while it is not. */
  const lineKey = signal('');
  const reviewOff = signal(false);
  const readLine = () => {
    const key = WordCards.lineKept(card()?.language ?? '', sentence());
    lineKey.set(key);
    reviewOff.set(
      key !== '' && Reviews.book().find(c => c.key === key)?.reviewOff === true,
    );
  };
  const saveLine = () => {
    const c = card();
    const e = explanation();
    if (!c || !e || e === 'busy') return;
    const key = WordCards.addLine(
      c.language,
      sentence(),
      e.translation,
      e.meaning,
      props.id,
      props.title,
      Math.round(props.position * 1000),
    );
    if (key) sync();
    readLine();
  };
  const speak = async (text: string, tongue: string) => {
    const failed = await WordCards.say(text, tongue, props.volume);
    problem.set(failed ? trMessage(failed) : '');
  };
  const explain = async (fresh: boolean) => {
    explanation.set('busy');
    problem.set('');
    try {
      explanation.set(
        explanationOf(
          await WordCards.explain(
            sentence(),
            language(),
            props.title,
            [],
            props.around(),
            fresh,
          ),
        ),
      );
      readLine();
    } catch (error) {
      explanation.set(undefined);
      problem.set(trMessage(String(error)));
    }
  };

  const cardWidth = () => Math.min(CARD_WIDTH, props.width - 24);
  const cardHeight = () =>
    Math.max(160, props.height - bottom() - size() * 3 - 24);
  return (
    <View
      accessible={false}
      style={{
        position: 'absolute',
        left: 0,
        right: 0,
        bottom: bottom(),
        alignItems: 'center',
        gap: sizes().gap,
        pointerEvents: 'box-none',
      }}
    >
      <If when={card()}>
        {c => (
          <WordCard
            card={c()}
            width={cardWidth()}
            maxHeight={cardHeight()}
            note={trialNote()}
            ending={trialEnding()}
            automatic={props.automatic}
            canExplain
            explanation={explanation()}
            problem={problem()}
            onClose={close}
            onKnown={known}
            onAdd={add}
            onSay={() => void speak(c().speak, c().language)}
            onHearLine={() => void speak(sentence(), c().language)}
            onExplain={fresh => void explain(fresh)}
            line={{kept: lineKey() !== '', reviewOff: reviewOff()}}
            onSaveLine={saveLine}
            onReviewOff={on => {
              Reviews.setReviewOff(lineKey(), on);
              reviewOff.set(on);
            }}
          />
        )}
      </If>
      <If when={cleaned(props.second)}>
        {text => {
          const line = () => (
            <SubtitleText
              second
              text={text()}
              language={props.secondLanguage}
              size={size()}
              outline={sizes().outline}
            />
          );
          return (
            <If when={props.blur} else={line()}>
              <Pressable
                look={props.revealed ? 'plain' : 'blurred'}
                accessibilityLabel={tr('Show the translation')}
                onPress={reveal}
                style={{alignItems: 'center'}}
              >
                {line()}
              </Pressable>
            </If>
          );
        }}
      </If>
      <If when={props.text}>
        <If
          when={props.words}
          else={
            <SubtitleText
              text={props.text}
              language={props.language}
              size={size()}
              outline={sizes().outline}
            />
          }
        >
          <View style={{maxWidth: LINE_WIDTH, opacity: look().opacity}}>
            <RubyLine
              words={words()}
              size={size()}
              color={subtitleColor(look().color)}
              bold={look().bold}
              font={SubtitleStyle.face(look().font, props.language)}
              outline={sizes().outline}
              background={look().background}
              chosen={sentence() === props.text ? chosen() : undefined}
              onWord={i => open(props.text, i)}
              onPhrase={(first, last) => open(props.text, first, last)}
              onHover={hover}
            />
          </View>
        </If>
      </If>
    </View>
  );
}

/** The trial is near its end: its note says so plainly, with the pre-sale's
 * last day, while the learner is in the middle of using it. */
const trialEnding = () => {
  const s = learningState();
  return !s.licensed && s.unlocked && s.trialTotalLeft <= 10;
};

/** Where the free trial stands, in a line; none once the pack is bought
 * (`_TrialNote`). */
function trialNote(): string {
  const s = learningState();
  if (s.licensed) return '';
  const left = !s.unlocked
    ? tr(
        '{0} free lookups left today · the learning pack has no limit',
        s.trialLeft,
      )
    : s.trialTotalLeft === 0
      ? tr('This is the last free trial lookup')
      : tr(
          'Free trial: {0} word lookups left with everything on',
          s.trialTotalLeft,
        );
  return [left, trialEnding() ? presaleDeadline() : '']
    .filter(part => part)
    .join(' · ');
}
