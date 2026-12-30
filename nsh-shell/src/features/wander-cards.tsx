// The cards of Wander's stage (lib/ui/wander/wander_view.dart): the
// invitation before the first pick, a postcard with its video, one still
// being picked, and a note where there is none.
import {PictureWarmth} from '../ui/PictureWarmth';
import {
  fontScale,
  Image,
  type JSX,
  resource,
  signal,
  Text,
  View,
  type ViewStyle,
} from 'nsh';
import {
  Languages,
  type VideoSummary,
  type WanderPick,
  YouTube,
} from 'lumtub-native';
import {grown, isPhone} from '../app/form';
import {felt} from '../app/haptics';
import {language, tr} from '../app/l10n';
import {contains, FAVORITES, toggle} from '../app/playlists';
import {tv, TV, tvStop} from '../app/tv';
import {withFacts} from '../app/video-facts';
import {
  Avatar,
  Button,
  type ButtonVariant,
  Delayed,
  Icon,
  type IconName,
  moving,
  Pressable,
  Skeleton,
  SkeletonBox,
  space,
  tint,
  type,
} from '../ui';
import {DurationBadge} from '../ui/DurationBadge';
import {PostcardWriter} from './wander-postcard';
import {modeLabel, modeText} from './wander-rule';

/** The narrowest card with the picture and the details side by side
 * (`_CandidateCard.sideBySide`), and their shares of it. */
const SIDE_BY_SIDE = 680;
const SHARE = {picture: 11, details: 9};
/** The narrowest first card with the emblem beside the words (`_Start`). */
const START_WIDE = 620;
/** The largest text a phone's card keeps two buttons in a row for. */
const TWO_ACROSS = 1.35;
/** The widest a note's words run. */
const NOTE_WIDTH = 520;
/** Above and under the words of the cards without a video. */
const TALL_PAD = 40;
/** The heights of the first card's button, a note's and a postcard's. */
const TALL = {start: 48, note: 44, phone: 48, plain: 42};

/** Topic names (`wanderTopicLabel`); other slugs show as written. */
const TOPICS: Record<string, string> = {
  'daily-life': 'Daily life',
  travel: 'Travel',
  nature: 'Nature',
  animals: 'Animals',
  'live-cam': 'Live cameras',
  space: 'Space',
  music: 'Music',
  jazz: 'Jazz',
  radio: 'Radio',
  literature: 'Literature',
  poetry: 'Poetry',
  audiobook: 'Audiobooks',
  science: 'Science',
  technology: 'Technology',
  mathematics: 'Mathematics',
  history: 'History',
  culture: 'Culture',
  film: 'Film',
  documentary: 'Documentary',
  animation: 'Animation',
  craft: 'Crafts',
  archive: 'Archives',
  'old-internet': 'Old internet',
  curiosity: 'Curiosities',
  none: 'No topic',
};

export const topicLabel = (slug: string) =>
  TOPICS[slug] ? tr(TOPICS[slug]!) : slug;

/** The names of [tags] in the interface language; as written where a
 * language has none. */
export function languageNames(tags: string[]): string[] {
  const names = Languages.names(language(), tags);
  return tags.map((tag, i) =>
    tag === 'und' ? tr('Language not known') : names[i] || tag,
  );
}

/** The user's local date, YYYY-MM-DD: the day's picks change at local midnight. */
export function today(): string {
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

/** [pick] as a list's video, to play it. */
const asVideo = (pick: WanderPick): VideoSummary => ({
  id: pick.id,
  kind: 'video',
  members: false,
  title: pick.title,
  channel: pick.channel,
  channelId: pick.channelId,
  seconds: undefined,
  views: undefined,
  live: pick.live,
  length: '',
  count: '',
  thumbnail: pick.thumbnail,
});

/** A size of the page's type: a TV's is the next step up. */
const words = (size: number, line: number, onTv: [number, number]) =>
  tv()
    ? {fontSize: onTv[0], lineHeight: onTv[1]}
    : {fontSize: size, lineHeight: line};
const BODY = () => words(type.body, 20, [type.title, 24]);
const CAPTION = () => words(type.caption, 16, [type.body, 20]);

/** A card of the stage: the raised ground, the hairline and the card's
 * corners, telling what it holds how wide it is. */
export function Card(props: {
  role?: 'alert';
  style?: ViewStyle;
  onWidth?: (width: number) => void;
  children?: JSX.Element;
}) {
  return (
    <View
      role={props.role}
      class="bg-low border border-border rounded-(--radius-lg)"
      onLayout={e => props.onWidth?.(e.bounds.size.width)}
      style={props.style}
    >
      {props.children}
    </View>
  );
}

/** What the stage's main button stands for on a TV, whichever card is on
 * it. */
const STAGE = 'wander-stage';

const cardPad = () => (tv() ? space.xl : isPhone() ? space.md : space.lg);

/** The postcard's picture: 16:9 at the width it is given, playing when
 * pressed (`_PostcardPicture`). */
function Picture(props: {pick: WanderPick; onPlay: () => void}) {
  const video = withFacts(() => asVideo(props.pick));
  return (
    <Pressable
      look="thumbnail"
      accessibilityLabel={`${tr('Play')}: ${props.pick.title}`}
      onPress={props.onPlay}
      style={{alignSelf: 'stretch'}}
    >
      <View
        testID="wander-picture"
        class="bg-raised rounded-(--radius-thumbnail)"
        style={{width: '100%', aspectRatio: 16 / 9, overflow: 'hidden'}}
      >
        <Image
          src={props.pick.thumbnail}
          accessible={false}
          style={{
            position: 'absolute',
            width: '100%',
            height: '100%',
            objectFit: 'cover',
          }}
        />
        <PictureWarmth />
        <View
          style={{
            position: 'absolute',
            top: 0,
            right: 0,
            bottom: 0,
            left: 0,
            alignItems: 'center',
            justifyContent: 'center',
            backgroundImage: `linear-gradient(to bottom, ${tint('video', 0)} 55%, ${tint('video', 0.54)})`,
          }}
        >
          <View
            class={`rounded-full bg-video/47 group-hover:bg-video/70 group-hover:scale-108 ${moving('transition-all duration-200')}`}
            style={{padding: tv() ? space.lg : space.md}}
          >
            <Icon name="playFill" size={tv() ? 40 : 32} tone="on-video" />
          </View>
        </View>
        <If when={props.pick.live}>
          <View
            class="rounded-(--radius) bg-video/80"
            style={{
              position: 'absolute',
              left: space.sm,
              top: space.sm,
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.xs,
              paddingHorizontal: space.sm,
              paddingVertical: space.xs,
            }}
          >
            <Icon name="broadcast" size={14} tone="on-video" />
            <Text
              class="text-on-video"
              style={{fontSize: type.caption, lineHeight: 16}}
            >
              {tr('Live now')}
            </Text>
          </View>
        </If>
        <If when={video().length}>
          {length => (
            <DurationBadge
              label={length()}
              right={space.sm}
              bottom={space.sm}
            />
          )}
        </If>
      </View>
    </Pressable>
  );
}

/** Who put the video there, and whether Lumtub reviewed it. */
function Reference(props: {of: WanderPick['references'][number]}) {
  return (
    <View style={{flexDirection: 'row', gap: space.sm}}>
      <View style={{paddingTop: 2}}>
        <Icon
          name={
            props.of.official
              ? 'sealCheck'
              : props.of.found
                ? 'compass'
                : 'link'
          }
          size={tv() ? 18 : 15}
          tone="muted-foreground"
        />
      </View>
      <Text class="text-muted-foreground" style={{flex: 1, ...CAPTION()}}>
        {props.of.official
          ? tr(
              'From the collection “{0}” · reviewed in Lumtub’s repository',
              props.of.sourceTitle,
            )
          : props.of.found
            ? tr('Found by Lumtub’s own search, not chosen by a person')
            : tr(
                'From “{0}” by {1} · added by you, not reviewed by Lumtub',
                props.of.sourceTitle,
                props.of.author,
              )}
      </Text>
    </View>
  );
}

/** One video and why it is here (`_CandidateCard`): the picture, then
 * beside it or under it the channel, the title, what the curator wrote and
 * where it came from, with Play and, where allowed, another. */
export function Postcard(props: {
  pick: WanderPick;
  kicker?: string;
  kickerIcon?: IconName;
  anotherLabel?: string;
  onAnother?: () => void;
  onOpen: (video: VideoSummary) => void;
}) {
  const play = () => props.onOpen(asVideo(props.pick));
  const writing = signal(false);
  const width = signal(0);
  const split = () =>
    width() >= SIDE_BY_SIDE * (tv() ? 1 : Math.max(1, fontScale()));
  const avatar = resource(
    () => props.pick.channelId,
    async id => (await YouTube.channelPictures([id]))[0]?.avatar ?? '',
  );
  const liked = () => contains(FAVORITES, props.pick.id);
  const meta = () =>
    [
      props.pick.live ? tr('Live now') : '',
      ...languageNames(props.pick.languages),
      ...props.pick.topics.slice(0, 2).map(topicLabel),
      props.pick.published.slice(0, 4),
    ]
      .filter(part => part)
      .join(' · ');
  const act = (
    label: string,
    icon: IconName,
    onPress: () => void,
    variant: ButtonVariant = 'secondary',
  ) => (
    <Button
      label={label}
      icon={icon}
      variant={variant}
      height={isPhone() ? TALL.phone : TALL.plain}
      onPress={onPress}
      {...(variant === 'primary' ? {content: true, place: STAGE} : undefined)}
    />
  );
  const playIt = () => act(tr('Play'), 'playCircle', play, 'primary');
  const another = () => (
    <If when={props.onAnother}>
      {turn => act(props.anotherLabel ?? tr('Meet another'), 'shuffle', turn())}
    </If>
  );
  const rest = () => (
    <>
      <Button
        label={liked() ? tr('In favorites') : tr('Add to favorites')}
        icon="heart"
        iconTone={liked() ? 'primary' : undefined}
        fill={liked()}
        height={isPhone() ? TALL.phone : TALL.plain}
        pad={tv() ? undefined : space.md}
        onPress={felt(() => toggle(FAVORITES, asVideo(props.pick)))}
      />
      {act(tr('Postcard'), 'paperPlaneRight', () => writing.set(true))}
    </>
  );
  const details = () => (
    <View style={split() ? {flex: SHARE.details, minWidth: 0} : {}}>
      <If when={props.kicker}>
        {kicker => (
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.xs,
              paddingBottom: space.sm,
            }}
          >
            <If when={props.kickerIcon}>
              {icon => (
                <Icon name={icon()} size={tv() ? 18 : 16} tone="primary" />
              )}
            </If>
            <Text
              class="text-primary"
              style={{
                flex: 1,
                fontSize: type.body,
                lineHeight: 20,
                fontWeight: '700',
              }}
            >
              {kicker()}
            </Text>
          </View>
        )}
      </If>
      <If when={props.pick.channel}>
        {name => (
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.sm,
              paddingBottom: space.sm,
            }}
          >
            <Avatar
              channel={{name: name(), avatar: avatar() ?? ''}}
              size={tv() ? 32 : 26}
            />
            <Text
              class="text-muted-foreground"
              style={{flex: 1, fontWeight: '600', numberOfLines: 1, ...BODY()}}
            >
              {name()}
            </Text>
          </View>
        )}
      </If>
      <Text
        role="header"
        class="text-foreground"
        style={{
          fontWeight: '700',
          ...(isPhone()
            ? {fontSize: type.titleLarge, lineHeight: 28}
            : {fontSize: 24, lineHeight: 32}),
        }}
      >
        {props.pick.title}
      </Text>
      <If when={meta()}>
        <Text
          class="text-muted-foreground"
          style={{paddingTop: space.xs, ...BODY()}}
        >
          {meta()}
        </Text>
      </If>
      <If when={props.pick.note}>
        {note => (
          <View
            class="rounded-(--radius)"
            style={{marginTop: space.lg, overflow: 'hidden'}}
          >
            <View
              class="bg-muted border-s-3 border-primary"
              style={{padding: space.md}}
            >
              <Text
                class="text-foreground"
                style={{
                  fontSize: type.title,
                  lineHeight: 24,
                  fontStyle: 'italic',
                }}
              >
                {note()}
              </Text>
            </View>
          </View>
        )}
      </If>
      <View style={{gap: space.xs, paddingTop: space.lg}}>
        <Each of={props.pick.references}>
          {reference => <Reference of={reference()} />}
        </Each>
        <If when={props.pick.more > 0}>
          <Text
            class="text-muted-foreground"
            style={{paddingTop: space.xs, ...CAPTION()}}
          >
            {tr('{0} more collections chose it too', props.pick.more)}
          </Text>
        </If>
      </View>
      <View style={{gap: space.sm, paddingTop: space.xl + space.xs}}>
        <If
          when={isPhone() && fontScale() <= TWO_ACROSS}
          else={
            <View
              style={{
                flexDirection: 'row',
                flexWrap: 'wrap',
                gap: tv() ? space.md : space.sm,
              }}
            >
              {playIt()}
              {another()}
              {rest()}
            </View>
          }
        >
          <View style={{flexDirection: 'row', gap: space.sm}}>
            <View style={{flex: 1}}>{playIt()}</View>
            <If when={props.onAnother}>
              <View style={{flex: 1}}>{another()}</View>
            </If>
          </View>
          <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
            {rest()}
          </View>
        </If>
      </View>
    </View>
  );
  return (
    <Card
      onWidth={width.set}
      style={{
        padding: cardPad(),
        flexDirection: split() ? 'row' : 'column',
        alignItems: split() ? 'flex-start' : 'stretch',
        gap: split() ? (tv() ? space.xxl : space.xl) : cardPad(),
      }}
    >
      <View style={split() ? {flex: SHARE.picture, minWidth: 0} : {}}>
        <Picture pick={props.pick} onPlay={play} />
      </View>
      {details()}
      <If when={writing()}>
        <PostcardWriter video={props.pick} onClose={() => writing.set(false)} />
      </If>
    </Card>
  );
}

/** A postcard still being picked: its shape, once that takes a moment. */
export function PickingCard() {
  const width = signal(0);
  const split = () => width() >= SIDE_BY_SIDE;
  // A TV's remote waits on it for the card that comes.
  const stop = tv() ? tvStop({content: true, key: STAGE}) : null;
  return (
    <View
      {...stop?.props}
      focusable={!!stop}
      accessibilityLabel={stop ? tr('Loading…') : undefined}
      class={`rounded-(--radius-lg) ${stop?.focused() ? 'ring-3 ring-ring' : ''}`}
      style={{minHeight: 1}}
    >
      <Delayed>
        <Card onWidth={width.set} style={{padding: cardPad()}}>
          <Skeleton>
            <View
              style={{
                flexDirection: split() ? 'row' : 'column',
                gap: split() ? space.xl : cardPad(),
              }}
            >
              <View
                class="bg-raised rounded-(--radius-thumbnail)"
                style={{
                  aspectRatio: 16 / 9,
                  ...(split() ? {flex: SHARE.picture} : {width: '100%'}),
                }}
              />
              <View
                style={{
                  gap: space.md,
                  ...(split() ? {flex: SHARE.details} : {}),
                }}
              >
                <SkeletonBox width="40%" height={16} />
                <SkeletonBox width="90%" height={24} />
                <SkeletonBox width="60%" height={14} />
              </View>
            </View>
          </Skeleton>
        </Card>
      </Delayed>
    </View>
  );
}

/** A note in place of a postcard, with what can be done next
 * (`_NoteCard`). */
export function Note(props: {
  icon: IconName;
  title: string;
  body?: string;
  action?: string;
  onAction?: () => void;
}) {
  const round = () => (tv() ? 72 : 56);
  return (
    <Card
      role="alert"
      style={{
        alignItems: 'center',
        paddingHorizontal: space.xl,
        paddingVertical: TALL_PAD,
      }}
    >
      <View
        class="bg-secondary rounded-full"
        style={{
          width: round(),
          height: round(),
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Icon name={props.icon} size={tv() ? 34 : 28} tone="muted-foreground" />
      </View>
      <Text
        role="header"
        class="text-foreground"
        style={{
          maxWidth: NOTE_WIDTH,
          paddingTop: space.lg,
          textAlign: 'center',
          fontWeight: '600',
          ...words(type.titleLarge, 28, [24, 32]),
        }}
      >
        {props.title}
      </Text>
      <If when={props.body}>
        {body => (
          <Text
            class="text-muted-foreground"
            style={{
              maxWidth: NOTE_WIDTH,
              paddingTop: space.sm,
              textAlign: 'center',
              ...BODY(),
            }}
          >
            {body()}
          </Text>
        )}
      </If>
      <If when={props.action}>
        {action => (
          <View style={{paddingTop: space.xl}}>
            <Button
              label={action()}
              height={TALL.note}
              pad={space.xl}
              content
              place={STAGE}
              onPress={() => props.onAction?.()}
            />
          </View>
        )}
      </If>
    </Card>
  );
}

/** The way's icon in two rings. */
function Emblem(props: {icon: IconName}) {
  const [outer, inner, icon] = tv() ? [132, 88, 42] : [108, 72, 34];
  const ring = (size: number) => ({
    width: size,
    height: size,
    alignItems: 'center' as const,
    justifyContent: 'center' as const,
  });
  return (
    <View
      class="bg-primary/10 border border-border rounded-full"
      style={ring(outer!)}
    >
      <View
        class="bg-background border border-border rounded-full"
        style={ring(inner!)}
      >
        <Icon name={props.icon} size={icon!} tone="primary" />
      </View>
    </View>
  );
}

/** Before the first pick (`_Start`): the way's emblem, the invitation and
 * one button; nothing is fetched until it is pressed. */
export function Start(props: {
  icon: IconName;
  label: string;
  radio: boolean;
  mode: string;
  onStart: () => void;
  onPickMode: () => void;
}) {
  const width = signal(0);
  const wide = () => width() >= grown(START_WIDE);
  const start = () => (
    <Button
      label={props.radio ? tr('Switch on the radio') : tr('Take me somewhere')}
      icon={props.radio ? 'radio' : 'compass'}
      variant="primary"
      height={TALL.start}
      pad={space.xl}
      content
      place={STAGE}
      onPress={props.onStart}
    />
  );
  const rule = () => (
    <Button
      label={modeLabel(props.mode)}
      icon="shuffle"
      iconSize={16}
      variant="ghost"
      muted
      onPress={props.onPickMode}
    />
  );
  const invitation = () =>
    tr(
      'There are still many good things in the world, waiting to meet you by chance.',
    );
  return (
    <Card onWidth={width.set}>
      <If
        when={wide()}
        else={
          <View
            style={{
              alignItems: 'center',
              paddingHorizontal: isPhone() ? space.lg : space.xl,
              paddingVertical: space.xxl,
            }}
          >
            <Emblem icon={props.icon} />
            <Text
              class="text-foreground"
              style={{
                paddingTop: space.lg,
                paddingBottom: space.xl,
                textAlign: 'center',
                fontSize: type.titleLarge,
                lineHeight: 28,
                fontWeight: '600',
              }}
            >
              {invitation()}
            </Text>
            <View style={isPhone() ? {alignSelf: 'stretch'} : {}}>
              {start()}
            </View>
            <View style={{paddingTop: space.sm}}>{rule()}</View>
          </View>
        }
      >
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: tv() ? TALL_PAD : space.xxl,
            paddingHorizontal: tv() ? TALL_PAD : space.xxl,
            paddingVertical: tv() ? TV.safeY : TALL_PAD,
          }}
        >
          <View style={{alignItems: 'center', gap: space.md}}>
            <Emblem icon={props.icon} />
            <Text
              class="text-muted-foreground"
              style={{
                fontSize: type.caption,
                lineHeight: 16,
                fontWeight: '600',
              }}
            >
              {props.label}
            </Text>
          </View>
          <View style={{flex: 1, alignItems: 'flex-start'}}>
            <Text
              class="text-foreground"
              style={{fontSize: 24, lineHeight: 32, fontWeight: '600'}}
            >
              {invitation()}
            </Text>
            <Text
              class="text-muted-foreground"
              style={{paddingTop: space.md, ...BODY()}}
            >
              {modeText(props.mode)}
            </Text>
            <View
              style={{
                flexDirection: 'row',
                flexWrap: 'wrap',
                alignItems: 'center',
                columnGap: space.md,
                rowGap: space.sm,
                paddingTop: tv() ? space.xxl : space.xl,
              }}
            >
              {start()}
              {rule()}
            </View>
          </View>
        </View>
      </If>
    </Card>
  );
}
