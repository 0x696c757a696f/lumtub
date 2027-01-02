// 复习生词 (lib/ui/learning/review_page.dart): the vocabulary book's words
// that are due, one at a time, each in the line it was heard in, with that
// line's own sound.
import {Reveal} from '../ui/Reveal';
import {
  cleanup,
  effect,
  type JSX,
  keymap,
  PanResponder,
  Scroll,
  signal,
  Text,
  View,
} from 'nsh';
import {Haptics} from 'nsh/mobile';
import {type BookCard, Reviews, WordMedia} from 'lumtub-native';
import {isPhone, touchFirst} from '../app/form';
import {tr} from '../app/l10n';
import {tv} from '../app/tv';
import {buyLearningPack} from '../app/learning-buy';
import {learningState} from '../app/learning';
import {
  clockOffset,
  intervalLabel,
  refreshReview,
  reviewOf,
} from '../app/learning-study';
import {sendToAnki} from '../app/learning-anki';
import {back} from '../app/nav';
import {
  smoothWheel,
  Button,
  display,
  expanding,
  Icon,
  type IconName,
  Meter,
  onPage,
  PageBar,
  Pressable,
  space,
  type,
  Plate,
} from '../ui';
import {EASE_OUT_CUBIC_POINTS, EXPAND} from '../app/motion';
import {explaining, explainLine} from './line-explanation';
import {dialogOpen} from '../ui/Modal';
import {PageAway} from '../app/page-away';
import {Price} from './learning-buy';
import {GradeButtons} from './review-grades';
import {keyHint, ReviewScene, ShowButton} from './review-scene';
import {hearCard, SavedWordCard} from './saved-word';

/** The widest the review of a word saved without a video gets. */
const WIDTH = 660;
/** How far a finger moves before a swipe is one, and how fast (points a
 * second) it has to leave to grade. */
const SWIPE = {from: 18, flick: 300};
/** The grades of a swipe and of Space. */
const FORGOT = 1;
const REMEMBERED = 3;

/** What the page says in place of a card: its [icon], [title] and [text],
 * and what can be done under them (`_ReviewDone`, `_ReviewLocked`). */
function Notice(props: {
  icon: IconName;
  chosen?: boolean;
  title: string;
  text: string;
  children: JSX.Element;
}) {
  const size = () => (props.chosen ? 56 : 40);
  return (
    <Plate>
      <View
        role={props.chosen ? 'alert' : undefined}
        style={{alignItems: 'center', padding: tv() ? space.xl : space.md}}
      >
        <Icon
          name={props.icon}
          size={tv() ? size() + 8 : size()}
          tone={props.chosen ? 'primary' : 'muted-foreground'}
        />
        <Text
          role="header"
          class="text-foreground"
          style={{
            marginTop: space.md,
            fontSize: !props.chosen
              ? type.title
              : tv()
                ? display.sm
                : type.titleLarge,
            fontWeight: '700',
            textAlign: 'center',
          }}
        >
          {props.title}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{
            marginTop: space.sm,
            fontSize: tv() ? type.title : type.body,
            textAlign: 'center',
          }}
        >
          {props.text}
        </Text>
        {props.children}
      </View>
    </Plate>
  );
}

/** Review is a part of the learning pack. */
function Locked(props: {main: (focus: () => void) => void}) {
  return (
    <Notice
      icon="lock"
      title={tr('Review is part of the learning pack')}
      text={tr(
        'Words come back just before you would forget them, each with the line it was said in.',
      )}
    >
      <View style={{marginTop: space.md}}>
        <Price />
      </View>
      <View style={{marginTop: space.lg}}>
        <Button
          label={tr('Buy the learning pack')}
          variant="primary"
          height={48}
          focus={props.main}
          onPress={() => void buyLearningPack()}
        />
      </View>
    </Notice>
  );
}

/** All done for now: what this session did, the streak and the words
 * learnt. */
function Done(props: {done: number; main: (focus: () => void) => void}) {
  const today = reviewOf();
  const words = Reviews.book().length > 0;
  const stat = (value: number, label: string) => (
    <View style={{alignItems: 'center', gap: 2}}>
      <Text
        class="text-primary"
        style={{fontSize: display.sm, fontWeight: '800'}}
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
  const title = () => {
    if (!words) return tr('No words yet');
    return props.done > 0
      ? tr('Done for today')
      : tr('Nothing to review right now');
  };
  const next = () => {
    if (!words)
      return tr(
        'Tap words in subtitles and add them to the vocabulary book; they come back here when it is time.',
      );
    return today.nextIn < 0
      ? ''
      : tr('The next words come back in {0}.', intervalLabel(today.nextIn));
  };
  return (
    <Notice icon="checkCircle" chosen title={title()} text={next()}>
      <If when={words}>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            justifyContent: 'center',
            columnGap: space.xxl,
            rowGap: space.lg,
            marginTop: space.xl,
          }}
        >
          {stat(props.done, tr('reviewed now'))}
          {stat(today.streak, tr('days in a row'))}
          {stat(today.known, tr('words learnt'))}
        </View>
      </If>
      <View style={{marginTop: space.xl}}>
        <Button
          label={tr('Back')}
          height={44}
          focus={props.main}
          onPress={() => back()}
        />
      </View>
    </Notice>
  );
}

/** How much of the session is done (`_Progress`). */
function Progress(props: {done: number; total: number; left: number}) {
  const left = () => tr('{0} left', props.left);
  return (
    <Plate style={{paddingVertical: space.sm}}>
      <View
        accessible
        accessibilityLabel={left()}
        style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}
      >
        <View style={{flex: 1}}>
          <Meter value={props.total === 0 ? 0 : props.done / props.total} />
        </View>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, fontWeight: '500'}}
        >
          {left()}
        </Text>
      </View>
    </Plate>
  );
}

/** The review of a word saved without a video: its card, and the answer or
 * the grades under it. */
function PlainReview(props: {
  card: BookCard;
  shown: boolean;
  quiet: boolean;
  done: number;
  total: number;
  left: number;
  main: (focus: () => void) => void;
  onShow: () => void;
  onGrade: (grade: number) => void;
  onHear: () => void;
}) {
  const card = () => (
    <SavedWordCard
      card={props.card}
      shown={props.shown}
      sound
      onHear={props.onHear}
    />
  );
  return (
    <>
      <If when={!props.quiet}>
        <Progress done={props.done} total={props.total} left={props.left} />
      </If>
      <Scroll smoothWheel={smoothWheel()} style={{flex: 1}}>
        <Plate>
          {/* On a touch screen the card itself answers. */}
          <If when={touchFirst && !props.shown} else={card()}>
            <Pressable
              look="plain"
              accessibilityLabel={tr('Show the answer')}
              onPress={props.onShow}
              style={{alignItems: 'stretch'}}
            >
              {card()}
            </Pressable>
          </If>
        </Plate>
      </Scroll>
      <Plate>
        <If
          when={props.shown}
          else={
            <ShowButton
              ground={onPage}
              main={props.main}
              onShow={props.onShow}
            />
          }
        >
          <GradeButtons
            card={props.card}
            quiet={props.quiet}
            ground={onPage}
            stacked={isPhone()}
            main={props.main}
            onGrade={props.onGrade}
          />
        </If>
        <If when={!tv()}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, textAlign: 'center'}}
          >
            {touchFirst
              ? tr(
                  'Tap the card for the answer · swipe right: remembered, left: forgot',
                )
              : keyHint()}
          </Text>
        </If>
      </Plate>
    </>
  );
}

/** The page: the cards due and some new ones, each turned over to its
 * answer and graded; [video] keeps to the words heard in one video. */
export function ReviewPage(props: {video?: string}) {
  const first = reviewOf(props.video);
  const queue = signal<BookCard[]>(first.queue);
  const total = first.queue.length;
  const done = signal(0);
  const shown = signal(false);
  const quiet = signal(first.focus);
  /** Each card's line plays as the card comes up (播放原句). */
  const autoplay = signal(first.autoplay);
  let since = Date.now();
  const current = () => queue()[0];
  const hear = () => {
    const card = current();
    if (card) void hearCard(card);
  };
  if (first.autoplay && learningState().unlocked) hear();
  // A TV's remote waits on the page's main button, card after card.
  let focusMain: (() => void) | undefined;
  const main = (focus: () => void) => (focusMain = focus);
  effect(() => {
    void [current(), shown()];
    if (!tv()) return;
    const soon = setTimeout(() => focusMain?.(), 0);
    cleanup(() => clearTimeout(soon));
  });
  const reveal = () => {
    if (!current() || shown()) return;
    Haptics.selection();
    expanding(EXPAND.review, EASE_OUT_CUBIC_POINTS);
    shown.set(true);
  };
  const grade = (g: number) => {
    const card = current();
    if (!card || !shown()) return;
    Reviews.grade(card.key, g, (Date.now() - since) / 1000, clockOffset());
    const rest = queue().slice(1);
    // Forgotten: once more at the end of this session.
    queue.set(g === FORGOT ? [...rest, card] : rest);
    if (g !== FORGOT) done.set(done() + 1);
    shown.set(false);
    since = Date.now();
    Haptics.selection();
    refreshReview();
    if (autoplay()) hear();
  };
  // On a touch screen a swipe right is Remembered and a swipe left Forgot.
  const swipe = PanResponder.create({
    onMoveShouldSetPanResponder: (_, g) =>
      touchFirst &&
      shown() &&
      Math.abs(g.dx) > SWIPE.from &&
      Math.abs(g.dx) > Math.abs(g.dy),
    onPanResponderRelease: (_, g) => {
      // A flick grades; a slow drag goes back.
      if (Math.abs(g.vx) >= SWIPE.flick) grade(g.vx > 0 ? REMEMBERED : FORGOT);
    },
  });
  const useAutoplay = (on: boolean) => {
    autoplay.set(on);
    Reviews.setAutoplay(on);
  };
  const toggleQuiet = () => {
    quiet.set(!quiet());
    Reviews.setFocus(quiet());
  };
  const explain = () => {
    const card = current();
    if (!card) return;
    explainLine({
      text: card.sentence,
      title: card.title,
      around: [],
      video: card.video,
      at: card.atMs / 1000,
      onHear: WordMedia.sounded(card.key) ? hear : undefined,
    });
  };
  const anki = () => {
    const card = current();
    if (card) void sendToAnki([card.key]);
  };
  const press = (g: number) => () => grade(g);
  const go = () => (shown() ? grade(REMEMBERED) : reveal());
  // The keys are the page's while it is in front: not under the video
  // watched from it, nor under an explanation or another dialog.
  const away = PageAway();
  effect(() => {
    if (away() || dialogOpen() || explaining()) return;
    cleanup(
      keymap.bind({
        // On a TV these press what the remote is on.
        ...(tv() ? undefined : {space: go, enter: go}),
        '1': press(1),
        '2': press(2),
        '3': press(3),
        '4': press(4),
        f: toggleQuiet,
        r: hear,
      }),
    );
  });
  /** Of what the review is, a card at a time. */
  const session = (card: () => BookCard) => ({
    get card() {
      return card();
    },
    get shown() {
      return shown();
    },
    get done() {
      return done();
    },
    total,
    get left() {
      return queue().length;
    },
    get quiet() {
      return quiet();
    },
    main,
    onShow: reveal,
    onGrade: grade,
    onHear: hear,
  });
  const column = (children: JSX.Element, centred: boolean) => (
    <View
      style={{
        flex: 1,
        alignItems: 'center',
        padding: tv() ? space.xxl : isPhone() ? space.md : space.xl,
      }}
    >
      <View
        style={{
          flex: 1,
          width: '100%',
          maxWidth: WIDTH,
          gap: space.md,
          justifyContent: centred ? 'center' : undefined,
        }}
      >
        {children}
      </View>
    </View>
  );
  return (
    <View style={{flex: 1}}>
      <PageBar
        title={tr('Review words')}
        trailing={
          <If when={learningState().unlocked}>
            <Button
              label={
                quiet()
                  ? tr('Leave focus mode (F)')
                  : tr('Focus mode: no numbers (F)')
              }
              icon="filmStrip"
              iconOnly
              variant="bar"
              active={quiet()}
              onPress={toggleQuiet}
            />
          </If>
        }
      />
      <If
        when={learningState().unlocked}
        else={column(<Locked main={main} />, true)}
      >
        <If
          when={current()}
          else={column(<Done done={done()} main={main} />, true)}
        >
          {card => (
            <Reveal fill>
              <View style={{flex: 1}} {...swipe.panHandlers}>
                <If
                  when={card().video}
                  else={column(<PlainReview {...session(card)} />, false)}
                >
                  <ReviewScene
                    {...session(card)}
                    autoplay={autoplay()}
                    onAutoplay={useAutoplay}
                    onExplain={explain}
                    onAnki={touchFirst || tv() ? undefined : anki}
                  />
                </If>
              </View>
            </Reveal>
          )}
        </If>
      </If>
    </View>
  );
}
