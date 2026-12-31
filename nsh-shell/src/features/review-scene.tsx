// 专注复习 of a word heard in a video (lib/ui/learning/review_page.dart
// `_SceneStage`): the frame it was seen in fills the page, with the card on
// dark glass over it and its line under that as the subtitle it was; on a
// phone the frame stands above the card.
import {
  type JSX,
  Image,
  resource,
  Scroll,
  signal,
  Text,
  View,
  windowSize,
} from 'nsh';
import {type BookCard, ReviewText, Reviews, WordMedia} from 'lumtub-native';
import {wordFace} from '../app/appearance';
import {isPhone, textGrowth, touchFirst} from '../app/form';
import {clockOf} from '../app/clock';
import {tr} from '../app/l10n';
import {watchMoment} from '../app/learning-study';
import {tv} from '../app/tv';
import {
  smoothWheel,
  Button,
  type Ground,
  Icon,
  KeyCap,
  Meter,
  onGlass,
  onPage,
  Pressable,
  shadowRoom,
  space,
  StateChip,
  Thumbnail,
  tint,
  type,
} from '../ui';
import {PictureWarmth} from '../ui/PictureWarmth';
import {LineSound} from './line-sound';
import {GradeButtons} from './review-grades';
import {CardLine} from './saved-word';

/** A window narrower than this has the frame above the card. */
const STACKED_BELOW = 700;
/** The widest the card gets, and on a TV. */
const CARD = {width: 660, tv: 760};
/** The sizes of the word: asked, on a TV, and with its answer. */
const WORD = {asked: 36, tv: 48, answered: 24};
/** The size of the line over the frame: on a phone, on a TV, and a share of
 * the window between two sizes elsewhere. */
const LINE = {phone: 16, tv: 28, share: 52, least: 18, most: 28};

/** The switch in a label, and the room round its knob. */
const KNOB = {width: 26, height: 16, edge: 3};

/** What a review's card shows, and what its controls do. */
export interface SceneProps {
  card: BookCard;
  shown: boolean;
  /** Graded so far, the cards of this session, and those left. */
  done: number;
  total: number;
  left: number;
  /** Focus mode: no numbers. */
  quiet: boolean;
  autoplay: boolean;
  onAutoplay: (on: boolean) => void;
  onShow: () => void;
  onGrade: (grade: number) => void;
  onHear: () => void;
  onExplain: () => void;
  /** Sends the word to Anki; none where Anki cannot be reached. */
  onAnki?: () => void;
  /** Gives the caller the focus of the main button on a TV. */
  main: (focus: () => void) => void;
}

const sounded = (card: BookCard) => WordMedia.sounded(card.key);

/** The frame the word was seen in, else its video's picture. */
function Frame(props: {card: BookCard; large?: boolean}) {
  const frame = resource(
    () => props.card.key,
    key => WordMedia.frame(key),
  );
  return (
    <If
      when={frame()}
      else={
        <If when={frame() === ''}>
          <Thumbnail
            large={props.large}
            video={{
              id: props.card.video,
              thumbnail: `https://i.ytimg.com/vi/${props.card.video}/mqdefault.jpg`,
            }}
          />
        </If>
      }
    >
      {picture => (
        <>
          <Image
            src={picture()}
            accessible={false}
            style={{width: '100%', height: '100%', objectFit: 'cover'}}
          />
          <PictureWarmth />
        </>
      )}
    </If>
  );
}

/** The frame with [shade] over it, filling its place. */
function Backdrop(props: {card: BookCard; shade: string}) {
  const over = {
    position: 'absolute',
    left: 0,
    top: 0,
    right: 0,
    bottom: 0,
  } as const;
  return (
    <>
      <View accessible={false} style={{...over, overflow: 'hidden'}}>
        <Frame card={props.card} large />
      </View>
      <View
        accessible={false}
        style={{...over, backgroundImage: props.shade, pointerEvents: 'none'}}
      />
    </>
  );
}

/** The line as its subtitle, as the front asks it: with the word lit, a gap
 * for it, or only a sound; its translation under it once shown (`_line`). */
function SceneLine(props: {card: BookCard; shown: boolean; size: number}) {
  const ask = () => (props.shown ? 'meaning' : ReviewText.ask(props.card));
  const words = () => ({
    color: tint('on-video'),
    fontSize: props.size,
    lineHeight: props.size * 1.4,
    fontWeight: '600' as const,
    textAlign: 'center' as const,
    textShadow: `0 1px 4px ${tint('shadow')}`,
    ...shadowRoom(5),
  });
  return (
    <View style={{alignItems: 'center', gap: 2}}>
      <If
        when={ask() !== 'listen'}
        else={
          <Icon name="speakerHigh" size={props.size * 1.4} tone="on-video" />
        }
      >
        <CardLine
          card={props.card}
          color={onGlass.learning}
          gap={ask() === 'cloze'}
          underline
          style={words()}
        />
      </If>
      <If when={props.shown && props.card.translation}>
        <Text
          style={{
            ...words(),
            color: tint('on-video', 0.92),
            fontSize: props.size * 0.68,
            lineHeight: props.size * 0.95,
            fontWeight: '400',
          }}
        >
          {props.card.translation}
        </Text>
      </If>
    </View>
  );
}

/** The switch in a label, small: the label itself is what is pressed. */
function Knob(props: {on: boolean; ground: Ground}) {
  return (
    <View
      accessible={false}
      style={{
        width: KNOB.width,
        height: KNOB.height,
        padding: KNOB.edge,
        borderRadius: KNOB.height / 2,
        alignItems: props.on ? 'flex-end' : 'flex-start',
        backgroundColor: props.on ? props.ground.own : props.ground.wash(0.24),
      }}
    >
      <View
        style={{
          aspectRatio: 1,
          height: '100%',
          borderRadius: KNOB.height / 2,
          backgroundColor: tint('on-video'),
        }}
      />
    </View>
  );
}

/** A small rounded label over the card's top (`_pill`). */
function Pill(props: {
  label: string;
  ground: Ground;
  role?: 'switch' | 'button';
  checked?: boolean;
  onPress: () => void;
  children: JSX.Element;
}) {
  return (
    <Pressable
      look="plain"
      role={props.role}
      accessibilityLabel={props.label}
      accessibilityState={
        props.role === 'switch' ? {checked: props.checked} : undefined
      }
      onPress={props.onPress}
      style={{
        minHeight: 26,
        flexDirection: 'row',
        alignItems: 'center',
        gap: 6,
        paddingHorizontal: space.md,
        borderWidth: 1,
        borderColor: props.ground.wash(0.12),
        backgroundColor: props.ground.wash(0.06),
      }}
    >
      {props.children}
    </Pressable>
  );
}

/** Where the word is from, whether its line plays by itself, and which card
 * of the session this is (`_top`). */
function Top(props: SceneProps & {ground: Ground}) {
  const from = () =>
    tr('From: {0}', props.card.title || tr('Watch this moment'));
  const label = (text: string) => (
    <Text
      style={{
        color: props.ground.quiet,
        fontSize: type.caption,
        fontWeight: '500',
        maxWidth: 220,
        numberOfLines: 1,
      }}
    >
      {text}
    </Text>
  );
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
      <View
        style={{
          flex: 1,
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          columnGap: space.sm,
          rowGap: space.xs,
        }}
      >
        <Pill
          label={from()}
          ground={props.ground}
          onPress={() =>
            watchMoment(props.card.video, props.card.title, props.card.atMs)
          }
        >
          <Icon name="monitorPlay" size={14} color={props.ground.quiet} />
          {label(from())}
        </Pill>
        <Pill
          label={tr('Play the line by itself')}
          ground={props.ground}
          role="switch"
          checked={props.autoplay}
          onPress={() => props.onAutoplay(!props.autoplay)}
        >
          <Icon name="speakerHigh" size={14} color={props.ground.quiet} />
          {label(tr('Play the line by itself'))}
          <Knob on={props.autoplay} ground={props.ground} />
        </Pill>
      </View>
      <If when={!props.quiet}>
        <Text style={{color: props.ground.quiet, fontSize: type.body}}>
          <Text style={{color: props.ground.ink, fontWeight: '700'}}>
            {String(Math.min(props.done + 1, props.total))}
          </Text>
          {` / ${props.total}`}
        </Text>
      </If>
    </View>
  );
}

/** The word, its reading and a button to hear the line (`_head`). */
function Head(props: SceneProps & {ground: Ground; asked?: boolean}) {
  const word = () => (
    <If when={!props.card.line}>
      <Text
        class="select-text"
        style={{
          color: props.ground.ink,
          fontSize: !props.asked ? WORD.answered : tv() ? WORD.tv : WORD.asked,
          fontWeight: '800',
          textAlign: props.asked ? 'center' : undefined,
        }}
      >
        {props.card.word}
      </Text>
    </If>
  );
  return (
    <View
      style={{alignItems: props.asked ? 'center' : 'flex-start', gap: space.xs}}
    >
      <If when={props.asked}>{word()}</If>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          columnGap: space.md,
          rowGap: space.xs,
        }}
      >
        <If when={!props.asked}>{word()}</If>
        <If when={props.card.reading}>
          <Text style={{color: props.ground.quiet, fontSize: type.title}}>
            {props.card.reading}
          </Text>
        </If>
        <If when={sounded(props.card)}>
          <Hear {...props} />
        </If>
        <If when={!props.asked}>
          <StateChip label={tr('Being learnt')} color={props.ground.learning} />
        </If>
      </View>
    </View>
  );
}

function Hear(props: SceneProps & {ground: Ground}) {
  return (
    <Button
      label={tr('Play the line again (R)')}
      icon="speakerHigh"
      iconOnly
      iconSize={18}
      variant={props.ground.other}
      onPress={props.onHear}
    />
  );
}

/** What the front asks, by how well the word already stays (`_front`). */
function Front(props: SceneProps & {ground: Ground}) {
  const ask = () => ReviewText.ask(props.card);
  return (
    <View
      style={{
        alignItems: 'center',
        gap: space.lg,
        paddingTop: space.md,
        paddingBottom: space.lg,
      }}
    >
      <If
        when={ask() === 'meaning'}
        else={
          <If when={sounded(props.card)}>
            <Hear {...props} />
          </If>
        }
      >
        <Head {...props} asked />
      </If>
      <If when={sounded(props.card)}>
        <View style={{alignSelf: 'stretch'}}>
          <LineSound card={props.card} ground={props.ground} />
        </View>
      </If>
      <Text
        style={{
          color: props.ground.quiet,
          fontSize: tv() ? type.title : type.body,
          textAlign: 'center',
        }}
      >
        {ask() === 'meaning'
          ? tr('Think of what it means, then turn the card over')
          : ask() === 'listen'
            ? tr(
                'Listen to the line: catch the word and think of what it means',
              )
            : tr('Which word fills the gap, and what does it mean?')}
      </Text>
    </View>
  );
}

/** One labelled line of the back (`_row`). */
function Row(props: {label: string; ground: Ground; children: JSX.Element}) {
  const under = () => textGrowth() > 1.45;
  return (
    <View
      style={{
        flexDirection: under() ? 'column' : 'row',
        gap: under() ? space.xs : space.md,
        alignItems: 'flex-start',
      }}
    >
      <View
        style={{
          minWidth: 52,
          marginTop: 2,
          paddingHorizontal: space.sm,
          paddingVertical: 2,
          borderRadius: 6,
          backgroundColor: props.ground.wash(0.08),
        }}
      >
        <Text
          style={{
            color: props.ground.quiet,
            fontSize: type.small,
            lineHeight: 16,
            fontWeight: '500',
          }}
        >
          {props.label}
        </Text>
      </View>
      <View style={under() ? {width: '100%'} : {flex: 1}}>
        {props.children}
      </View>
    </View>
  );
}

/** The answer: meaning, word class, line, its sound and translation, and
 * the video it was heard in (`_back`). */
function Back(props: SceneProps & {ground: Ground}) {
  const card = () => props.card;
  const meaning = () => ReviewText.wordClass(card().line ? '' : card().meaning);
  const body = (quiet?: boolean) => ({
    color: quiet ? props.ground.quiet : props.ground.ink,
    fontSize: type.title,
    lineHeight: type.title * 1.5,
  });
  const row = (label: string, text: () => string, quiet?: boolean) => (
    <If when={text()}>
      <Row label={label} ground={props.ground}>
        <Text style={body(quiet)}>{text()}</Text>
      </Row>
    </If>
  );
  return (
    <View style={{gap: space.sm}}>
      <View style={{marginBottom: space.xs}}>
        <Head {...props} />
      </View>
      {row(tr('Meaning'), () =>
        meaning().rest || meaning().pos ? meaning().rest || card().meaning : '',
      )}
      {row(tr('Word class'), () => meaning().pos)}
      <If when={card().sentence && !card().line}>
        <Row label={tr('Line')} ground={props.ground}>
          <CardLine
            card={card()}
            color={props.ground.learning}
            style={{...body(), fontFamily: wordFace(card().language)}}
          />
        </Row>
      </If>
      <If when={sounded(card())}>
        <LineSound card={card()} ground={props.ground} record />
      </If>
      {row(tr('Translation'), () => card().translation, true)}
      {row(tr('Explanation'), () => (card().line ? card().meaning : ''))}
      <Heard card={card()} ground={props.ground} />
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          gap: space.sm,
          marginTop: space.xs,
        }}
      >
        <If when={card().sentence}>
          <Button
            label={tr('Explain this line with AI')}
            icon="sparkle"
            iconSize={16}
            variant={props.ground.other}
            onPress={props.onExplain}
          />
        </If>
        <If when={props.onAnki}>
          <Button
            label={tr('Send to Anki')}
            icon="cards"
            iconSize={16}
            variant={props.ground.other}
            onPress={() => props.onAnki?.()}
          />
        </If>
      </View>
    </View>
  );
}

/** The video the word was heard in; a press goes to the moment. */
function Heard(props: {card: BookCard; ground: Ground}) {
  const title = () => props.card.title || tr('Watch this moment');
  const at = () => tr('Heard at {0}', clockOf(props.card.atMs));
  const small = () => ({color: props.ground.quiet, fontSize: type.caption});
  return (
    <Pressable
      look="card"
      accessibilityLabel={`${title()}, ${at()}`}
      onPress={() =>
        watchMoment(props.card.video, props.card.title, props.card.atMs)
      }
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.md,
        padding: space.sm,
        marginTop: space.xs,
        borderWidth: 1,
        borderColor: props.ground.wash(0.12),
        backgroundColor: props.ground.wash(0.05),
      }}
    >
      <View
        style={{
          width: 112,
          height: 63,
          borderRadius: 6,
          overflow: 'hidden',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <View
          style={{position: 'absolute', left: 0, top: 0, right: 0, bottom: 0}}
        >
          <Frame card={props.card} />
        </View>
        <Icon name="playCircle" size={28} tone="on-video" />
      </View>
      <View style={{flex: 1, gap: 2}}>
        <Text style={small()}>{tr('Heard in the video')}</Text>
        <Text
          style={{
            color: props.ground.ink,
            fontSize: type.body,
            fontWeight: '600',
            numberOfLines: 2,
          }}
        >
          {title()}
        </Text>
        <Text style={small()}>{at()}</Text>
      </View>
    </Pressable>
  );
}

/** The card: its top, what it asks or the answer, and what comes next. */
function Card(props: SceneProps & {ground: Ground; stacked?: boolean}) {
  return (
    <View style={{gap: space.md}}>
      <Top {...props} />
      <If when={props.shown} else={<Front {...props} />}>
        <Back {...props} />
      </If>
      <If
        when={props.shown}
        else={
          <View style={{alignItems: 'center'}}>
            <ShowButton
              ground={props.ground}
              main={props.main}
              onShow={props.onShow}
            />
          </View>
        }
      >
        <View style={{marginTop: space.xs}}>
          <GradeButtons
            card={props.card}
            quiet={props.quiet}
            ground={props.ground}
            stacked={props.stacked}
            main={props.main}
            onGrade={props.onGrade}
          />
        </View>
      </If>
    </View>
  );
}

/** Turns the card over; its key is Space. */
export function ShowButton(props: {
  ground: Ground;
  main: (focus: () => void) => void;
  onShow: () => void;
}) {
  return (
    <Button
      label={tr('Show the answer')}
      icon="eye"
      variant={props.ground.main}
      height={54}
      focus={props.main}
      end={tone =>
        touchFirst || tv() ? null : <KeyCap label="Space" tone={tone} />
      }
      onPress={props.onShow}
    />
  );
}

/** How well the word is held, in plain words, how many are left, and the
 * keys (`_status`). */
function status(props: SceneProps): string {
  const [recall, stability] = Reviews.memory(props.card.key);
  const held =
    recall === undefined || stability === undefined
      ? tr('First time you review it')
      : recall < 0.8
        ? tr('It was slipping away: good it came back now')
        : stability < 21
          ? tr('Still settling in')
          : tr('Well remembered');
  return [
    ...(props.quiet ? [] : [held, tr('{0} left', props.left)]),
    ...(touchFirst || tv() ? [] : [keyHint()]),
  ].join('   ·   ');
}

/** The keys of the review. */
export const keyHint = () =>
  tr(
    'Space shows the answer · 1 2 3 4 grade · R plays the line again · F focus mode',
  );

/** A review's card over its frame. */
export function ReviewScene(props: SceneProps) {
  const stacked = () =>
    !tv() && (windowSize().width < STACKED_BELOW || isPhone());
  return (
    <If when={stacked()} else={<WideScene {...props} />}>
      <If when={!props.quiet}>
        <Meter
          value={props.total === 0 ? 0 : props.done / props.total}
          height={3}
        />
      </If>
      <View
        style={{
          aspectRatio: 16 / 9,
          justifyContent: 'flex-end',
          paddingHorizontal: space.md,
          paddingBottom: space.sm,
          backgroundColor: tint('video'),
        }}
      >
        <Backdrop
          card={props.card}
          shade={`linear-gradient(to bottom, transparent 40%, ${tint('video', 0.8)})`}
        />
        <SceneLine card={props.card} shown={props.shown} size={LINE.phone} />
      </View>
      <Scroll
        smoothWheel={smoothWheel()}
        style={{flex: 1}}
        contentStyle={{padding: space.lg, gap: space.md}}
      >
        <Card {...props} ground={onPage} stacked />
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, textAlign: 'center'}}
        >
          {status(props)}
        </Text>
      </Scroll>
    </If>
  );
}

function WideScene(props: SceneProps) {
  const height = signal(0);
  const around = () => (tv() ? space.xxl : space.xl);
  const size = () =>
    tv()
      ? LINE.tv
      : Math.min(
          LINE.most,
          Math.max(LINE.least, windowSize().width / LINE.share),
        );
  return (
    <View style={{flex: 1, backgroundColor: tint('video')}}>
      <Backdrop
        card={props.card}
        shade={`linear-gradient(to bottom, ${tint('video', 0.45)}, ${tint('video', 0.3)} 55%, ${tint('video', 0.85)})`}
      />
      <View style={{flex: 1}} onLayout={e => height.set(e.bounds.size.height)}>
        <Scroll
          smoothWheel={smoothWheel()}
          style={{flex: 1}}
          contentStyle={{
            minHeight: height(),
            alignItems: 'center',
            justifyContent: 'center',
            paddingHorizontal: around(),
            paddingTop: space.xl,
            paddingBottom: space.md,
          }}
        >
          <View
            style={{
              width: '100%',
              maxWidth: tv() ? CARD.tv : CARD.width,
              padding: around(),
              borderRadius: 16,
              borderWidth: 1,
              borderColor: tint('on-video', 0.16),
              backgroundColor: tint('glass', 0.9),
            }}
          >
            <Card {...props} ground={onGlass} />
          </View>
        </Scroll>
      </View>
      <View
        style={{
          gap: space.md,
          paddingHorizontal: space.xxl,
          paddingBottom: space.lg,
        }}
      >
        <SceneLine card={props.card} shown={props.shown} size={size()} />
        <Text
          style={{
            color: tint('on-video', 0.9),
            fontSize: type.caption,
            textAlign: 'center',
            numberOfLines: 2,
            textShadow: `0 0 3px ${tint('shadow')}`,
            ...shadowRoom(3),
          }}
        >
          {status(props)}
        </Text>
      </View>
    </View>
  );
}
