import {
  effect,
  type JSX,
  resource,
  Scroll,
  signal,
  Text,
  untracked,
  View,
} from 'nsh';
import {
  type BookCard,
  Learning,
  LearningLog,
  type LevelVideo,
  LevelPicks,
  LevelTest,
  LevelVideos,
  type LogEntry,
  type PackRow,
  Reviews,
  type VideoSummary,
} from 'lumtub-native';
import {PageAway} from '../app/page-away';
import {scrollKeys} from '../app/page-scroll';
import {formatAgo} from '../app/ago';
import {clockOf} from '../app/clock';
import {language as interfaceLanguage, tr, trMessage} from '../app/l10n';
import {downloadPack, learningState, refreshLearning} from '../app/learning';
import {
  intervalLabel,
  keep,
  kept,
  levelIn,
  refreshReview,
  resumeStudy,
  reviewToday,
  studyLanguage,
  watchMoment,
} from '../app/learning-study';
import {askLearning, showLocked} from '../app/learning-buy';
import {exploreRegion} from '../app/explore-filters';
import {
  bandName,
  blockOf,
  explainedIn,
  findVideos,
  type Kind,
  refreshPicks,
} from '../app/level-videos';
import {say} from '../app/say';
import {navigate} from '../app/nav';
import {videoOf} from '../app/queue';
import {tick} from '../app/haptics';
import {firstFrameDrawn} from '../app/first-frame';
import {grown, isPhone, textGrowth} from '../app/form';
import {tv} from '../app/tv';
import {
  Button,
  Choice,
  display,
  Icon,
  type IconName,
  inkOf,
  Meter,
  PageHeading,
  Panel,
  space,
  Tap,
  type,
  SkeletonGrid,
  Thumbnail,
  smoothWheel,
  displayWeight,
} from '../ui';
import {PackCard} from './learning-buy';
import {PickTile} from './pick-tile';
import {showSavedWord} from './saved-word';
import {ownLevel, packName, packSample, stopped} from './learning-settings';
import {Dictionaries} from './dictionaries';
import {measuredWidth} from '../ui/measured-width';

/** Between the home's sections. */
const GAP = space.xl;
/** The height of the picks' filters (`_LearningFilterPill`). */
const FILTER = 36;
/** The widest the page's content gets. */
const WIDEST = 1200;

/** The kinds of video the picks come in: what suits the learner (`null`),
 * or one kind as the full page has them. */
const PICK_KINDS = [
  {kind: null, label: 'Suits me'},
  {kind: 'graded', label: 'Graded listening'},
  {kind: 'native', label: 'Native videos'},
  {kind: 'lessons', label: 'Lessons'},
] as const;

/** How long a video runs, as the picks are filtered. */
const LENGTHS = [
  {value: 'any', title: 'Any length', fits: () => true},
  {
    value: 'short',
    title: 'Under 5 min',
    fits: (s: number | null | undefined) => s != null && s < 300,
  },
  {
    value: 'medium',
    title: '5–20 min',
    fits: (s: number | null | undefined) => s != null && s >= 300 && s <= 1200,
  },
  {
    value: 'long',
    title: 'Over 20 min',
    fits: (s: number | null | undefined) => s != null && s > 1200,
  },
];

/** How many videos one search of the picks brings at most (a page). */
const PAGE = 20;

/** When something happened, as the continue card says it (`_whenLabel`). */
function whenLabel(at: number): string {
  const date = new Date(at);
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, '0');
  const clock = `${two(date.getHours())}:${two(date.getMinutes())}`;
  const days = Math.round(
    (new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() -
      new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()) /
      86400000,
  );
  return days === 0
    ? tr('Today {0}', clock)
    : days === 1
      ? tr('Yesterday {0}', clock)
      : `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** The steps of a study (`studyStepName`). */
const STEPS = ['Listen blind', 'With subtitles', 'Shadow', 'Listen again'];

/** The video studied last, how far it got across its four steps, and a
 * button back into it (`_ContinueStudyCard`); nothing until one was. A card
 * [width] too narrow for it all in a row has the button under the rest. */
function ContinueCard(props: {
  width: number;
  onOpen: (video: VideoSummary) => void;
}) {
  const pad = () => (tv() ? space.xl : space.lg);
  const narrow = () =>
    props.width - 2 * pad() < 580 * Math.min(textGrowth(), 1.35);
  /** Large text on a phone has the picture over it. */
  const over = () => narrow() && textGrowth() > 1.5;
  // Read again when the page is shown again, after studying.
  const away = PageAway();
  return (
    <If when={(away(), LearningLog.study())}>
      {study => (
        <Panel pad={pad()}>
          <View
            style={{
              flexDirection: narrow() ? 'column' : 'row',
              alignItems: narrow() ? 'stretch' : 'center',
              gap: narrow() ? space.md : space.xl,
            }}
          >
            <View
              style={{
                flex: narrow() ? undefined : 1,
                flexDirection: over() ? 'column' : 'row',
                alignItems: over()
                  ? 'stretch'
                  : narrow()
                    ? 'flex-start'
                    : 'center',
                gap: narrow() ? space.md : space.xl,
              }}
            >
              <View
                class="bg-raised rounded-(--radius-thumbnail)"
                style={{
                  width: over() ? '100%' : tv() ? 240 : narrow() ? 124 : 204,
                  aspectRatio: 16 / 9,
                  overflow: 'hidden',
                }}
              >
                <Thumbnail video={videoOf(study().video, study().title)} />
              </View>
              <View style={{flex: over() ? undefined : 1}}>
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.xs,
                  }}
                >
                  <Icon
                    name="graduationCap"
                    size={tv() ? 18 : 15}
                    tone="primary"
                  />
                  <Text
                    class="text-primary"
                    style={{
                      flexShrink: 1,
                      fontSize: tv() ? type.body : type.caption,
                      fontWeight: '600',
                      numberOfLines: 1,
                    }}
                  >
                    {tr('Continue where you left off')}
                  </Text>
                </View>
                <Text
                  role="header"
                  class="text-foreground"
                  style={{
                    fontSize: tv() ? type.titleLarge : type.title,
                    fontWeight: '700',
                    numberOfLines: 2,
                    marginTop: space.xs,
                    marginBottom: space.md,
                  }}
                >
                  {study().title}
                </Text>
                <View style={{flexDirection: 'row', gap: space.sm}}>
                  <Text
                    class="text-muted-foreground"
                    style={{
                      flex: 1,
                      fontSize: type.caption,
                      numberOfLines: 2,
                    }}
                  >
                    {tr(
                      'Step {0} of 4 · {1}',
                      study().step + 1,
                      tr(STEPS[study().step] ?? STEPS[0]),
                    )}
                  </Text>
                  <Text
                    class="text-muted-foreground"
                    style={{
                      fontSize: type.caption,
                      fontVariant: ['tabular-nums'],
                    }}
                  >{`${study().step * 25}%`}</Text>
                </View>
                <View style={{marginVertical: space.xs}}>
                  <Meter value={study().step / 4} />
                </View>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: tv() ? type.body : type.caption}}
                >
                  {tr('Last studied {0}', whenLabel(study().at))}
                </Text>
              </View>
            </View>
            <Button
              label={tr('Continue studying')}
              icon="playCircle"
              variant="primary"
              content
              onPress={() => (
                resumeStudy.set(study().video),
                props.onOpen(videoOf(study().video, study().title))
              )}
            />
          </View>
        </Panel>
      )}
    </If>
  );
}

/** The invitation to find the learner's level, before the picks
 * (`_LevelStart`): the test, a quick choice of level, or neither. */
function LevelStart(props: {language: string}) {
  const asked = () =>
    keep({
      asked: [
        ...kept().asked.filter(l => l !== props.language),
        props.language,
      ],
    });
  const tiers = ['Just starting', 'Beginner', 'Intermediate', 'Advanced'];
  return (
    <Panel>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: space.lg,
        }}
      >
        <View style={{flex: 1, minWidth: 260, gap: space.xs}}>
          <Text
            role="header"
            class="text-foreground font-display"
            style={{fontSize: type.heading, fontWeight: displayWeight('700')}}
          >
            {tr('Find videos that suit you')}
          </Text>
          <Text class="text-muted-foreground" style={{fontSize: type.body}}>
            {tr('Two minutes on your vocabulary make the picks fit better.')}
          </Text>
        </View>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            gap: space.sm,
          }}
        >
          <Button
            label={tr('Start the test · 2 min')}
            variant="primary"
            onPress={() => (
              asked(),
              navigate({name: 'levelTest', language: props.language})
            )}
          />
          <Choice
            sheet
            label={tr('Choose my level')}
            items={tiers.map((name, i) => ({
              value: String(i),
              title: tr(name),
            }))}
            value=""
            onChange={tier => {
              asked();
              Learning.setLevel(
                props.language,
                LevelPicks.levelForTier(props.language, Number(tier)) ?? 0,
              );
              refreshLearning();
            }}
          />
          <Button label={tr('Skip for now')} variant="ghost" onPress={asked} />
        </View>
      </View>
    </Panel>
  );
}

/** The kind picked and the last videos found, kept for the session: coming
 * back to the page does not search again. */
const choice = signal(0);
let lastFound: {key: string; value: Awaited<ReturnType<typeof findVideos>>};

/** What to hear today (`_LevelPicks`): videos measured against what the
 * learner knows, by kind, difficulty and length, in cards that fill the
 * row, with the full list one tap away. */
function Picks(props: {
  language: string;
  columns: number;
  width: number;
  onOpen: (video: VideoSummary, from?: VideoSummary[]) => void;
}) {
  const band = signal(1);
  const length = signal('any');
  /** Videos the learner said were too hard or too easy, left out meanwhile. */
  const answered = signal<string[]>([]);
  const hasLevel = () => levelIn(props.language) >= 0;
  const blocked = () => blockOf(props.language);
  const shown = () => props.columns * 2;
  /** What is asked for: the one kind picked, else native videos for a
   * learner with a level that can be measured, else graded listening at the
   * beginner's step, rather too easy than too hard. */
  const kind = (): Kind =>
    PICK_KINDS[choice()].kind ??
    (hasLevel() && !blocked() ? 'native' : 'graded');
  const found = resource(
    () =>
      [
        props.language,
        kind(),
        band(),
        levelIn(props.language),
        blocked(),
        explainedIn(),
        interfaceLanguage(),
      ].join('|'),
    async key => {
      answered.set([]);
      if (kind() === 'native' && blocked()) return undefined;
      if (lastFound?.key === key) return lastFound.value;
      LevelVideos.fromRegion(exploreRegion());
      const value = await findVideos(props.language, kind(), band(), 1, PAGE);
      // A refused or empty answer is asked again next time.
      if (value?.videos.length) lastFound = {key, value};
      return value;
    },
  );
  const fits = (v: LevelVideo) =>
    (LENGTHS.find(l => l.value === length())?.fits ?? (() => true))(
      v.video.seconds,
    ) && !answered().includes(v.video.id);
  const measured = () => (found()?.videos ?? []).filter(fits);
  /** Graded listening fills in once the measured list has ended with too few
   * to fill the card: it is searched by level, not measured first, so it
   * nearly always has something. */
  const filling = () =>
    choice() === 0 &&
    kind() === 'native' &&
    !found.loading() &&
    measured().length < shown();
  const backup = resource(
    () =>
      filling() ? `${props.language}|${band()}|${levelIn(props.language)}` : '',
    async asked =>
      asked ? findVideos(props.language, 'graded', band(), 1, PAGE) : undefined,
  );
  const items = () => {
    const seen = new Set(measured().map(v => v.video.id));
    const all = [
      ...measured(),
      ...(backup()?.videos ?? []).filter(v => fits(v) && !seen.has(v.video.id)),
    ];
    // Three to fifteen minutes first: an approachable sitting, not an evening.
    const easy = (v: LevelVideo) =>
      v.video.seconds == null ||
      (v.video.seconds >= 180 && v.video.seconds <= 900);
    return [...all.filter(easy), ...all.filter(v => !easy(v))].slice(
      0,
      shown(),
    );
  };
  const loading = () => found.loading() || backup.loading();
  const between = () => (tv() ? space.xl : space.lg);
  const card = () =>
    (props.width - between() * (props.columns - 1)) / props.columns;
  const rows = () => {
    const out: LevelVideo[][] = [];
    for (let i = 0; i < items().length; i += props.columns)
      out.push(items().slice(i, i + props.columns));
    return out;
  };
  const felt = (video: VideoSummary, tooHard: boolean) => {
    LevelVideos.feel(props.language, video.id, video.channelId, tooHard);
    answered.set([...answered(), video.id]);
    refreshPicks();
    say(
      tooHard
        ? tr('Got it. Picks will lean a little easier.')
        : tr('Got it. Picks will lean a little harder.'),
    );
  };
  const bands = [0, 1, 2, 3];
  return (
    <View style={{gap: space.md}}>
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <Text
          role="header"
          class="text-foreground"
          style={{flex: 1, fontSize: type.titleLarge, fontWeight: '700'}}
        >
          {tr('What do you want to hear today?')}
        </Text>
        <If when={items().length > 0}>
          <Button
            label={tr('See more')}
            icon="caretRight"
            iconAfter
            iconSize={14}
            variant="ghost"
            onPress={() => navigate({name: 'levelVideos'})}
          />
        </If>
      </View>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          gap: space.sm,
          paddingBottom: space.xs,
        }}
      >
        {PICK_KINDS.map((entry, i) => (
          <Button
            label={tr(entry.label)}
            variant={choice() === i ? 'picked' : 'chip'}
            active={choice() === i}
            size="sm"
            height={FILTER}
            onPress={() => {
              tick();
              choice.set(i);
            }}
          />
        ))}
        <If when={hasLevel() && (choice() === 0 || kind() === 'native')}>
          <Choice
            sheet
            label={tr('Difficulty')}
            lead="slidersHorizontal"
            changed={band() !== 1}
            height={FILTER}
            items={bands.map(b => ({value: String(b), title: bandName(b)}))}
            value={String(band())}
            onChange={v => band.set(Number(v))}
          />
        </If>
        <Choice
          sheet
          label={tr('Length')}
          lead="clock"
          height={FILTER}
          items={LENGTHS.map(l => ({value: l.value, title: tr(l.title)}))}
          value={length()}
          onChange={v => length.set(v)}
        />
      </View>
      <If
        when={!loading() || items().length > 0}
        else={<SkeletonGrid rows={1} columns={props.columns} flush />}
      >
        <If
          when={items().length > 0}
          else={
            <If
              when={kind() === 'native' && blocked() && !found.loading()}
              else={
                <Panel>
                  <Text
                    class="text-muted-foreground"
                    style={{textAlign: 'center', padding: space.xl}}
                  >
                    {found.error()
                      ? tr(
                          "Couldn't load: {0}",
                          trMessage(String(found.error())),
                        )
                      : tr(
                          'No videos found at this difficulty yet. Try another, or see more.',
                        )}
                  </Text>
                </Panel>
              }
            >
              <Panel>
                <ToolRow
                  icon="filmReel"
                  title={tr('Videos at your level')}
                  detail={tr(
                    'Real videos sorted by how many of their words you know, and lessons explained in your language',
                  )}
                  onPress={() => navigate({name: 'levelVideos'})}
                />
              </Panel>
            </If>
          }
        >
          <If
            when={
              hasLevel() &&
              kind() !== 'graded' &&
              kind() !== 'lessons' &&
              items().some(v => v.known != null && v.level !== band())
            }
          >
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {tr('Videos from nearby difficulty levels are also shown.')}
            </Text>
          </If>
          <Each of={rows()}>
            {row => (
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'flex-start',
                  gap: between(),
                  paddingBottom: (tv() ? space.xxl : space.xl) - space.md,
                }}
              >
                <Each of={row()} key={(v: LevelVideo) => v.video.id}>
                  {found => (
                    <PickTile
                      found={found()}
                      width={card()}
                      onOpen={video =>
                        props.onOpen(
                          video,
                          items().map(v => v.video),
                        )
                      }
                      onFelt={tooHard => felt(found().video, tooHard)}
                    />
                  )}
                </Each>
              </View>
            )}
          </Each>
        </If>
      </If>
    </View>
  );
}

/** Today's review as a dashboard card (`_ReviewHomeCard`): what is to be
 * reviewed, what is due soon or overdue, the day's progress and the
 * button. */
function ReviewCard() {
  const open = () => navigate({name: 'review'});
  const today = reviewToday;
  const due = () => today().queue.length;
  const total = () => today().reviewed + due();
  const summary = () =>
    due() > 0
      ? tr('{0} words · about {1} min', due(), today().minutes)
      : today().nextIn < 0
        ? tr('Nothing due right now')
        : tr(
            'All done · the next words come back in {0}',
            intervalLabel(today().nextIn),
          );
  const progress = () => (
    <View style={{gap: space.xs}}>
      <View style={{flexDirection: 'row', justifyContent: 'space-between'}}>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr('Reviewed today')}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption}}
        >{`${today().reviewed} / ${total()}`}</Text>
      </View>
      <Meter value={total() === 0 ? 0 : today().reviewed / total()} />
    </View>
  );
  const start = () => (
    <Button
      label={due() > 0 ? tr('Start review') : tr('Open')}
      icon={learningState().unlocked ? 'playCircle' : 'lock'}
      variant="primary"
      content={due() > 0}
      onPress={open}
    />
  );
  // On a TV one line across the page, its button beside the words.
  if (tv())
    return (
      <Panel>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.xl}}
        >
          <View style={{flex: 1, gap: space.sm}}>
            <Text
              role="header"
              class="text-foreground"
              style={{fontSize: type.titleLarge, fontWeight: '700'}}
            >
              {tr('Today’s review')}
            </Text>
            <Text class="text-muted-foreground" style={{fontSize: type.title}}>
              {`${due()} ${tr('To review')} · ${summary()}`}
            </Text>
            {progress()}
          </View>
          {start()}
        </View>
      </Panel>
    );
  return (
    <Panel title={tr('Today’s review')} subtitle={summary()} onTitle={open}>
      <View
        style={{flexDirection: 'row', alignItems: 'flex-end', gap: space.sm}}
      >
        <Text
          class="text-foreground"
          style={{fontSize: display.lg, fontWeight: '700'}}
        >
          {String(due())}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, paddingBottom: space.xs}}
        >
          {tr('To review')}
        </Text>
      </View>
      <If when={today().soon > 0 || today().overdue > 0}>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}>
          <If when={today().soon > 0}>
            <Text style={{fontSize: type.caption, color: inkOf('hard')}}>
              {tr('{0} due soon', today().soon)}
            </Text>
          </If>
          <If when={today().overdue > 0}>
            <Text style={{fontSize: type.caption, color: inkOf('forgot')}}>
              {tr('{0} overdue', today().overdue)}
            </Text>
          </If>
        </View>
      </If>
      {progress()}
      {start()}
      <If when={today().streak > 0}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, textAlign: 'center'}}
        >
          {tr('{0} days in a row', today().streak)}
        </Text>
      </If>
    </Panel>
  );
}

/** One row of a card of tools: an icon, a title and a line under it. */
function ToolRow(props: {
  icon: IconName;
  title: string;
  detail: string;
  onPress: () => void;
}) {
  return (
    <Tap label={`${props.title}, ${props.detail}`} onPress={props.onPress}>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
        <Icon name={props.icon} size={tv() ? 22 : 18} tone="muted-foreground" />
        <View style={{flex: 1}}>
          <Text
            class="text-foreground"
            style={{fontSize: type.body, lineHeight: 20, fontWeight: '600'}}
          >
            {props.title}
          </Text>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, lineHeight: 17, numberOfLines: 2}}
          >
            {props.detail}
          </Text>
        </View>
        <Icon name="caretRight" size={14} tone="muted-foreground" />
      </View>
    </Tap>
  );
}

/** My learning (`_ToolsCard`): the vocabulary book and the dictionaries. */
function ToolsCard() {
  const dictionaries = signal(false);
  const ready = () =>
    learningState().packs.filter(
      p =>
        p.state === 'ready' ||
        p.state === 'downloaded' ||
        p.state === 'loading',
    );
  return (
    <Panel title={tr('My learning')}>
      <View>
        <ToolRow
          icon="bookOpenText"
          title={tr('Vocabulary book')}
          detail={
            learningState().wordsSaved === 0
              ? tr("Tap a word in a video's subtitles to save it.")
              : tr('{0} words', learningState().wordsSaved)
          }
          onPress={() => navigate({name: 'vocabulary'})}
        />
        <ToolRow
          icon="fileArrowUp"
          title={tr('Import known words')}
          detail={tr('Anki, a word list or an exam level')}
          onPress={() =>
            learningState().unlocked
              ? askLearning({name: 'known'})
              : showLocked()
          }
        />
        <ToolRow
          icon="translate"
          title={tr('Offline dictionaries')}
          detail={
            ready().length === 0
              ? tr('None downloaded yet.')
              : `${ready()
                  .slice(0, 3)
                  .map(p => packName(p.language))
                  .join(' · ')} · ${tr('Installed')}`
          }
          onPress={() => dictionaries.set(true)}
        />
      </View>
      <Dictionaries
        open={dictionaries()}
        onClose={() => dictionaries.set(false)}
      />
    </Panel>
  );
}

/** The words saved last, each opening its card, with the video's moment one
 * press away and the whole book behind "See all" (`_VocabularyCard`). */
function RecentWords() {
  const cards = () => (learningState().revision, Reviews.recent());
  return (
    <Panel
      title={tr('Recently saved')}
      subtitle={tr('{0} words', learningState().wordsSaved)}
      icon="bookOpenText"
      trailing={
        <Button
          label={tr('See all')}
          variant="ghost"
          onPress={() => navigate({name: 'vocabulary'})}
        />
      }
    >
      <Each of={cards()} key={(c: BookCard) => c.key}>
        {(card, index) => (
          <View
            class={index() > 0 ? 'border-t border-border' : undefined}
            style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
          >
            <View style={{flex: 1, minHeight: 52, justifyContent: 'center'}}>
              <Tap label={card().word} onPress={() => showSavedWord(card())}>
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: type.title,
                    fontWeight: '600',
                    numberOfLines: 1,
                  }}
                >
                  {card().word}
                  <If when={card().reading}>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.body, fontWeight: '400'}}
                    >{`  ${card().reading}`}</Text>
                  </If>
                </Text>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption, numberOfLines: 1}}
                >
                  {[card().meaning, card().title].filter(Boolean).join(' · ')}
                </Text>
              </Tap>
            </View>
            <If when={card().video}>
              <Button
                label={clockOf(card().atMs)}
                icon="playCircle"
                variant="ghost"
                size="sm"
                onPress={() =>
                  watchMoment(card().video, card().title, card().atMs)
                }
              />
            </If>
          </View>
        )}
      </Each>
    </Panel>
  );
}

/** Where the data comes from and what activation keeps (`_AboutCard`). */
function AboutCard() {
  return (
    <Panel>
      <ToolRow
        icon="sealCheck"
        title={tr('Orders and refunds')}
        detail={tr(
          'Getting your code again, devices, refunds, and whom to write to',
        )}
        onPress={() => askLearning({name: 'orders'})}
      />
      <ToolRow
        icon="info"
        title={tr('Data sources and licenses')}
        detail={tr(
          'The dictionaries are open data: who made them and under which license',
        )}
        onPress={() => askLearning({name: 'sources'})}
      />
      <ToolRow
        icon="shieldWarning"
        title={tr('Activation and privacy')}
        detail={tr(
          'What the license server keeps, for how long, and how to have it deleted',
        )}
        onPress={() => askLearning({name: 'privacy'})}
      />
    </Panel>
  );
}

/** The last imports and exports (`_RecentLogCard`). */
function RecentLog(props: {entries: LogEntry[]}) {
  const what = (kind: string): [IconName, string] =>
    kind === 'knownWords'
      ? ['fileArrowUp', 'Import known words']
      : kind === 'levelList'
        ? ['fileArrowUp', 'Imported an exam word list']
        : kind === 'ankiFile'
          ? ['cards', 'Exported an Anki file']
          : kind === 'csv'
            ? ['fileText', 'Exported a CSV file']
            : ['paperPlaneRight', 'Sent to Anki'];
  return (
    <Panel title={tr('Recent imports and exports')}>
      <Each of={props.entries.slice(0, 5)}>
        {entry => (
          <View
            style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}
          >
            <Icon
              name={what(entry().kind)[0]}
              size={18}
              tone="muted-foreground"
            />
            <View style={{flex: 1}}>
              <Text
                class="text-foreground"
                style={{
                  fontSize: type.body,
                  fontWeight: '600',
                  numberOfLines: 2,
                }}
              >
                {tr(what(entry().kind)[1])}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >{`${tr('{0} words', entry().count)} · ${formatAgo(entry().at)}`}</Text>
            </View>
          </View>
        )}
      </Each>
    </Panel>
  );
}

/** The first step's languages, each downloading its dictionary at a tap
 * (`_QuickDownload`). */
function QuickDownload() {
  return (
    <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.xs}}>
      <Each of={learningState().packs} key={(p: PackRow) => p.language}>
        {p => (
          <Button
            label={packName(p().language)}
            accessibilityLabel={
              p().state === 'failed'
                ? tr('Failed: {0}', trMessage(p().error))
                : packName(p().language)
            }
            size="sm"
            variant="chip"
            height={30}
            glyph={() => (
              <Text
                class="text-primary"
                style={{
                  fontSize: type.body,
                  fontWeight: '700',
                  minWidth: 24,
                  textAlign: 'center',
                }}
              >
                {packSample(p().language)}
              </Text>
            )}
            busy={p().state === 'downloading' || p().state === 'loading'}
            onPress={() =>
              learningState().unlocked
                ? void downloadPack(p().language)
                : showLocked()
            }
          />
        )}
      </Each>
    </View>
  );
}

/** The first steps, each with whether it is done. */
function firstSteps() {
  const s = learningState();
  return [
    [
      s.packs.some(
        p =>
          p.state === 'ready' ||
          p.state === 'downloaded' ||
          p.state === 'loading',
      ),
      tr('Install a dictionary'),
    ],
    [s.lookedUp, tr('Tap a word in the subtitles')],
    [s.wordsSaved > 0, tr('Save a word')],
  ] as const;
}

/** Whether the first steps are still shown. */
const firstStepsLeft = () =>
  !learningState().guideClosed && firstSteps().some(step => !step[0]);

/** The first steps (`_GettingStarted`): a dictionary, a word looked up, a
 * word saved; closed for good once done or dismissed. */
function FirstSteps() {
  const next = () => firstSteps().findIndex(step => !step[0]);
  const done = () => firstSteps().filter(step => step[0]).length;
  return (
    <Panel
      title={tr('First steps')}
      trailing={
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}
        >
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption}}
          >{`${done()}/3`}</Text>
          <Button
            label={tr('Close')}
            icon="x"
            iconOnly
            iconSize={16}
            variant="ghost"
            size="sm"
            onPress={() => (Learning.closeGuide(), refreshLearning())}
          />
        </View>
      }
    >
      <Meter value={done() / 3} height={4} color={inkOf('learning')} />
      <If when={next() >= 0}>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr('Next: {0}', firstSteps()[next()][1])}
        </Text>
        <If when={next() === 0}>
          <QuickDownload />
        </If>
      </If>
    </Panel>
  );
}

/** Learning, the rail's page (lib/ui/learning/learning_home.dart): the
 * videos and a level invitation first, today's review and the learner's
 * tools at the side. */
export function LearningHome(props: {
  onOpen: (video: VideoSummary, from?: VideoSummary[]) => void;
}) {
  const {width, measure} = measuredWidth('learning');
  const drawn = firstFrameDrawn();
  // Words saved while watching, or fallen due, show when the page does.
  const away = PageAway();
  effect(() => {
    void learningState().revision;
    if (!away()) untracked(refreshReview);
  });
  const language = () => kept().language ?? studyLanguage();
  const s = () => learningState();
  const askLevel = () =>
    levelIn(language()) < 0 && !kept().asked.includes(language());
  /** The page's margin: a phone's is narrower, a TV's the TV pages'. */
  const edge = () => (tv() ? space.xxl : isPhone() ? space.lg : space.xl);
  const inner = () => Math.max(240, Math.min(WIDEST, width() - edge() * 2));
  /** The learner's tools stand beside the videos on a desktop and a wide
   * tablet; a phone and a TV have one column. */
  const bench = () =>
    !tv() && !isPhone() && inner() >= 920 && textGrowth() <= 1.35
      ? Math.min(320, Math.max(284, inner() * 0.28))
      : 0;
  const videos = () => inner() - (bench() > 0 ? bench() + GAP : 0);
  const columns = () => {
    const tile = grown(tv() ? 300 : 256, 2);
    const fit = Math.floor((videos() + space.lg) / (tile + space.lg));
    return Math.min(3, Math.max(1, fit));
  };
  const label = (l: string) =>
    [packName(l), ownLevel(l)].filter(part => part).join(' · ');
  const languages = () => LevelTest.languages();
  const test = '\u0000test';
  const hasBook = () =>
    s().wordsSaved > 0 ||
    reviewToday().queue.length > 0 ||
    reviewToday().reviewed > 0;
  /** On a phone and a TV the day's review stands over the picks, reached
   * without scrolling past the videos. */
  const reviewFirst = () => tv() || isPhone();
  /** The cards side by side under the picks, where there is room. */
  const pairs = () =>
    !bench() && !tv() && inner() >= 640 && textGrowth() <= 1.45;
  const tile = (card: () => JSX.Element) => (
    <View style={{width: pairs() ? (inner() - space.lg) / 2 : '100%'}}>
      {card()}
    </View>
  );
  const workbench = () => (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        gap: space.lg,
      }}
    >
      <If when={hasBook() && !reviewFirst()}>
        {tile(() => (
          <ReviewCard />
        ))}
      </If>
      {tile(() => (
        <ToolsCard />
      ))}
      <If when={log().length > 0}>
        {tile(() => (
          <RecentLog entries={log()} />
        ))}
      </If>
      <If when={firstStepsLeft()}>
        {tile(() => (
          <FirstSteps />
        ))}
      </If>
    </View>
  );
  const log = () => (away(), learningState().revision, LearningLog.entries());
  return (
    <Scroll
      smoothWheel={smoothWheel()}
      style={{flex: 1}}
      contentStyle={{alignItems: 'center', paddingBottom: 40}}
      {...scrollKeys()}
    >
      <View
        onLayout={e => measure(e.bounds.size.width)}
        style={{width: '100%', alignItems: 'center'}}
      >
        <If when={width() > 0}>
          <View style={{width: inner(), gap: GAP}}>
            <View
              style={{
                flexDirection: 'row',
                flexWrap: 'wrap',
                alignItems: isPhone() ? 'center' : 'flex-end',
                columnGap: space.xs,
                rowGap: space.xs,
                paddingTop: tv() ? 0 : space.sm,
                // Level with the other pages' headings.
                paddingHorizontal: isPhone() ? space.xl - space.lg : 0,
                marginBottom: (tv() ? space.sm : space.lg) - GAP,
              }}
            >
              <PageHeading
                title={tr('Learning')}
                subtitle={
                  s().licensed
                    ? tr('{0} words in your vocabulary book', s().wordsSaved)
                    : tr('Watch videos, learn languages')
                }
              />
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.xs,
                  flexShrink: 1,
                }}
              >
                <Choice
                  sheet
                  label={tr('Learning language')}
                  lead="translate"
                  changed={false}
                  strong
                  height={40}
                  items={[
                    ...languages().map(l => ({value: l, title: label(l)})),
                    {
                      value: test,
                      title:
                        levelIn(language()) < 0
                          ? tr('Start the test')
                          : tr('Test again'),
                    },
                  ]}
                  value={language()}
                  onChange={l =>
                    l === test
                      ? navigate({name: 'levelTest', language: language()})
                      : keep({language: l})
                  }
                />
                <Button
                  label={tr('Learning settings')}
                  icon="gear"
                  iconOnly
                  iconSize={tv() ? 24 : 20}
                  variant="ghost"
                  onPress={() =>
                    navigate({name: 'settings', category: 'learning'})
                  }
                />
              </View>
            </View>
            <View
              style={{flexDirection: 'row', alignItems: 'flex-start', gap: GAP}}
            >
              <View style={{flex: 1, gap: GAP}}>
                <If when={s().licenseStopped}>
                  <View
                    class="bg-destructive/10 border border-destructive/40 rounded-(--radius-lg)"
                    style={{padding: space.lg, gap: space.sm}}
                  >
                    <View
                      style={{
                        flexDirection: 'row',
                        alignItems: 'center',
                        gap: space.sm,
                      }}
                    >
                      <Icon name="key" size={20} tone="destructive" />
                      <Text
                        role="header"
                        class="text-foreground"
                        style={{
                          flex: 1,
                          fontSize: type.title,
                          fontWeight: '700',
                        }}
                      >
                        {tr('The learning pack is stopped on this device')}
                      </Text>
                    </View>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.body}}
                    >
                      {stopped(s().stopReason)}
                    </Text>
                    <If when={s().stopReason === 'devices'}>
                      <Button
                        label={tr('Devices')}
                        icon="key"
                        onPress={() => askLearning({name: 'devices', code: ''})}
                      />
                    </If>
                  </View>
                </If>
                <ContinueCard width={videos()} onOpen={props.onOpen} />
                <If when={hasBook() && reviewFirst()}>
                  <ReviewCard />
                </If>
                <If when={askLevel()}>
                  <LevelStart language={language()} />
                </If>
                <Picks
                  language={language()}
                  columns={columns()}
                  width={videos()}
                  onOpen={props.onOpen}
                />
                <If when={bench() === 0}>{workbench()}</If>
              </View>
              <If when={bench() > 0}>
                <View style={{width: bench()}}>{workbench()}</View>
              </If>
            </View>
            <If when={drawn()}>
              <If when={s().wordsSaved > 0}>
                <RecentWords />
              </If>
              <PackCard width={inner()} />
              <AboutCard />
            </If>
          </View>
        </If>
      </View>
    </Scroll>
  );
}
