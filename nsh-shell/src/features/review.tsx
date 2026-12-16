import {cleanup, keymap, Scroll, signal, Text, View} from 'nsh';
import {type BookCard, Reviews} from 'lumtub-native';
import {tr} from '../app/l10n';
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
  Button,
  display,
  Icon,
  inkOf,
  Meter,
  PageBar,
  Panel,
  space,
  type,
} from '../ui';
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

/** The word in its line: the line first with the word lit up in it, the
 * reading, meaning and translation once shown (`SavedWordCard`). */
function WordFace(props: {card: BookCard; shown: boolean}) {
  const card = () => props.card;
  const at = () =>
    card().line
      ? -1
      : card().sentence.toLowerCase().indexOf(card().word.toLowerCase());
  return (
    <Panel>
      <Scroll style={{flex: 1}} contentStyle={{gap: space.md}}>
        <If when={!card().line}>
          <Text
            class="text-foreground"
            style={{fontSize: display.md, fontWeight: '700'}}
          >
            {card().word}
          </Text>
        </If>
        <If when={card().sentence}>
          <Text
            class="text-foreground"
            style={{fontSize: type.title, lineHeight: 26}}
          >
            <If when={at() >= 0} else={card().sentence}>
              {card().sentence.slice(0, at())}
              <Text
                style={{
                  color: inkOf('learning'),
                  fontWeight: '700',
                  textDecorationLine: 'underline',
                }}
              >
                {card().sentence.slice(at(), at() + card().word.length)}
              </Text>
              {card().sentence.slice(at() + card().word.length)}
            </If>
          </Text>
        </If>
        <If when={props.shown}>
          <View
            class="border-t border-border"
            style={{paddingTop: space.md, gap: space.xs}}
          >
            <If when={card().reading}>
              <Text class="text-primary" style={{fontSize: type.title}}>
                {card().reading}
              </Text>
            </If>
            <If when={card().meaning}>
              <Text class="text-foreground" style={{fontSize: type.body}}>
                {card().meaning}
              </Text>
            </If>
            <If when={card().translation}>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.body, paddingTop: space.sm}}
              >
                {card().translation}
              </Text>
            </If>
            <If when={card().video}>
              <View style={{alignItems: 'flex-start', paddingTop: space.sm}}>
                <Button
                  label={`${card().title || tr('Watch this moment')} · ${clock(card().atMs)}`}
                  icon="playCircle"
                  variant="ghost"
                  size="sm"
                  onPress={() =>
                    watchMoment(card().video, card().title, card().atMs)
                  }
                />
              </View>
            </If>
          </View>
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

/** 复习单词 (lib/ui/learning/review_page.dart): the cards due and some
 * new ones, each turned over to its answer and graded; [video] keeps
 * to the words heard in one video. */
export function ReviewPage(props: {video?: string}) {
  const first = Reviews.today(clockOffset(), props.video ?? null);
  const queue = signal<BookCard[]>(first.queue);
  const total = signal(first.queue.length);
  const done = signal(0);
  const shown = signal(false);
  const focus = signal(first.focus);
  let since = Date.now();
  const current = () => queue()[0];
  const reveal = () => {
    if (current() && !shown()) shown.set(true);
  };
  const grade = (g: number) => {
    const card = current();
    if (!card || !shown()) return;
    Reviews.grade(card.key, g, (Date.now() - since) / 1000, clockOffset());
    queue.set(g === 1 ? [...queue().slice(1), card] : queue().slice(1));
    if (g !== 1) done.set(done() + 1);
    shown.set(false);
    since = Date.now();
    refreshReview();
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
                          {tr('{0} left', queue().length)}
                        </Text>
                      </View>
                    </Panel>
                  </If>
                  <View style={{flex: 1}}>
                    <WordFace card={card()} shown={shown()} />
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
                      {tr(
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
