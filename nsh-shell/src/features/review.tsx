import {
  cleanup,
  effect,
  Image,
  type JSX,
  keymap,
  PanResponder,
  Scroll,
  signal,
  Text,
  View,
} from 'nsh';
import {Haptics} from 'nsh/mobile';
import {
  type BookCard,
  LearningExport,
  ReviewText,
  Reviews,
  WordCards,
} from 'lumtub-native';
import {touchFirst} from '../app/form';
import {language, tr, trMessage} from '../app/l10n';
import {say} from '../app/say';
import {tv} from '../app/tv';
import {buyLearningPack} from '../app/learning-buy';
import {learningState} from '../app/learning';
import {
  clockOffset,
  intervalLabel,
  refreshReview,
  watchMoment,
} from '../app/learning-study';
import {back} from '../app/nav';
import {
  expanding,
  Button,
  display,
  type Explanation,
  explanationOf,
  GlassCard,
  Icon,
  inkOf,
  LineExplanation,
  Meter,
  OnOff,
  PageBar,
  Panel,
  Pressable,
  space,
  Spinner,
  StateChip,
  type,
} from '../ui';
import {EASE_OUT_CUBIC_POINTS, EXPAND} from '../app/motion';
import type {Ink} from '../ui';
import {Price} from './learning-buy';

/** The grades, in the order of their keys: what they are called, the
 * colour that means it, and the key. */
const GRADES: {grade: number; label: string; ink: Ink}[] = [
  {grade: 1, label: 'Forgot', ink: 'forgot'},
  {grade: 2, label: 'Hard', ink: 'hard'},
  {grade: 3, label: 'Remembered', ink: 'good'},
  {grade: 4, label: 'Easy', ink: 'easy'},
];

/** A clock reading of [ms], as `m:ss` (`clockOf`). */
export function clock(ms: number): string {
  const s = Math.floor(ms / 1000);
  const m = `${Math.floor(s / 60) % 60}:${String(s % 60).padStart(2, '0')}`;
  return s >= 3600 ? `${Math.floor(s / 3600)}:${m.padStart(5, '0')}` : m;
}

/** What a card's front asks (`_Ask`). */
type Ask = 'meaning' | 'listen' | 'cloze';

const ASKS: Record<Ask, () => string> = {
  meaning: () => tr('Think of what it means, then turn the card over'),
  listen: () =>
    tr('Listen to the line: catch the word and think of what it means'),
  cloze: () => tr('Which word fills the gap, and what does it mean?'),
};

/** How well the word is held, in plain words (`_status`). */
function memoryNote(card: BookCard): string {
  const [recall, stability] = Reviews.memory(card.key);
  if (recall === undefined) return tr('First time you review it');
  if (recall < 0.8) return tr('It was slipping away: good it came back now');
  return stability < 21 ? tr('Still settling in') : tr('Well remembered');
}

/** The line, with the word lit up in it, or a gap for it (`_line`). */
function Line(props: {card: BookCard; gap?: boolean}) {
  const card = () => props.card;
  const lit = () => ReviewText.lit(card());
  return (
    <Text
      class="text-foreground"
      style={{fontSize: type.title, lineHeight: type.title * 1.6}}
    >
      <If when={lit()} else={card().sentence}>
        {card().sentence.slice(0, lit()?.start)}
        <Text
          style={{
            color: inkOf('learning'),
            fontWeight: '700',
            textDecorationLine: props.gap ? 'none' : 'underline',
          }}
        >
          {props.gap
            ? ` ${'＿'.repeat(Math.max(2, Math.min([...card().word].length, 6)))} `
            : card().sentence.slice(lit()?.start, lit()?.end)}
        </Text>
        {card().sentence.slice(lit()?.end)}
      </If>
    </Text>
  );
}

/** One labelled line of the back: meaning, part of speech, sentence, translation (`_row`). */
function Row(props: {label: string; children: JSX.Element}) {
  return (
    <View
      style={{flexDirection: 'row', gap: space.md, alignItems: 'flex-start'}}
    >
      <View
        class="bg-muted rounded-(--radius)"
        style={{minWidth: 52, paddingHorizontal: space.sm, paddingVertical: 2}}
      >
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {props.label}
        </Text>
      </View>
      <View style={{flex: 1}}>{props.children}</View>
    </View>
  );
}

/** The word's card: its front by what is asked, its back with the meaning,
 * word class, line, translation, where it was heard, and Explain and Send
 * to Anki (`SavedWordCard`, `_SceneStage._back`). */
export function WordFace(props: {
  card: BookCard;
  shown: boolean;
  onHear: () => void;
  onReveal: () => void;
}) {
  const card = () => props.card;
  const ask = () => ReviewText.ask(props.card) as Ask;
  const hear = (
    <Button
      label={tr('Play the line again (R)')}
      icon="speakerHigh"
      iconOnly
      variant="ghost"
      onPress={props.onHear}
    />
  );
  const explanation = signal<Explanation | 'busy' | undefined>(undefined);
  const problem = signal('');
  // The next card starts without the last one's explanation.
  effect(() => {
    void card().key;
    explanation.set(undefined);
    problem.set('');
  });
  const explain = async (fresh: boolean) => {
    explanation.set('busy');
    problem.set('');
    try {
      explanation.set(
        explanationOf(
          await WordCards.explain(
            card().sentence,
            language(),
            card().title,
            [],
            [],
            fresh,
          ),
        ),
      );
    } catch (error) {
      explanation.set(undefined);
      problem.set(trMessage(String(error)));
    }
  };
  const toAnki = async () => {
    try {
      const added = await LearningExport.ankiSend([card().key]);
      say(
        added === 0
          ? tr('Nothing new: these words are in the Lumtub deck already')
          : tr('{0} words added to the Lumtub deck in Anki', added),
      );
    } catch (error) {
      say(trMessage(String(error)));
    }
  };
  const meaning = () => ReviewText.wordClass(card().line ? '' : card().meaning);
  const head = (big: boolean) => (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        justifyContent: big ? 'center' : 'flex-start',
        gap: space.md,
      }}
    >
      <If when={!card().line}>
        <Text
          class="text-foreground"
          style={{fontSize: big ? display.md : display.sm, fontWeight: '800'}}
        >
          {card().word}
        </Text>
      </If>
      <If when={card().reading}>
        <Text class="text-muted-foreground" style={{fontSize: type.title}}>
          {card().reading}
        </Text>
      </If>
      <If when={card().sentence}>{hear}</If>
      <If when={!big}>
        <StateChip label={tr('Being learnt')} color={inkOf('learning')} />
      </If>
    </View>
  );
  return (
    <Panel fill>
      <Scroll style={{flex: 1}} contentStyle={{gap: space.md}}>
        <If
          when={props.shown}
          else={
            <Pressable
              look="plain"
              accessibilityLabel={tr('Show the answer')}
              onPress={props.onReveal}
              style={{gap: space.lg, alignItems: 'center', padding: space.md}}
            >
              <If when={ask() === 'meaning'}>{head(true)}</If>
              <If when={ask() === 'listen'}>
                <Button
                  label={tr('Play the line again (R)')}
                  icon="speakerHigh"
                  variant="secondary"
                  onPress={props.onHear}
                />
              </If>
              <If when={ask() !== 'listen' && card().sentence}>
                <Line card={card()} gap={ask() === 'cloze'} />
              </If>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.body, textAlign: 'center'}}
              >
                {ASKS[ask()]()}
              </Text>
            </Pressable>
          }
        >
          {head(false)}
          <If when={meaning().rest || meaning().pos}>
            <Row label={tr('Meaning')}>
              <Text class="text-foreground" style={{fontSize: type.body}}>
                {meaning().rest || card().meaning}
              </Text>
            </Row>
          </If>
          <If when={meaning().pos}>
            <Row label={tr('Word class')}>
              <Text class="text-foreground" style={{fontSize: type.body}}>
                {meaning().pos}
              </Text>
            </Row>
          </If>
          <If when={card().sentence}>
            <Row label={tr('Line')}>
              <Line card={card()} />
            </Row>
          </If>
          <If when={card().translation}>
            <Row label={tr('Translation')}>
              <Text class="text-muted-foreground" style={{fontSize: type.body}}>
                {card().translation}
              </Text>
            </Row>
          </If>
          <If when={card().line && card().meaning}>
            <Row label={tr('Explanation')}>
              <Text class="text-foreground" style={{fontSize: type.body}}>
                {card().meaning}
              </Text>
            </Row>
          </If>
          <If when={card().video}>
            <Pressable
              look="card"
              accessibilityLabel={`${card().title || tr('Watch this moment')}, ${tr('Heard at {0}', clock(card().atMs))}`}
              onPress={() =>
                watchMoment(card().video, card().title, card().atMs)
              }
              style={{
                flexDirection: 'row',
                gap: space.md,
                alignItems: 'center',
                padding: space.sm,
              }}
            >
              <Image
                src={`https://i.ytimg.com/vi/${card().video}/mqdefault.jpg`}
                accessible={false}
                class="rounded-(--radius-thumbnail)"
                style={{width: 112, height: 63, objectFit: 'cover'}}
              />
              <View style={{flex: 1, gap: 2}}>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {tr('Heard in the video')}
                </Text>
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: type.body,
                    fontWeight: '600',
                    numberOfLines: 2,
                  }}
                >
                  {card().title || tr('Watch this moment')}
                </Text>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {tr('Heard at {0}', clock(card().atMs))}
                </Text>
              </View>
            </Pressable>
          </If>
          <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
            <If when={card().sentence}>
              <Button
                label={tr('Explain this line with AI')}
                icon="sparkle"
                variant="secondary"
                busy={explanation() === 'busy'}
                onPress={() => void explain(false)}
              />
            </If>
            <If when={!touchFirst && !tv()}>
              <Button
                label={tr('Send to Anki')}
                icon="cards"
                variant="secondary"
                onPress={() => void toAnki()}
              />
            </If>
          </View>
          <If when={problem()}>
            <Text
              role="alert"
              class="text-destructive"
              style={{fontSize: type.caption}}
            >
              {problem()}
            </Text>
          </If>
          <If when={explanation() === 'busy'}>
            <Spinner label={tr('Asking AI…')} />
          </If>
          <If when={explanation() !== 'busy' && explanation()}>
            {e => (
              <GlassCard>
                <View style={{padding: space.md, gap: space.sm}}>
                  <LineExplanation explanation={e() as Explanation} />
                  <View style={{flexDirection: 'row'}}>
                    <Button
                      label={tr('Ask again')}
                      icon="arrowsClockwise"
                      size="sm"
                      variant="video"
                      onPress={() => void explain(true)}
                    />
                  </View>
                </View>
              </GlassCard>
            )}
          </If>
        </If>
      </Scroll>
    </Panel>
  );
}

/** The four grades, each with what it gives (the interval) unless focus
 * mode is on (`_GradeButtons`). */
function GradeButtons(props: {
  card: BookCard;
  quiet: boolean;
  onGrade: (grade: number) => void;
}) {
  const intervals = () => Reviews.preview(props.card.key);
  return (
    <View style={{flexDirection: 'row', gap: space.sm}}>
      <Each of={GRADES}>
        {(g, i) => (
          <View style={{flex: 1, gap: space.xs, alignItems: 'stretch'}}>
            <Button
              label={`${tr(g().label)}`}
              accessibilityLabel={
                props.quiet
                  ? tr(g().label)
                  : `${tr(g().label)}, ${intervalLabel(intervals()[i()] ?? 0)}`
              }
              variant="secondary"
              onPress={() => props.onGrade(g().grade)}
            />
            <View
              style={{
                height: 3,
                borderRadius: 2,
                backgroundColor: inkOf(g().ink),
              }}
            />
            <If when={!props.quiet}>
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  justifyContent: 'center',
                  gap: space.xs,
                }}
              >
                <Icon name="clock" size={13} tone="muted-foreground" />
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {intervalLabel(intervals()[i()] ?? 0)}
                </Text>
              </View>
            </If>
          </View>
        )}
      </Each>
    </View>
  );
}

/** All done for now: what today did, the streak and the words learnt
 * (`_ReviewDone`). */
function Done(props: {done: number}) {
  const today = Reviews.today(clockOffset(), null);
  const words = Reviews.book().length > 0;
  const stat = (value: number, label: string) => (
    <View style={{alignItems: 'center', gap: 2}}>
      <Text
        class="text-primary"
        style={{fontSize: display.md, fontWeight: '800'}}
      >
        {String(value)}
      </Text>
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.caption, textAlign: 'center'}}
      >
        {label}
      </Text>
    </View>
  );
  return (
    <Panel>
      <View
        role="alert"
        style={{alignItems: 'center', gap: space.md, padding: space.md}}
      >
        <Icon name="checkCircle" size={56} tone="primary" />
        <Text
          role="header"
          class="text-foreground"
          style={{
            fontSize: type.heading,
            fontWeight: '700',
            textAlign: 'center',
          }}
        >
          {!words
            ? tr('No words yet')
            : props.done > 0
              ? tr('Done for today')
              : tr('Nothing to review right now')}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, textAlign: 'center'}}
        >
          {!words
            ? tr(
                'Tap words in subtitles and add them to the vocabulary book; they come back here when it is time.',
              )
            : today.nextIn < 0
              ? ''
              : tr(
                  'The next words come back in {0}.',
                  intervalLabel(today.nextIn),
                )}
        </Text>
        <If when={words}>
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              justifyContent: 'center',
              gap: space.xxl,
              paddingTop: space.md,
            }}
          >
            {stat(props.done, tr('reviewed now'))}
            {stat(today.streak, tr('days in a row'))}
            {stat(today.known, tr('words learnt'))}
          </View>
        </If>
        <Button label={tr('Back')} onPress={() => back()} />
      </View>
    </Panel>
  );
}

/** Word review (lib/ui/learning/review_page.dart): the cards due and some
 * new ones, each turned over to its answer and graded; [video] keeps
 * to the words heard in one video. */
export function ReviewPage(props: {video?: string}) {
  const first = Reviews.today(clockOffset(), props.video ?? null);
  const queue = signal<BookCard[]>(first.queue);
  const total = signal(first.queue.length);
  const done = signal(0);
  const shown = signal(false);
  const focus = signal(first.focus);
  /** Each card's line is read as the card comes up (播放原句). */
  const autoplay = signal(first.autoplay);
  let since = Date.now();
  const current = () => queue()[0];
  /** Reads the line aloud, when the learner leaves it to play by itself
   * or asks [force] (`_playLine`). */
  const hear = (force: boolean) => {
    const card = current();
    if (!card?.sentence || !(force || autoplay())) return;
    void WordCards.say(card.sentence, card.language, 100);
  };
  hear(false);
  const reveal = () => {
    if (current() && !shown()) {
      Haptics.selection();
      expanding(EXPAND.review, EASE_OUT_CUBIC_POINTS);
      shown.set(true);
    }
  };
  const grade = (g: number) => {
    const card = current();
    if (!card || !shown()) return;
    Reviews.grade(card.key, g, (Date.now() - since) / 1000, clockOffset());
    queue.set(g === 1 ? [...queue().slice(1), card] : queue().slice(1));
    if (g !== 1) done.set(done() + 1);
    shown.set(false);
    since = Date.now();
    Haptics.selection();
    refreshReview();
    hear(false);
  };
  // On a touch screen a swipe right is Remembered and a swipe left Forgot.
  const swipe = PanResponder.create({
    onMoveShouldSetPanResponder: (_, g) =>
      touchFirst &&
      shown() &&
      Math.abs(g.dx) > 18 &&
      Math.abs(g.dx) > Math.abs(g.dy),
    onPanResponderRelease: (_, g) => {
      if (Math.abs(g.dx) >= 60) grade(g.dx > 0 ? 3 : 1);
    },
  });
  const useAutoplay = (on: boolean) => {
    autoplay.set(on);
    Reviews.setAutoplay(on);
  };
  const toggleFocus = () => {
    focus.set(!focus());
    Reviews.setFocus(focus());
  };
  const press = (g: number) => () => grade(g);
  cleanup(
    keymap.bind({
      space: () => (shown() ? grade(3) : reveal()),
      enter: () => (shown() ? grade(3) : reveal()),
      '1': press(1),
      '2': press(2),
      '3': press(3),
      '4': press(4),
      f: toggleFocus,
      r: () => hear(true),
    }),
  );
  return (
    <View style={{flex: 1}}>
      <PageBar
        title={tr('Review words')}
        trailing={
          <If when={learningState().unlocked}>
            <Button
              label={
                focus()
                  ? tr('Leave focus mode (F)')
                  : tr('Focus mode: no numbers (F)')
              }
              icon="filmStrip"
              iconOnly
              variant="ghost"
              active={focus()}
              onPress={toggleFocus}
            />
          </If>
        }
      />
      <View style={{flex: 1, alignItems: 'center', padding: space.xl}}>
        <View style={{flex: 1, width: '100%', maxWidth: 660, gap: space.md}}>
          <If
            when={learningState().unlocked}
            else={
              <View
                style={{alignItems: 'center', gap: space.md, padding: space.xl}}
              >
                <Icon name="lock" size={40} tone="muted-foreground" />
                <Text
                  role="header"
                  class="text-foreground"
                  style={{
                    fontSize: type.title,
                    fontWeight: '700',
                    textAlign: 'center',
                  }}
                >
                  {tr('Review is part of the learning pack')}
                </Text>
                <Text
                  class="text-muted-foreground"
                  style={{textAlign: 'center'}}
                >
                  {tr(
                    'Words come back just before you would forget them, each with the line it was said in.',
                  )}
                </Text>
                <Price />
                <Button
                  label={tr('Buy the learning pack')}
                  variant="primary"
                  onPress={() => void buyLearningPack()}
                />
              </View>
            }
          >
            <If when={current()} else={<Done done={done()} />}>
              {card => (
                <>
                  <If when={!focus()}>
                    <Panel>
                      <View
                        accessibilityLabel={tr('{0} left', queue().length)}
                        style={{
                          flexDirection: 'row',
                          alignItems: 'center',
                          gap: space.md,
                        }}
                      >
                        <View style={{flex: 1}}>
                          <Meter value={total() === 0 ? 0 : done() / total()} />
                        </View>
                        <Text
                          class="text-muted-foreground"
                          style={{fontSize: type.caption}}
                        >
                          {memoryNote(card())}
                        </Text>
                        <Text
                          class="text-muted-foreground"
                          style={{fontSize: type.caption}}
                        >
                          {tr('{0} left', queue().length)}
                        </Text>
                      </View>
                    </Panel>
                  </If>
                  <View
                    style={{
                      flexDirection: 'row',
                      alignItems: 'center',
                      justifyContent: 'flex-end',
                      gap: space.sm,
                    }}
                  >
                    <Icon
                      name="speakerHigh"
                      size={14}
                      tone="muted-foreground"
                    />
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption}}
                    >
                      {tr('Play the line by itself')}
                    </Text>
                    <OnOff
                      label={tr('Play the line by itself')}
                      checked={autoplay()}
                      onChange={useAutoplay}
                    />
                  </View>
                  <View style={{flex: 1}} {...swipe.panHandlers}>
                    <WordFace
                      card={card()}
                      shown={shown()}
                      onHear={() => hear(true)}
                      onReveal={reveal}
                    />
                  </View>
                  <Panel>
                    <If
                      when={shown()}
                      else={
                        <Button
                          label={tr('Show the answer')}
                          icon="eye"
                          variant="primary"
                          onPress={reveal}
                        />
                      }
                    >
                      <GradeButtons
                        card={card()}
                        quiet={focus()}
                        onGrade={grade}
                      />
                    </If>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption, textAlign: 'center'}}
                    >
                      {touchFirst
                        ? tr(
                            'Tap the card for the answer · swipe right: remembered, left: forgot',
                          )
                        : tr(
                            'Space shows the answer · 1 2 3 4 grade · R plays the line again · F focus mode',
                          )}
                    </Text>
                  </Panel>
                </>
              )}
            </If>
          </If>
        </View>
      </View>
    </View>
  );
}
