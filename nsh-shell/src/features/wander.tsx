import {
  cleanup,
  Image,
  type JSX,
  openUrl,
  resource,
  Scroll,
  signal,
  Text,
  View,
  windowSize,
} from 'nsh';
import {
  Languages,
  Wander,
  type VideoSummary,
  type WanderPick,
} from 'lumtub-native';
import {scrollKeys} from '../app/page-scroll';
import {language, tr} from '../app/l10n';
import {contains, FAVORITES, toggle} from '../app/playlists';
import {CollectionsPage, PoolPage} from './wander-collections';
import {PostcardOpener, PostcardWriter} from './wander-postcard';
import {modeLabel, modeText, RulePanel} from './wander-rule';
import {
  Button,
  Icon,
  type IconName,
  moving,
  Picker,
  Pressable,
  space,
  Spinner,
  type,
} from '../ui';
import {isPhone} from '../app/form';
import {tv} from '../app/tv';
import {Avatar} from '../ui/Avatar';
import {tint} from '../ui/colors';
import {felt} from '../app/haptics';

/** The stage's width from which the ways stand in a rail beside it, in
 * points (`useSideRail`); under it they are a strip over it. */
const SIDE_RAIL_FROM = 900;

/** The ways to set out (lib/wander/wander_models.dart `WanderWay`). */
type Way =
  | 'surprise'
  | 'daily'
  | 'time_capsule'
  | 'window'
  | 'radio'
  | 'cinema'
  | 'bottles';

const WAYS: {way: Way; label: string; icon: IconName; description: string}[] = [
  {
    way: 'surprise',
    label: 'Surprise',
    icon: 'compass',
    description: 'One video from the collections, then you can stop.',
  },
  {
    way: 'daily',
    label: 'Today',
    icon: 'sunHorizon',
    description:
      'A poem, a piece of music and something worth knowing. The same for everyone today.',
  },
  {
    way: 'time_capsule',
    label: 'Time capsule',
    icon: 'hourglassMedium',
    description: 'Videos published more than ten years ago.',
  },
  {
    way: 'window',
    label: 'Window on the world',
    icon: 'globe',
    description: 'A camera somewhere in the world, live right now.',
  },
  {
    way: 'radio',
    label: 'World radio',
    icon: 'radio',
    description:
      'Music, readings and radio from around the world. Turn the dial for another.',
  },
  {
    way: 'cinema',
    label: 'Sunday cinema',
    icon: 'filmSlate',
    description: 'One film a week, the same for everyone.',
  },
  {
    way: 'bottles',
    label: 'Drift bottles',
    icon: 'scroll',
    description:
      'Videos strangers sent in with a few words, reviewed before they were added.',
  },
];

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

/** The user's local date, YYYY-MM-DD: the day's picks change at local midnight. */
export function today(): string {
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

/** [pick] as a list's video, to play it. */
/** Where a drift bottle is sent in: a GitHub issue, added after a review. */
const BOTTLE_FORM =
  'https://github.com/0x696c757a696f/lumtub/issues/new?template=wander_bottle.yml';

function asVideo(pick: WanderPick): VideoSummary {
  return {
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
  };
}

type State =
  | {name: 'idle'}
  | {name: 'loading'}
  | {name: 'ready'; pick: WanderPick}
  | {name: 'exhausted'}
  | {name: 'empty'}
  | {name: 'failed'};

/** The widest the page's content grows (`WanderView.maxWidth`). */
const PAGE_MAX = 1160;
/** The narrowest card with the picture and the details side by side
 * (`_CandidateCard.sideBySide`). */
const SIDE_BY_SIDE = 680;
/** The narrowest first card with the emblem beside the words (`_Start`). */
const START_WIDE = 620;

/** A card of the stage: the raised ground, the hairline and the card's
 * corners, telling what it holds how wide it is. */
function Card(props: {
  role?: 'alert';
  style?: Record<string, unknown>;
  onWidth?: (width: number) => void;
  children?: JSX.Element;
}) {
  return (
    <View
      role={props.role}
      class="bg-card border border-border rounded-(--radius-lg)"
      onLayout={e => props.onWidth?.(e.bounds.size.width)}
      style={props.style}
    >
      {props.children}
    </View>
  );
}

/** The postcard's picture: 16:9 at the width it is given, playing when
 * pressed (`_PostcardPicture`). */
function Picture(props: {pick: WanderPick; onPlay: () => void}) {
  return (
    <Pressable
      look="thumbnail"
      accessibilityLabel={`${tr('Play')}: ${props.pick.title}`}
      onPress={props.onPlay}
      style={{alignSelf: 'stretch'}}
    >
      <View
        testID="wander-picture"
        class="bg-muted rounded-(--radius-thumbnail)"
        style={{width: '100%', aspectRatio: 16 / 9, overflow: 'hidden'}}
      >
        <Image
          src={props.pick.thumbnail}
          accessible={false}
          class={`group-hover:scale-105 ${moving('transition-transform duration-200')}`}
          style={{
            position: 'absolute',
            width: '100%',
            height: '100%',
            objectFit: 'cover',
          }}
        />
        <View
          style={{
            position: 'absolute',
            top: 0,
            right: 0,
            bottom: 0,
            left: 0,
            alignItems: 'center',
            justifyContent: 'center',
            backgroundImage: `linear-gradient(to bottom, transparent 55%, ${tint('video', 0.54)})`,
          }}
        >
          <View
            class="rounded-full"
            style={{
              padding: tv() ? space.lg : space.md,
              backgroundColor: tint('video', 0.47),
            }}
          >
            <Icon name="playFill" size={tv() ? 40 : 32} tone="on-video" />
          </View>
        </View>
        <If when={props.pick.live}>
          <View
            class="rounded-(--radius)"
            style={{
              position: 'absolute',
              left: space.sm,
              top: space.sm,
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.xs,
              paddingHorizontal: space.sm,
              paddingVertical: space.xs,
              backgroundColor: tint('video', 0.8),
            }}
          >
            <Icon name="broadcast" size={14} tone="on-video" />
            <Text class="text-on-video" style={{fontSize: type.small}}>
              {tr('Live now')}
            </Text>
          </View>
        </If>
      </View>
    </Pressable>
  );
}

/** A postcard (lib/ui/wander/wander_view.dart `_CandidateCard`): the
 * picture, then beside it or under it the channel, the title, what the
 * curator wrote and where it came from, with Play and, where allowed,
 * another. */
function Postcard(props: {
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
  const split = () => width() >= SIDE_BY_SIDE;
  const meta = () => {
    const names = Languages.names(language(), props.pick.languages);
    return [
      props.pick.live ? tr('Live now') : '',
      ...props.pick.languages.map((tag, i) => names[i] || tag),
      ...props.pick.topics.slice(0, 2).map(topicLabel),
      props.pick.published.slice(0, 4),
    ]
      .filter(part => part)
      .join(' · ');
  };
  const action = () => (
    <Button
      label={tr('Play')}
      icon="playCircle"
      variant="primary"
      onPress={play}
    />
  );
  const another = () => (
    <If when={props.onAnother}>
      <Button
        label={props.anotherLabel ?? tr('Meet another')}
        icon="shuffle"
        onPress={() => props.onAnother?.()}
      />
    </If>
  );
  const rest = () => (
    <>
      <Button
        label={
          contains(FAVORITES, props.pick.id)
            ? tr('In favorites')
            : tr('Add to favorites')
        }
        icon="heart"
        fill={contains(FAVORITES, props.pick.id)}
        onPress={felt(() => toggle(FAVORITES, asVideo(props.pick)))}
      />
      <Button
        label={tr('Postcard')}
        icon="paperPlaneRight"
        onPress={() => writing.set(true)}
      />
    </>
  );
  const details = () => (
    <View style={split() ? {flex: 9, minWidth: 0} : {}}>
      <If when={props.kicker}>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
            paddingBottom: space.sm,
          }}
        >
          <If when={props.kickerIcon}>
            {icon => <Icon name={icon()} size={16} tone="primary" />}
          </If>
          <Text
            class="text-primary"
            style={{flex: 1, fontSize: type.body, fontWeight: '700'}}
          >
            {props.kicker}
          </Text>
        </View>
      </If>
      <If when={props.pick.channel}>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.sm,
            paddingBottom: space.sm,
          }}
        >
          <Avatar
            channel={{name: props.pick.channel, avatar: ''}}
            size={tv() ? 32 : 26}
          />
          <Text
            class="text-muted-foreground"
            style={{
              flex: 1,
              fontSize: type.body,
              fontWeight: '600',
              numberOfLines: 1,
            }}
          >
            {props.pick.channel}
          </Text>
        </View>
      </If>
      <Text
        role="header"
        class="text-foreground font-display"
        style={{
          fontSize: isPhone() ? type.titleLarge : type.heading,
          fontWeight: '700',
        }}
      >
        {props.pick.title}
      </Text>
      <If when={meta()}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, paddingTop: space.xs}}
        >
          {meta()}
        </Text>
      </If>
      <If when={props.pick.note}>
        <View
          class="bg-muted border-s-3 border-primary rounded-(--radius)"
          style={{
            marginTop: space.lg,
            paddingHorizontal: space.md,
            paddingVertical: space.md,
          }}
        >
          <Text
            class="text-foreground"
            style={{fontSize: type.title, fontStyle: 'italic'}}
          >
            {props.pick.note}
          </Text>
        </View>
      </If>
      <View style={{gap: space.xs, paddingTop: space.lg}}>
        <Each of={props.pick.references}>
          {reference => (
            <View style={{flexDirection: 'row', gap: space.sm}}>
              <View style={{paddingTop: 2}}>
                <Icon
                  name={
                    reference().official
                      ? 'sealCheck'
                      : reference().found
                        ? 'compass'
                        : 'link'
                  }
                  size={15}
                  tone="muted-foreground"
                />
              </View>
              <Text
                class="text-muted-foreground"
                style={{flex: 1, fontSize: type.caption}}
              >
                {reference().official
                  ? tr(
                      'From the collection “{0}” · reviewed in Lumtub’s repository',
                      reference().sourceTitle,
                    )
                  : reference().found
                    ? tr('Found by Lumtub’s own search, not chosen by a person')
                    : tr(
                        'From “{0}” by {1} · added by you, not reviewed by Lumtub',
                        reference().sourceTitle,
                        reference().author,
                      )}
              </Text>
            </View>
          )}
        </Each>
        <If when={props.pick.more > 0}>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr('{0} more collections chose it too', props.pick.more)}
          </Text>
        </If>
      </View>
      <View style={{gap: space.sm, paddingTop: space.xl}}>
        <If
          when={isPhone()}
          else={
            <View
              style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}
            >
              {action()}
              {another()}
              {rest()}
            </View>
          }
        >
          <View style={{flexDirection: 'row', gap: space.sm}}>
            <View style={{flex: 1}}>{action()}</View>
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
        alignSelf: 'stretch',
        padding: tv() ? space.xl : isPhone() ? space.md : space.lg,
        flexDirection: split() ? 'row' : 'column',
        alignItems: split() ? 'flex-start' : 'stretch',
        gap: split() ? space.xl : isPhone() ? space.md : space.lg,
      }}
    >
      <View style={split() ? {flex: 11, minWidth: 0} : {}}>
        <Picture pick={props.pick} onPlay={play} />
      </View>
      {details()}
      <If when={writing()}>
        <PostcardWriter video={props.pick} onClose={() => writing.set(false)} />
      </If>
    </Card>
  );
}

/** A note in place of a postcard, with what can be done next
 * (`_NoteCard`). */
function Note(props: {
  icon: IconName;
  title: string;
  body: string;
  action?: string;
  onAction?: () => void;
}) {
  return (
    <Card
      role="alert"
      style={{
        alignSelf: 'stretch',
        alignItems: 'center',
        paddingHorizontal: space.xl,
        paddingVertical: 40,
      }}
    >
      <View
        class="bg-muted rounded-full"
        style={{
          width: tv() ? 72 : 56,
          height: tv() ? 72 : 56,
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Icon name={props.icon} size={tv() ? 34 : 28} tone="muted-foreground" />
      </View>
      <Text
        class="text-foreground"
        style={{
          maxWidth: 520,
          paddingTop: space.lg,
          textAlign: 'center',
          fontSize: type.titleLarge,
          fontWeight: '600',
        }}
      >
        {props.title}
      </Text>
      <If when={props.body}>
        <Text
          class="text-muted-foreground"
          style={{
            maxWidth: 520,
            paddingTop: space.sm,
            textAlign: 'center',
            fontSize: type.body,
          }}
        >
          {props.body}
        </Text>
      </If>
      <If when={props.action}>
        <View style={{paddingTop: space.xl}}>
          <Button label={props.action!} onPress={() => props.onAction?.()} />
        </View>
      </If>
    </Card>
  );
}

/** Before the first pick (`_Start`): the way's emblem, the invitation and
 * one button; nothing is fetched until it is pressed. */
function Start(props: {
  icon: IconName;
  label: string;
  radio: boolean;
  mode: string;
  onStart: () => void;
  onPickMode: () => void;
}) {
  const width = signal(0);
  const wide = () => width() >= START_WIDE;
  const rule = () => (
    <Button
      label={modeLabel(props.mode)}
      icon="shuffle"
      variant="ghost"
      onPress={props.onPickMode}
    />
  );
  const start = () => (
    <Button
      label={props.radio ? tr('Switch on the radio') : tr('Take me somewhere')}
      icon={props.radio ? 'radio' : 'compass'}
      variant="primary"
      onPress={props.onStart}
    />
  );
  return (
    <Card
      onWidth={width.set}
      style={{
        alignSelf: 'stretch',
        flexDirection: wide() ? 'row' : 'column',
        alignItems: 'center',
        gap: wide() ? space.xxl : space.lg,
        paddingHorizontal: wide() ? space.xxl : isPhone() ? space.lg : space.xl,
        paddingVertical: wide() ? 40 : space.xxl,
      }}
    >
      <View style={{alignItems: 'center', gap: space.md}}>
        <View
          class="bg-primary-wash border border-border rounded-full"
          style={{
            width: tv() ? 132 : 108,
            height: tv() ? 132 : 108,
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          <View
            class="bg-background border border-border rounded-full"
            style={{
              width: tv() ? 88 : 72,
              height: tv() ? 88 : 72,
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            <Icon name={props.icon} size={tv() ? 42 : 34} tone="primary" />
          </View>
        </View>
        <If when={wide()}>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {props.label}
          </Text>
        </If>
      </View>
      <View
        style={
          wide()
            ? {flex: 1, alignItems: 'flex-start'}
            : {alignSelf: 'stretch', alignItems: 'center'}
        }
      >
        <Text
          class="text-foreground"
          style={{
            textAlign: wide() ? 'left' : 'center',
            fontSize: wide() ? type.heading : type.titleLarge,
            fontWeight: '600',
          }}
        >
          {tr(
            'There are still many good things in the world, waiting to meet you by chance.',
          )}
        </Text>
        <If
          when={wide()}
          else={
            <View
              style={{
                alignSelf: 'stretch',
                gap: space.sm,
                paddingTop: space.xl,
              }}
            >
              <View
                style={
                  isPhone() ? {alignSelf: 'stretch'} : {alignSelf: 'center'}
                }
              >
                {start()}
              </View>
              <View style={{alignSelf: 'center'}}>{rule()}</View>
            </View>
          }
        >
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, paddingTop: space.md}}
          >
            {modeText(props.mode)}
          </Text>
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              alignItems: 'center',
              gap: space.md,
              paddingTop: space.xl,
            }}
          >
            {start()}
            {rule()}
          </View>
        </If>
      </View>
    </Card>
  );
}

/** The picks of the day: a poem, some music and something worth knowing,
 * or the week's film. */
function DayPicks(props: {
  kinds: {kind: string; label: string; icon: IconName}[];
  empty: string;
  emptyIcon: IconName;
  closing?: boolean;
  onOpen: (video: VideoSummary) => void;
}) {
  const picks = resource(
    () => `${props.kinds.map(k => k.kind).join()} ${today()}`,
    async () =>
      Promise.all(props.kinds.map(k => Wander.today(k.kind, today()))),
  );
  return (
    <If when={!picks.loading()} else={<Spinner label={tr('Loading…')} />}>
      <If
        when={(picks() ?? []).some(p => p)}
        else={<Note icon={props.emptyIcon} title={props.empty} body="" />}
      >
        <View style={{gap: space.xl}}>
          <Each of={props.kinds.map((k, i) => ({...k, pick: picks()?.[i]}))}>
            {item => (
              <If when={item().pick}>
                {pick => (
                  <Postcard
                    pick={pick()}
                    kicker={item().label}
                    kickerIcon={item().icon}
                    onOpen={props.onOpen}
                  />
                )}
              </If>
            )}
          </Each>
          <If when={props.closing}>
            <Text
              class="text-muted-foreground"
              style={{
                textAlign: 'center',
                fontSize: type.title,
                paddingTop: space.sm,
              }}
            >
              {tr('That is all for today. There will be more tomorrow.')}
            </Text>
          </If>
        </View>
      </If>
    </If>
  );
}

/** Wander (lib/ui/wander/wander_view.dart): one video at a time from the
 * collections people made, by a way chosen at the top. */
export function WanderView(props: {
  header: JSX.Element;
  onOpen: (video: VideoSummary) => void;
}) {
  const collections = resource(
    () => 'wander',
    () => Wander.open(),
  );
  void Wander.follow();
  /** The page over this one: the collections, or the pool and rules. */
  const inner = signal<'' | 'collections' | 'pool'>('');
  const way = signal<Way>('surprise');
  const topic = signal('');
  const lang = signal('');
  const source = signal('');
  const state = signal<State>({name: 'idle'});
  /** What is asked over the page: how picks are made, or a postcard's link. */
  const asking = signal<'' | 'rule' | 'postcard'>('');
  const revision = signal(0);
  const rule = resource(
    () => `rule ${revision()}`,
    () => Wander.rule(),
  );
  const mode = () => rule()?.mode ?? 'diverse';
  /** The session open, 0 for none. */
  let session = 0;
  /** Whether "Meet another" was used: a wander shows one video, then one
   * more at most, so it can end (World radio's dial turns freely). */
  const changed = signal(false);

  const close = () => {
    if (session) Wander.close(session);
    session = 0;
  };
  cleanup(close);

  const draw = () => {
    const pick = Wander.next(session);
    state.set(
      pick.kind === 'candidate' ? {name: 'ready', pick} : {name: 'exhausted'},
    );
  };
  const start = async () => {
    close();
    changed.set(false);
    state.set({name: 'loading'});
    void Wander.follow();
    const fixedSource =
      way() === 'window' || way() === 'radio' || way() === 'bottles';
    const begun = await Wander.begin(
      way(),
      topic(),
      lang(),
      fixedSource ? '' : source(),
      today(),
    );
    if (begun.error) {
      state.set({name: 'failed'});
      return;
    }
    if (begun.videos === 0) {
      state.set({name: 'empty'});
      return;
    }
    session = begun.session;
    draw();
  };
  const another = () => {
    changed.set(true);
    draw();
  };
  const pickWay = (next: Way) => {
    close();
    way.set(next);
    state.set({name: 'idle'});
  };
  const narrow = (set: (value: string) => void) => (value: string) => {
    set(value === '*' ? '' : value);
    close();
    state.set({name: 'idle'});
  };
  const current = () => WAYS.find(w => w.way === way())!;
  const showsFilters = () => way() !== 'daily' && way() !== 'cinema';
  const fixedSource = () =>
    way() === 'window' || way() === 'radio' || way() === 'bottles';
  const languageItems = () => {
    const tags = collections()?.languages ?? [];
    const names = Languages.names(language(), tags);
    return [
      {value: '*', title: tr('All languages')},
      ...tags.map((tag, i) => ({value: tag, title: names[i] || tag})),
      ...(tags.includes('und')
        ? []
        : [{value: 'und', title: tr('Language not known')}]),
    ];
  };

  const encounter = () => {
    const now = state();
    switch (now.name) {
      case 'idle':
        return (
          <Start
            icon={current().icon}
            label={tr(current().label)}
            radio={way() === 'radio'}
            mode={mode()}
            onStart={() => void start()}
            onPickMode={() => asking.set('rule')}
          />
        );
      case 'loading':
        return <Spinner label={tr('Loading…')} />;
      case 'ready':
        return (
          <Postcard
            pick={now.pick}
            onOpen={props.onOpen}
            anotherLabel={
              way() === 'radio' ? tr('Turn the dial') : tr('Meet another')
            }
            onAnother={way() === 'radio' || !changed() ? another : undefined}
          />
        );
      case 'exhausted':
        return (
          <Note
            icon="checkCircle"
            title={tr('You have met every video here once')}
            body={tr(
              'That was the whole pool for these choices. You can start again, or leave it here.',
            )}
            action={tr('Start again')}
            onAction={() => void start()}
          />
        );
      case 'empty': {
        const filtered = topic() || lang() || source();
        return (
          <Note
            icon="compass"
            title={tr('Nothing matches these choices')}
            body={
              way() === 'bottles'
                ? tr(
                    'No drift bottles yet. Anyone can send one in on GitHub; it is added after a review.',
                  )
                : tr(
                    'Nothing is loosened behind your back: change a filter, or add a collection.',
                  )
            }
            action={
              way() === 'bottles'
                ? tr('Send a bottle')
                : filtered
                  ? tr('Reset')
                  : undefined
            }
            onAction={() => {
              if (way() === 'bottles') {
                void openUrl(BOTTLE_FORM);
                return;
              }
              topic.set('');
              lang.set('');
              source.set('');
              state.set({name: 'idle'});
            }}
          />
        );
      }
      case 'failed':
        return (
          <Note
            icon="warningCircle"
            title={tr('Could not pick a video')}
            body=""
            action={tr('Try again')}
            onAction={() => void start()}
          />
        );
    }
  };

  /** The links under the ways: collections, pool and rules, postcards. */
  const links = () => (
    <>
      <Button
        label={tr('Manage my collections')}
        icon="stack"
        variant="ghost"
        onPress={() => inner.set('collections')}
      />
      <Button
        label={tr('Pool and rules')}
        icon="chartBar"
        variant="ghost"
        onPress={() => inner.set('pool')}
      />
      <Button
        label={tr('Open a postcard')}
        icon="paperPlaneRight"
        variant="ghost"
        onPress={() => asking.set('postcard')}
      />
    </>
  );

  const footer = () => (
    <Text
      class="text-muted-foreground"
      style={{fontSize: type.caption, paddingTop: space.md}}
    >
      {tr('No trending · No rankings · No endless scrolling')}
    </Text>
  );

  /** The stage: the way's name (in the rail layout), its filters and the
   * encounter. */
  const stage = (heading: boolean) => (
    <View
      style={heading ? {flex: 1, minWidth: 0, gap: space.lg} : {gap: space.lg}}
    >
      <View style={{gap: space.xs}}>
        <If when={heading}>
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.sm,
            }}
          >
            <Icon name={current().icon} size={22} tone="primary" />
            <Text
              role="header"
              class="text-foreground font-display"
              style={{fontSize: type.heading, fontWeight: '700'}}
            >
              {tr(current().label)}
            </Text>
          </View>
        </If>
        <Text class="text-muted-foreground" style={{fontSize: type.body}}>
          {tr(current().description)}
        </Text>
      </View>
      <If when={showsFilters()}>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            gap: space.sm,
          }}
        >
          <Picker
            label={tr('Topic')}
            searchLabel={tr('Topic')}
            icon="bookmarkSimple"
            items={[
              {value: '*', title: tr('All topics')},
              ...(collections()?.topics ?? []).map(t => ({
                value: t,
                title: topicLabel(t),
              })),
            ]}
            value={topic() || '*'}
            onChange={narrow(v => topic.set(v))}
          />
          <Picker
            label={tr('Language')}
            searchLabel={tr('Language')}
            icon="translate"
            items={languageItems()}
            value={lang() || '*'}
            onChange={narrow(v => lang.set(v))}
          />
          <If when={!fixedSource()}>
            <Picker
              label={tr('Collection')}
              searchLabel={tr('Collection')}
              icon="stack"
              items={[
                {value: '*', title: tr('All collections')},
                ...(collections()?.sources ?? []).map(s => ({
                  value: s.id,
                  title: s.title,
                })),
              ]}
              value={source() || '*'}
              onChange={narrow(v => source.set(v))}
            />
          </If>
          <Button
            label={modeLabel(mode())}
            icon="shuffle"
            size="sm"
            variant="secondary"
            onPress={() => asking.set('rule')}
          />
        </View>
      </If>
      <If when={way() === 'daily'}>
        <DayPicks
          kinds={[
            {kind: 'poem', label: tr('A poem'), icon: 'bookOpen'},
            {kind: 'music', label: tr('Some music'), icon: 'musicNote'},
            {
              kind: 'curiosity',
              label: tr('Something worth knowing'),
              icon: 'lightbulb',
            },
          ]}
          empty={tr('Nothing matches these choices')}
          emptyIcon="compass"
          closing
          onOpen={props.onOpen}
        />
      </If>
      <If when={way() === 'cinema'}>
        <DayPicks
          kinds={[
            {
              kind: 'cinema',
              label: tr('This week’s film'),
              icon: 'filmSlate',
            },
          ]}
          empty={tr(
            'No film this week: the cinema collection is empty or turned off.',
          )}
          emptyIcon="filmSlate"
          onOpen={props.onOpen}
        />
      </If>
      <If when={showsFilters()}>{encounter()}</If>
    </View>
  );

  /** The width the page has, 0 until it is laid out. */
  const room = signal(0);
  const side = () => (tv() ? space.xxl : isPhone() ? space.lg : space.xl);
  /** Wide desktops and landscape tablets put the ways in a rail beside the
   * stage. */
  const rail = () =>
    !tv() &&
    !isPhone() &&
    Math.min(room() || windowSize().width, PAGE_MAX) - side() * 2 >=
      SIDE_RAIL_FROM;

  const wanderPage = () => (
    <Scroll
      style={{flex: 1}}
      contentStyle={{paddingBottom: 48}}
      {...scrollKeys()}
    >
      <View
        onLayout={e => room.set(e.bounds.size.width)}
        style={{paddingHorizontal: space.xl}}
      >
        {props.header}
      </View>
      <View
        style={{
          width: '100%',
          maxWidth: PAGE_MAX,
          alignSelf: 'center',
          paddingHorizontal: side(),
          paddingTop: tv() ? space.sm : space.xs,
        }}
      >
        <If
          when={rail()}
          else={
            <View
              style={{
                gap: space.md,
                paddingHorizontal:
                  !tv() && !isPhone() && windowSize().width >= 640
                    ? space.lg
                    : 0,
              }}
            >
              <If when={!tv()}>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.title}}
                >
                  {tr('Find good things you would never have searched for.')}
                </Text>
              </If>
              <Scroll horizontal accessibilityLabel={tr('Ways to wander')}>
                <View style={{flexDirection: 'row', gap: space.sm}}>
                  <Each of={WAYS}>
                    {item => (
                      <Button
                        label={tr(item().label)}
                        icon={item().icon}
                        variant={way() === item().way ? 'primary' : 'secondary'}
                        active={way() === item().way}
                        onPress={felt(() => pickWay(item().way))}
                      />
                    )}
                  </Each>
                </View>
              </Scroll>
              {stage(false)}
              <View
                class="border-t border-border"
                style={{
                  paddingTop: space.md,
                  flexDirection: 'row',
                  flexWrap: 'wrap',
                  gap: space.xs,
                }}
              >
                {links()}
              </View>
              {footer()}
            </View>
          }
        >
          <View
            style={{
              flexDirection: 'row',
              gap: space.xxl,
              alignItems: 'flex-start',
            }}
          >
            <View
              role="tablist"
              accessibilityLabel={tr('Ways to wander')}
              class="bg-card border border-border rounded-(--radius-lg)"
              style={{
                width: Math.min(
                  276,
                  Math.max(236, (Math.min(room(), PAGE_MAX) - side() * 2) / 4),
                ),
                padding: space.lg,
                gap: space.xs,
              }}
            >
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.body, paddingBottom: space.md}}
              >
                {tr('Find good things you would never have searched for.')}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption, paddingBottom: space.xs}}
              >
                {tr('Ways to wander')}
              </Text>
              <Each of={WAYS}>
                {item => {
                  const selected = () => way() === item().way;
                  return (
                    <Pressable
                      look="row"
                      role="tab"
                      selected={selected()}
                      accessibilityLabel={tr(item().label)}
                      onPress={felt(() => pickWay(item().way))}
                      style={{
                        flexDirection: 'row',
                        alignItems: 'center',
                        gap: space.sm,
                        paddingHorizontal: space.md,
                        height: 36,
                      }}
                    >
                      <Icon
                        name={item().icon}
                        size={18}
                        fill={selected()}
                        tone={selected() ? 'primary' : 'muted-foreground'}
                      />
                      <Text
                        class={
                          selected()
                            ? 'text-foreground'
                            : 'text-muted-foreground'
                        }
                        style={{
                          fontSize: type.body,
                          fontWeight: selected() ? '600' : '400',
                        }}
                      >
                        {tr(item().label)}
                      </Text>
                    </Pressable>
                  );
                }}
              </Each>
              <View
                class="border-t border-border"
                style={{
                  paddingTop: space.md,
                  gap: space.xs,
                  alignItems: 'flex-start',
                }}
              >
                {links()}
              </View>
              {footer()}
            </View>
            {stage(true)}
          </View>
        </If>
      </View>
    </Scroll>
  );

  return (
    <View style={{flex: 1}}>
      <If when={inner() === 'collections'}>
        <CollectionsPage onBack={() => inner.set('')} />
      </If>
      <If when={inner() === 'pool'}>
        <PoolPage
          choices={{
            way: way(),
            topic: topic(),
            language: lang(),
            source: source(),
          }}
          onBack={() => inner.set('')}
        />
      </If>
      <If when={!inner()}>{wanderPage()}</If>
      <If when={asking() === 'rule'}>
        <If when={rule()}>
          {now => (
            <RulePanel
              rule={now()}
              onClose={() => asking.set('')}
              onSaved={() => {
                close();
                state.set({name: 'idle'});
                revision.set(revision() + 1);
              }}
            />
          )}
        </If>
      </If>
      <If when={asking() === 'postcard'}>
        <PostcardOpener onClose={() => asking.set('')} onOpen={props.onOpen} />
      </If>
    </View>
  );
}
