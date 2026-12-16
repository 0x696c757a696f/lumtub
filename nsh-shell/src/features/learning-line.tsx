// The subtitle line while learning: its words one by one with their
// readings, a press on a word opening its card
// (lib/ui/pages/watch_page.dart `subtitleViewFor`, lib/ui/learning/word_card.dart
// `showWordCard`). Playback waits while the pointer rests on the line
// (悬停暂停) and while a card is open.
import { cleanup, effect, signal, untracked, View } from "nsh";
import { Learning, type WordCard as Card, WordCards, type WordView } from "lumtub-native";
import { language, tr, trMessage } from "../app/l10n";
import { learningState, refreshLearning } from "../app/learning";
import { say } from "../app/say";
import { subtitleLook } from "../app/preferences";
import { type Explanation, explanationOf, RubyLine, WordCard } from "../ui";

/** How long playback waits after the pointer leaves the line, in ms. */
const RESUME_AFTER = 350;
/** How often the pack is asked whether a dictionary finished loading. */
const POLL = 1000;
/** The free word lookups a day once the trial is over. */
const TRIAL_PER_DAY = 3;
/** The card's widest, in points. */
const CARD_WIDTH = 460;
/** mpv's margin under a line, in canvas units of 720 (`sub-margin-y`). */
const MARGIN = 34;
/** The player's bars: a line sits above them while they show. */
const BARS = 92;

export interface LearningLineProps {
  /** The subtitle line playing now. */
  text: string;
  /** The video, for what a saved word remembers. */
  id: string;
  title: string;
  /** The picture's size. */
  width: number;
  height: number;
  /** The player's bars show. */
  bars: boolean;
  playing: boolean;
  /** Seconds into the video. */
  position: number;
  volume: number;
  onToggle: () => void;
}

/** A line as one gap-free piece, for a language with no dictionary yet. */
const plain = (text: string): WordView[] => [{ text, reading: null, isWord: false, language: "", hard: false, known: false, learning: false, unknown: false, hidden: false }];

export function LearningLine(props: LearningLineProps) {
  const revision = signal(0);
  const chosen = signal(-1);
  const card = signal<Card | undefined>(undefined);
  const explanation = signal<Explanation | "busy" | undefined>(undefined);
  const problem = signal("");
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

  const words = () => (revision(), WordCards.line(props.text) ?? plain(props.text));
  const look = () => subtitleLook();
  const size = () => Math.max(14, props.height * 0.05 * look().scale);
  const bottom = () => {
    const place = (props.height * (100 - look().position)) / 100 + (props.height * MARGIN) / 720;
    return props.bars ? Math.max(place, BARS) : place;
  };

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
    chosen.set(-1);
    card.set(undefined);
    explanation.set(undefined);
    problem.set("");
    release();
    if (Learning.closeTrialCard()) say(tr("The free trial is over"));
  };
  // A new line leaves the card of the old one.
  effect(() => {
    props.text;
    untracked(() => card() && close());
  });

  const open = (index: number) => {
    const opened = WordCards.open(props.text, index, "", []);
    if (opened.blocked === "trial") {
      say(tr("Today's {0} free word lookups are used up", TRIAL_PER_DAY));
      return;
    }
    if (opened.blocked) return;
    hold();
    chosen.set(index);
    explanation.set(undefined);
    problem.set("");
    card.set(opened);
  };
  const known = () => {
    const c = card();
    if (!c) return;
    WordCards.mark(props.text, chosen(), !c.marked);
    card.set({ ...c, marked: !c.marked });
    sync();
  };
  const add = () => {
    const c = card();
    if (!c || !WordCards.add(c.language, c.head, c.draftReading, c.draftMeaning, props.text, "", props.id, props.title, Math.round(props.position * 1000))) return;
    card.set({ ...c, kept: true });
    sync();
  };
  const speak = async (text: string, tongue: string) => {
    const failed = await WordCards.say(text, tongue, props.volume);
    problem.set(failed ? trMessage(failed) : "");
  };
  const explain = async (fresh: boolean) => {
    explanation.set("busy");
    problem.set("");
    try {
      explanation.set(explanationOf(await WordCards.explain(props.text, language(), props.title, [], [], fresh)));
    } catch (error) {
      explanation.set(undefined);
      problem.set(trMessage(String(error)));
    }
  };

  const cardWidth = () => Math.min(CARD_WIDTH, props.width - 24);
  const cardHeight = () => Math.max(160, props.height - bottom() - size() * 3 - 24);
  return (
    <View
      accessible={false}
      style={{ position: "absolute", left: 0, right: 0, bottom: bottom(), alignItems: "center", gap: 8, paddingHorizontal: 12, pointerEvents: "box-none", opacity: look().opacity }}
    >
      <If when={card()}>
        {(c) => (
          <WordCard
            card={c()}
            width={cardWidth()}
            maxHeight={cardHeight()}
            note={trialNote()}
            canExplain
            explanation={explanation()}
            problem={problem()}
            onClose={close}
            onKnown={known}
            onAdd={add}
            onSay={() => void speak(c().speak, c().language)}
            onHearLine={() => void speak(props.text, c().language)}
            onExplain={(fresh) => void explain(fresh)}
          />
        )}
      </If>
      <If when={props.text}>
        <RubyLine
          words={words()}
          size={size()}
          color={`#${look().color.toString(16).padStart(6, "0")}`}
          bold={look().bold}
          font={look().font}
          background={look().background}
          chosen={chosen()}
          onWord={open}
          onHover={hover}
        />
      </If>
    </View>
  );
}

/** Where the free trial stands, in a line; none once the pack is bought. */
function trialNote(): string {
  const s = learningState();
  if (s.unlocked && !s.inTrial) return "";
  if (s.licensed) return "";
  return s.inTrial
    ? tr("Free trial: everything on for {0} more word lookups, then {1} a day. Buy once to keep it all.", s.trialTotalLeft, TRIAL_PER_DAY)
    : tr("Trial over. Free today: {0} of {1} word lookups left. Buy once to turn everything back on.", s.trialLeft, TRIAL_PER_DAY);
}
