// Wander (lib/ui/wander/wander_view.dart): one video at a time from the
// collections people made, by a way chosen at the top.
import {
  cleanup,
  createMotion,
  effect,
  type JSX,
  openUrl,
  resource,
  Scroll,
  type Signal,
  signal,
  Text,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {Wander, type VideoSummary, type WanderPick} from 'lumtub-native';
import {grown, isPhone} from '../app/form';
import {felt, tick} from '../app/haptics';
import {tr, trMessage} from '../app/l10n';
import {navigate} from '../app/nav';
import {scrollKeys} from '../app/page-scroll';
import {tv} from '../app/tv';
import {
  smoothWheel,
  Button,
  Choice,
  Icon,
  type IconName,
  motionReduced,
  moving,
  type PickerItem,
  PickMenu,
  Pressable,
  RippleButton,
  slopFor,
  space,
  STATE_LAYER,
  tint,
  type,
  displayWeight,
} from '../ui';
import {
  languageNames,
  Note,
  PickingCard,
  Postcard,
  Start,
  today,
  topicLabel,
} from './wander-cards';
import {changes} from './wander-page';
import {PostcardOpener} from './wander-postcard';
import {modeLabel, modeText, RulePanel} from './wander-rule';
import {sideScrolled} from '../app/wheel-back';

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

/** Where a drift bottle is sent in: a GitHub issue, added after a review. */
const BOTTLE_FORM =
  'https://github.com/0x696c757a696f/lumtub/issues/new?template=wander_bottle.yml';

type State =
  | {name: 'idle'}
  | {name: 'loading'}
  | {name: 'ready'; pick: WanderPick}
  | {name: 'exhausted'}
  | {name: 'empty'}
  | {name: 'failed'; why: string};

/** The widest the page's content grows (`WanderView.maxWidth`). */
const PAGE_MAX = 1160;
/** The narrowest upright tablet's page with wider margins. */
const WIDE_MARGINS = 640;
/** Room under the page. */
const PAGE_FOOT = 48;
/** The rail's widths and its share of the page. */
const RAIL = {least: 236, most: 276, share: 0.25};
/** The heights of a way in the rail, a link under them, a way in the strip
 * and a filter on a phone. */
const TALL = {way: 42, link: 40, pill: 42, filter: 38};
/** How long one card takes to give way to the next, in milliseconds. */
const FADE = 240;
/** What stands for "all of them" in a filter's list. */
const ALL = '*';

/** What was chosen, kept while the app runs (`WanderController`). */
const way = signal<Way>('surprise');
const topic = signal('');
const lang = signal('');
const source = signal('');

/** The day's kinds (`_Daily`), and the week's. */
const DAILY: {kind: string; label: string; icon: IconName}[] = [
  {kind: 'poem', label: 'A poem', icon: 'bookOpen'},
  {kind: 'music', label: 'Some music', icon: 'musicNote'},
  {kind: 'curiosity', label: 'Something worth knowing', icon: 'lightbulb'},
];
const WEEKLY: typeof DAILY = [
  {kind: 'cinema', label: 'This week’s film', icon: 'filmSlate'},
];

const BODY = () =>
  tv()
    ? {fontSize: type.title, lineHeight: 24}
    : {fontSize: type.body, lineHeight: 20};

/** The words and the icon of a way in the strip, or of a filter on a phone
 * (`_WayPill`, `_ModalFilterPill`): the one chosen filled in the text's
 * colour. */
function PillWords(props: {
  icon: IconName;
  label: string;
  on: boolean;
  weight: '500' | '600' | '700';
  caret?: boolean;
}) {
  const tone = () => (props.on ? 'background' : 'foreground');
  return (
    <>
      <Icon name={props.icon} size={18} tone={tone()} />
      <Text
        class={props.on ? 'text-background' : 'text-foreground'}
        style={{
          fontSize: type.body,
          lineHeight: 20,
          fontWeight: props.weight,
          flexShrink: 1,
          marginStart: space.sm,
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
      <If when={props.caret}>
        <View style={{paddingStart: space.xs}}>
          <Icon name="caretDown" size={16} tone={tone()} />
        </View>
      </If>
    </>
  );
}
const pillClass = (on: boolean, ground: string) =>
  `${on ? 'bg-foreground border-foreground' : `${ground} border-border`} border rounded-(--radius) ${STATE_LAYER} focus-visible:ring-2 focus-visible:ring-ring ${moving('transition-colors')}`;
const pillStyle = (height: number) => ({
  height,
  maxWidth: '100%' as const,
  flexDirection: 'row' as const,
  alignItems: 'center' as const,
  paddingHorizontal: space.md,
});

/** A button in the look of a pill. */
function Pill(props: {
  icon: IconName;
  label: string;
  on?: boolean;
  tall: number;
  ground: string;
  weight: '500' | '600' | '700';
  onPress: () => void;
}) {
  return (
    <RippleButton
      accessibilityLabel={props.label}
      accessibilityState={
        props.on === undefined ? undefined : {selected: props.on}
      }
      hitSlop={{top: slopFor(props.tall), bottom: slopFor(props.tall)}}
      onPress={props.onPress}
      class={pillClass(!!props.on, props.ground)}
      style={pillStyle(props.tall)}
    >
      <PillWords
        icon={props.icon}
        label={props.label}
        on={!!props.on}
        weight={props.weight}
      />
    </RippleButton>
  );
}

/** What picks are drawn from: a chip with its menu, and on a phone a
 * larger one with a sheet; the first of [items] is all of them. */
function Filter(props: {
  icon: IconName;
  items: PickerItem[];
  picked: Signal<string>;
  onPick: () => void;
}) {
  const label = () => props.items[0]?.title ?? '';
  const value = () => props.picked() || ALL;
  const change = (next: string) => {
    if (next === value()) return;
    props.picked.set(next === ALL ? '' : next);
    props.onPick();
  };
  if (!isPhone())
    return (
      <Choice
        lead={props.icon}
        label={label()}
        items={props.items}
        value={value()}
        onChange={change}
      />
    );
  return (
    <PickMenu
      sheet
      label={label()}
      items={props.items}
      value={value()}
      onChange={next => {
        tick();
        change(next);
      }}
    >
      <View
        hitSlop={{top: slopFor(TALL.filter), bottom: slopFor(TALL.filter)}}
        class={pillClass(!!props.picked(), 'bg-background')}
        style={pillStyle(TALL.filter)}
      >
        <PillWords
          icon={props.icon}
          label={
            props.items.find(item => item.value === value())?.title ?? value()
          }
          on={!!props.picked()}
          weight="600"
          caret
        />
      </View>
    </PickMenu>
  );
}

/** Its children coming in where the last ones stood (`AnimatedSwitcher`). */
function FadeIn(props: {children?: JSX.Element}) {
  const m = createMotion({
    enter: {
      duration: motionReduced() ? 0 : FADE,
      easing: 'easeOut',
      keyframes: {opacity: [0, 1]},
    },
  });
  return <View style={{opacity: m.opacity}}>{props.children}</View>;
}

/** The picks of the day, or the week's film. */
function DayPicks(props: {
  kinds: typeof DAILY;
  onOpen: (video: VideoSummary) => void;
}) {
  const picks = resource(
    () => `${props.kinds.map(k => k.kind).join()} ${today()} ${changes()}`,
    async () =>
      Promise.all(props.kinds.map(k => Wander.today(k.kind, today()))),
  );
  const daily = () => props.kinds.length > 1;
  return (
    <If when={!picks.loading()} else={<PickingCard />}>
      <View style={{gap: space.xl}}>
        <Each of={props.kinds.map((k, i) => ({...k, pick: picks()?.[i]}))}>
          {item => (
            <If when={item().pick}>
              {pick => (
                <Postcard
                  pick={pick()}
                  kicker={tr(item().label)}
                  kickerIcon={item().icon}
                  onOpen={props.onOpen}
                />
              )}
            </If>
          )}
        </Each>
        <If
          when={daily()}
          else={
            <If when={!picks()?.[0]}>
              <Note
                icon="filmSlate"
                title={tr(
                  'No film this week: the cinema collection is empty or turned off.',
                )}
              />
            </If>
          }
        >
          <Text
            class="text-muted-foreground"
            style={{
              textAlign: 'center',
              fontSize: type.title,
              lineHeight: 24,
              paddingTop: space.sm,
            }}
          >
            {tr('That is all for today. There will be more tomorrow.')}
          </Text>
        </If>
      </View>
    </If>
  );
}

export function WanderView(props: {
  header: JSX.Element;
  onOpen: (video: VideoSummary) => void;
}) {
  const collections = resource(
    () => `wander ${changes()}`,
    () => Wander.open(),
  );
  void Wander.follow();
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

  /** Ends what was begun, once what it was begun with has changed. */
  const reset = () => {
    close();
    state.set({name: 'idle'});
  };
  // The session holds its own copy of the pool: changed collections end it.
  const opened = untracked(changes);
  effect(() => {
    if (changes() !== opened) untracked(reset);
  });
  const draw = async () => {
    const of = session;
    let why = '';
    const pick = await Wander.next(of).catch(error => {
      why = trMessage(error);
      return undefined;
    });
    // What was begun has been ended meanwhile.
    if (of !== session || state().name === 'idle') return;
    if (!pick) state.set({name: 'failed', why});
    else if (pick.kind === 'candidate') state.set({name: 'ready', pick});
    else state.set({name: pick.kind === 'empty' ? 'empty' : 'exhausted'});
  };
  /** The ways whose collection is their own. */
  const fixedSource = () =>
    way() === 'window' || way() === 'radio' || way() === 'bottles';
  const start = async () => {
    close();
    changed.set(false);
    state.set({name: 'loading'});
    void Wander.follow();
    const begun = await Wander.begin(
      way(),
      topic(),
      lang(),
      fixedSource() ? '' : source(),
      today(),
    );
    if (begun.error) {
      state.set({name: 'failed', why: trMessage(begun.error)});
      return;
    }
    if (begun.videos === 0) {
      state.set({name: 'empty'});
      return;
    }
    session = begun.session;
    await draw();
  };
  const another = () => {
    changed.set(true);
    void draw();
  };
  const pickWay = (next: Way) => {
    if (next === way()) return;
    way.set(next);
    reset();
  };
  const clear = () => {
    topic.set('');
    lang.set('');
    if (!fixedSource()) source.set('');
    reset();
  };
  const current = () => WAYS.find(w => w.way === way())!;
  const showsFilters = () => way() !== 'daily' && way() !== 'cinema';
  const filtered = () => !!(topic() || lang() || (!fixedSource() && source()));

  const topics = () => [
    {value: ALL, title: tr('All topics')},
    ...(collections()?.topics ?? []).map(t => ({
      value: t,
      title: topicLabel(t),
    })),
  ];
  const languages = () => {
    const tags = collections()?.languages ?? [];
    const all = tags.includes('und') ? tags : [...tags, 'und'];
    const names = languageNames(all);
    return [
      {value: ALL, title: tr('All languages')},
      ...all.map((tag, i) => ({value: tag, title: names[i]!})),
    ];
  };
  const sources = () => [
    {value: ALL, title: tr('All collections')},
    ...(collections()?.sources ?? []).map(s => ({
      value: s.id,
      title: s.title,
    })),
  ];

  const card = (now: State, at: Way) => {
    switch (now.name) {
      case 'idle':
        return (
          <Start
            icon={current().icon}
            label={tr(current().label)}
            radio={at === 'radio'}
            mode={mode()}
            onStart={() => void start()}
            onPickMode={() => asking.set('rule')}
          />
        );
      case 'loading':
        return <PickingCard />;
      case 'ready':
        return (
          <Postcard
            pick={now.pick}
            onOpen={props.onOpen}
            anotherLabel={
              at === 'radio' ? tr('Turn the dial') : tr('Meet another')
            }
            onAnother={at === 'radio' || !changed() ? another : undefined}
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
      case 'empty':
        return at === 'bottles' ? (
          <Note
            icon="compass"
            title={tr('Nothing matches these choices')}
            body={tr(
              'No drift bottles yet. Anyone can send one in on GitHub; it is added after a review.',
            )}
            action={tr('Send a bottle')}
            onAction={() => void openUrl(BOTTLE_FORM)}
          />
        ) : (
          <Note
            icon="compass"
            title={tr('Nothing matches these choices')}
            body={tr(
              'Nothing is loosened behind your back: change a filter, or add a collection.',
            )}
            action={filtered() ? tr('Reset') : undefined}
            onAction={clear}
          />
        );
      case 'failed':
        return (
          <Note
            icon="warningCircle"
            title={tr('Could not pick a video')}
            body={now.why}
            action={tr('Try again')}
            onAction={() => void start()}
          />
        );
    }
  };

  /** The stage's card, made anew for each state and way. */
  const encounter = () => {
    const [now, at] = [state(), way()];
    return <FadeIn>{card(now, at)}</FadeIn>;
  };
  const dayPicks = () => {
    const kinds = way() === 'daily' ? DAILY : WEEKLY;
    return (
      <FadeIn>
        <DayPicks kinds={kinds} onOpen={props.onOpen} />
      </FadeIn>
    );
  };

  /** What stands under the ways: collections, pool and rules, postcards. */
  const LINKS: {label: string; icon: IconName; open: () => void}[] = [
    {
      label: 'Manage my collections',
      icon: 'stack',
      open: () => navigate({name: 'wanderCollections'}),
    },
    {
      label: 'Pool and rules',
      icon: 'chartBar',
      open: () =>
        navigate({
          name: 'wanderPool',
          choices: {
            way: way(),
            topic: topic(),
            language: lang(),
            source: source(),
          },
        }),
    },
    {
      label: 'Open a postcard',
      icon: 'paperPlaneRight',
      open: () => asking.set('postcard'),
    },
  ];

  const footer = () => (
    <Text
      class="text-muted-foreground"
      style={
        tv()
          ? {fontSize: type.body, lineHeight: 20}
          : {fontSize: type.caption, lineHeight: 16}
      }
    >
      {tr('No trending · No rankings · No endless scrolling')}
    </Text>
  );

  const filters = () => (
    <>
      <Filter icon="shapes" items={topics()} picked={topic} onPick={reset} />
      <Filter
        icon="translate"
        items={languages()}
        picked={lang}
        onPick={reset}
      />
      <If when={!fixedSource()}>
        <Filter icon="stack" items={sources()} picked={source} onPick={reset} />
      </If>
      <If
        when={isPhone()}
        else={
          <Button
            label={modeLabel(mode())}
            icon="shuffle"
            iconTone="muted-foreground"
            variant="chip"
            hint={modeText(mode())}
            onPress={() => asking.set('rule')}
          />
        }
      >
        <Pill
          icon="shuffle"
          label={modeLabel(mode())}
          tall={TALL.filter}
          ground="bg-background"
          weight="600"
          onPress={() => asking.set('rule')}
        />
      </If>
      <If when={filtered()}>
        <Button
          label={tr('Reset')}
          icon="x"
          iconSize={16}
          variant="ghost"
          onPress={felt(clear)}
        />
      </If>
    </>
  );

  /** The stage: the way's name (in the rail layout), its filters and the
   * encounter. */
  const stage = (heading: boolean) => (
    <View style={heading ? {flex: 1, minWidth: 0} : {}}>
      <If when={heading}>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.sm,
            paddingBottom: space.xs,
          }}
        >
          <Icon name={current().icon} size={22} tone="primary" />
          <Text
            role="header"
            class="text-foreground font-display"
            style={{
              fontSize: type.heading,
              lineHeight: 32,
              fontWeight: displayWeight('700'),
            }}
          >
            {tr(current().label)}
          </Text>
        </View>
      </If>
      <Text class="text-muted-foreground" style={BODY()}>
        {tr(current().description)}
      </Text>
      <If when={showsFilters()}>
        <If
          when={tv()}
          else={
            <View
              style={{
                flexDirection: 'row',
                flexWrap: 'wrap',
                alignItems: 'center',
                gap: space.sm,
                paddingTop: space.md,
              }}
            >
              {filters()}
            </View>
          }
        >
          <Scroll
            horizontal
            scrollbar={false}
            onScroll={sideScrolled}
            style={{marginTop: space.lg}}
          >
            <View style={{flexDirection: 'row', gap: space.md}}>
              {filters()}
            </View>
          </Scroll>
        </If>
      </If>
      <View style={{paddingTop: tv() ? space.xl : space.lg}}>
        <If when={showsFilters()} else={dayPicks()}>
          {encounter()}
        </If>
      </View>
    </View>
  );

  /** The width the page has, 0 until it is laid out. */
  const room = signal(0);
  const side = () => (tv() ? space.xxl : isPhone() ? space.lg : space.xl);
  const inside = () =>
    Math.min(room() || windowSize().width, PAGE_MAX) - side() * 2;
  /** Wide desktops and landscape tablets put the ways in a rail beside the
   * stage. */
  const beside = () => !tv() && !isPhone() && inside() >= grown(SIDE_RAIL_FROM);
  const tagline = () =>
    tr('Find good things you would never have searched for.');

  const rail = () => (
    <View
      class="bg-low border border-border rounded-(--radius-lg)"
      style={{
        width: Math.min(RAIL.most, Math.max(RAIL.least, inside() * RAIL.share)),
        padding: space.lg,
      }}
    >
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.body, lineHeight: 20}}
      >
        {tagline()}
      </Text>
      <Text
        role="header"
        class="text-muted-foreground"
        style={{
          fontSize: type.caption,
          lineHeight: 16,
          fontWeight: '600',
          paddingTop: space.lg,
          paddingBottom: space.sm,
        }}
      >
        {tr('Ways to wander')}
      </Text>
      <View
        role="tablist"
        accessibilityLabel={tr('Ways to wander')}
        style={{gap: space.xs}}
      >
        <Each of={WAYS}>
          {item => {
            const here = () => way() === item().way;
            return (
              <Pressable
                look="row"
                role="tab"
                selected={here()}
                accessibilityLabel={tr(item().label)}
                onPress={felt(() => pickWay(item().way))}
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.md,
                  paddingHorizontal: space.md,
                  minHeight: TALL.way,
                  borderWidth: 1,
                  borderColor: here() ? tint('border') : 'transparent',
                }}
              >
                <Icon
                  name={item().icon}
                  size={18}
                  tone={here() ? 'primary' : 'muted-foreground'}
                />
                <Text
                  class={
                    here() ? 'text-selected-foreground' : 'text-foreground'
                  }
                  style={{
                    flex: 1,
                    fontSize: type.body,
                    lineHeight: 20,
                    fontWeight: here() ? '700' : '500',
                  }}
                >
                  {tr(item().label)}
                </Text>
              </Pressable>
            );
          }}
        </Each>
      </View>
      <View
        class="border-t border-border"
        style={{
          gap: space.xs,
          marginTop: space.lg,
          paddingTop: space.md,
          paddingBottom: space.lg,
        }}
      >
        <Each of={LINKS}>
          {link => (
            <Pressable
              look="row"
              accessibilityLabel={tr(link().label)}
              onPress={() => link().open()}
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.md,
                paddingHorizontal: space.md,
                minHeight: TALL.link,
              }}
            >
              <Icon name={link().icon} size={18} tone="muted-foreground" />
              <Text
                class="text-foreground"
                style={{flex: 1, fontSize: type.body, lineHeight: 20}}
              >
                {tr(link().label)}
              </Text>
            </Pressable>
          )}
        </Each>
      </View>
      {footer()}
    </View>
  );

  /** The ways in a strip that scrolls, over the stage. */
  const strip = () => (
    <Scroll
      horizontal
      scrollbar={false}
      onScroll={sideScrolled}
      accessibilityLabel={tr('Ways to wander')}
    >
      <View style={{flexDirection: 'row', gap: tv() ? space.md : space.sm}}>
        <Each of={WAYS}>
          {item => {
            const here = () => way() === item().way;
            const pick = felt(() => pickWay(item().way));
            return (
              <If
                when={tv()}
                else={
                  <Pill
                    icon={item().icon}
                    label={tr(item().label)}
                    on={here()}
                    tall={TALL.pill}
                    ground="bg-low"
                    weight={here() ? '700' : '500'}
                    onPress={pick}
                  />
                }
              >
                <Button
                  label={tr(item().label)}
                  icon={item().icon}
                  variant={here() ? 'chosen' : 'chip'}
                  active={here()}
                  onPress={pick}
                />
              </If>
            );
          }}
        </Each>
      </View>
    </Scroll>
  );

  const column = () => (
    <View
      style={{
        // An upright tablet has wider margins than a phone.
        paddingHorizontal:
          !tv() && !isPhone() && inside() >= WIDE_MARGINS ? space.lg : 0,
      }}
    >
      <If when={!tv()}>
        <Text
          class="text-muted-foreground"
          style={{
            fontSize: type.title,
            lineHeight: 24,
            paddingBottom: space.md,
          }}
        >
          {tagline()}
        </Text>
      </If>
      {strip()}
      <View style={{paddingTop: tv() ? space.lg : space.md}}>
        {stage(false)}
      </View>
      <View
        class="border-t border-border"
        style={{
          marginTop: tv() ? space.xxl : space.xl,
          paddingTop: tv() ? space.lg : space.md,
          paddingBottom: space.md,
          flexDirection: 'row',
          flexWrap: 'wrap',
          columnGap: tv() ? space.md : space.sm,
          rowGap: tv() ? space.md : space.xs,
        }}
      >
        <Each of={LINKS}>
          {link => (
            <Button
              label={tr(link().label)}
              icon={link().icon}
              variant={tv() ? 'secondary' : 'ghost'}
              onPress={() => link().open()}
            />
          )}
        </Each>
      </View>
      {footer()}
    </View>
  );

  const wanderPage = () => (
    <Scroll
      smoothWheel={smoothWheel()}
      style={{flex: 1}}
      contentStyle={{paddingBottom: PAGE_FOOT}}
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
        <If when={beside()} else={column()}>
          <View
            style={{
              flexDirection: 'row',
              gap: space.xxl,
              alignItems: 'flex-start',
            }}
          >
            {rail()}
            {stage(true)}
          </View>
        </If>
      </View>
    </Scroll>
  );

  return (
    <View style={{flex: 1}}>
      {wanderPage()}
      <If when={asking() === 'rule'}>
        <If when={rule()}>
          {now => (
            <RulePanel
              rule={now()}
              onClose={() => asking.set('')}
              // The pick shown stays; the next one follows the new rule.
              onSaved={() => revision.set(revision() + 1)}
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
