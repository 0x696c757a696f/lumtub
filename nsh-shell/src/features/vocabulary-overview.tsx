// The vocabulary book's overview above its words
// (lib/ui/learning/vocabulary_overview.dart): Lumtub's words come from
// videos, so the page leads with them.
import {Image, type JSX, signal, Text, View} from 'nsh';
import type {BookOverview} from 'lumtub-native';
import {isPhone, textGrowth} from '../app/form';
import {tick} from '../app/haptics';
import {language, tr} from '../app/l10n';
import {learningState} from '../app/learning';
import {reviewToday} from '../app/learning-study';
import {navigate} from '../app/nav';
import {
  Grow,
  Button,
  type ColorRole,
  display,
  Icon,
  Meter,
  Panel,
  space,
  Tap,
  tint,
  type,
} from '../ui';
import {packName} from './learning-settings';

/** A card's inner room is this wide before three pictures stand in a row. */
const THREE_FROM = 440;
const TWO_FROM = 260;
/** The height of the days studied, as bars or as squares. */
const DAYS_HEIGHT = 176;
/** The squares of half a year: its weeks, the gap between two squares, the
 * least and the most a square gets, and the room of the lines round them. */
const HEAT = {weeks: 26, gap: 3, least: 4, most: 22, lines: 52};
/** How strong a square is, by the reviews of its day. */
const STRENGTH = [0.3, 0.5, 0.75, 1];
/** The height of the pills that pick what the days are shown as. */
const PILL = 36;

/** A language's name for the book; its code when no dictionary has it. */
export const bookLanguage = (code: string) =>
  packName(code) === code ? code.toUpperCase() : packName(code);

/** A video's picture, 16:9, as wide as its place. */
function VideoPicture(props: {video: string; children?: JSX.Element}) {
  return (
    <View
      class="bg-raised"
      style={{
        aspectRatio: 16 / 9,
        borderRadius: 10,
        overflow: 'hidden',
        justifyContent: 'flex-end',
        alignItems: 'flex-start',
        padding: space.xs,
      }}
    >
      <Image
        src={`https://i.ytimg.com/vi/${props.video}/mqdefault.jpg`}
        accessible={false}
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          right: 0,
          bottom: 0,
          objectFit: 'cover',
        }}
      />
      {props.children}
    </View>
  );
}

/** A card of the overview; [foot] stands at its end where the card beside
 * it is taller ([fill]). */
function Card(props: {
  title: string;
  trailing?: JSX.Element;
  fill: boolean;
  children?: JSX.Element;
  foot?: JSX.Element;
}) {
  return (
    <Panel
      title={props.title}
      trailing={props.trailing}
      pad={space.xl}
      fill={props.fill}
    >
      {props.children}
      <If when={props.foot}>
        <View
          style={{
            flex: props.fill ? 1 : undefined,
            justifyContent: 'flex-end',
            paddingTop: space.xs,
          }}
        >
          {props.foot}
        </View>
      </If>
    </Panel>
  );
}

const small = {fontSize: type.caption};

/** A number with what it counts under it. */
function Stat(props: {value: string; label: JSX.Element}) {
  return (
    <View>
      <Text
        class="text-foreground"
        style={{fontSize: type.titleLarge, fontWeight: '700'}}
      >
        {props.value}
      </Text>
      {props.label}
    </View>
  );
}

/** A small rounded label in the colour of what it means. */
function Tag(props: {
  text: string;
  hue: ColorRole;
  lined?: boolean;
  children?: JSX.Element;
}) {
  return (
    <View
      class="rounded-(--radius)"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.xs,
        paddingHorizontal: space.sm,
        paddingVertical: 2,
        borderWidth: props.lined ? 1 : 0,
        borderColor: tint(props.hue, 0.3),
        backgroundColor: tint(props.hue, 0.12),
      }}
    >
      {props.children}
      <Text
        style={{
          color: tint(props.hue),
          fontSize: type.caption,
          fontWeight: '600',
        }}
      >
        {props.text}
      </Text>
    </View>
  );
}

/** Today's review: how much is left and how long it takes, a bar of done
 * against left, the videos today's words were heard in, and the button
 * (`_TodayCard`). */
function TodayCard(props: {fill: boolean}) {
  const today = reviewToday;
  const width = signal(0);
  const left = () => today().queue.length;
  const total = () => today().reviewed + left();
  const scenes = () => {
    const by = new Map<string, {title: string; words: number}>();
    for (const card of today().queue) {
      if (!card.video) continue;
      const scene = by.get(card.video) ?? {title: card.title, words: 0};
      scene.words += 1;
      by.set(card.video, scene);
    }
    // The videos with the most of today's words.
    return [...by.entries()]
      .sort((a, b) => b[1].words - a[1].words)
      .slice(0, 3);
  };
  const perRow = () => {
    if (width() >= THREE_FROM && textGrowth() <= 1.35) return 3;
    return width() >= TWO_FROM ? 2 : 1;
  };
  const picture = () => (width() - space.md * (perRow() - 1)) / perRow();
  return (
    <Card
      title={tr("Today's review")}
      fill={props.fill}
      trailing={
        <If when={today().streak > 0}>
          <Tag
            text={tr('{0} days in a row', today().streak)}
            hue="ink-hard"
            lined
          >
            <Icon name="fire" size={14} color={tint('ink-hard')} />
          </Tag>
        </If>
      }
      foot={
        <Button
          label={left() === 0 ? tr('Open') : tr('Start review')}
          icon={learningState().unlocked ? 'playCircle' : 'lock'}
          variant="primary"
          height={48}
          onPress={() => navigate({name: 'review'})}
        />
      }
    >
      <View
        style={{flexDirection: 'row', alignItems: 'flex-end', gap: space.sm}}
        onLayout={e => width.set(e.bounds.size.width)}
      >
        <Text
          class="text-foreground"
          style={{fontSize: display.sm, fontWeight: '700'}}
        >
          {left() === 0 ? tr('All done for today') : tr('{0} left', left())}
        </Text>
        <If when={left() > 0}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, paddingBottom: space.xs}}
          >
            {tr('About {0} min', today().minutes)}
          </Text>
        </If>
      </View>
      <View style={{gap: space.xs}}>
        <View style={{flexDirection: 'row', justifyContent: 'space-between'}}>
          <Text class="text-muted-foreground" style={small}>
            {tr('Reviewed today')}
          </Text>
          <Text
            class="text-muted-foreground"
            style={small}
          >{`${today().reviewed} / ${total()}`}</Text>
        </View>
        <Meter value={total() === 0 ? 1 : today().reviewed / total()} />
      </View>
      <If when={scenes().length > 0 && width() > 0}>
        <View style={{gap: space.sm, paddingTop: space.xs}}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, fontWeight: '600'}}
          >
            {tr("Today's words come from")}
          </Text>
          <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}>
            <Each of={scenes()}>
              {scene => (
                <View style={{width: picture(), gap: space.xs}}>
                  <VideoPicture video={scene()[0]}>
                    <View
                      class="bg-video/80"
                      style={{
                        borderRadius: 4,
                        paddingHorizontal: space.xs + 2,
                        paddingVertical: 2,
                      }}
                    >
                      <Text
                        class="text-on-video"
                        style={{fontSize: type.small, fontWeight: '600'}}
                      >
                        {tr('{0} words', scene()[1].words)}
                      </Text>
                    </View>
                  </VideoPicture>
                  <Text
                    class="text-foreground"
                    style={{...small, numberOfLines: 1}}
                  >
                    {scene()[1].title}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        </View>
      </If>
    </Card>
  );
}

/** Where each language's words stand: new, being learnt, learnt, as one
 * bar of three parts, under the book's totals; with several languages each
 * says its own numbers too (`_StatesCard`). */
function StatesCard(props: {
  overview: BookOverview;
  fill: boolean;
  onLanguage: (language: string) => void;
}) {
  const names = [tr('New words'), tr('Being learnt'), tr('Learnt')];
  const parts = (d: BookOverview['decks'][number]) => [
    d.fresh,
    d.learning,
    d.known,
  ];
  const totals = () =>
    [0, 1, 2].map(i =>
      props.overview.decks.reduce((sum, d) => sum + parts(d)[i], 0),
    );
  /** The stronger, the better a word is known. */
  const shade = (i: number) =>
    [tint('foreground', 0.16), tint('primary', 0.5), tint('primary')][i];
  const written = (d: BookOverview['decks'][number]) =>
    parts(d).map((n, i) => `${names[i]} ${n}`);
  return (
    <Card title={tr('Word states')} fill={props.fill}>
      {/* The legend with the book's totals: colour never says it alone. */}
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          columnGap: space.xl,
          rowGap: space.md,
        }}
      >
        <Each of={totals()}>
          {(n, i) => (
            <Stat
              value={String(n())}
              label={
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.xs,
                  }}
                >
                  <View
                    accessible={false}
                    style={{
                      width: 8,
                      height: 8,
                      borderRadius: 4,
                      backgroundColor: shade(i()),
                    }}
                  />
                  <Text class="text-muted-foreground" style={small}>
                    {names[i()]}
                  </Text>
                </View>
              }
            />
          )}
        </Each>
      </View>
      <View>
        <Each of={props.overview.decks}>
          {deck => (
            <Tap
              label={`${bookLanguage(deck().language)}, ${written(deck()).join(', ')}`}
              onPress={() => props.onLanguage(deck().language)}
            >
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.xs,
                }}
              >
                <Text
                  class="text-foreground"
                  style={{
                    flex: 1,
                    fontSize: type.body,
                    fontWeight: '600',
                    numberOfLines: 1,
                  }}
                >
                  {bookLanguage(deck().language)}
                </Text>
                <Text class="text-muted-foreground" style={small}>
                  {tr(
                    '{0} words',
                    deck().fresh + deck().learning + deck().known,
                  )}
                </Text>
                <Icon name="caretRight" size={14} tone="muted-foreground" />
              </View>
              <View
                style={{
                  flexDirection: 'row',
                  height: 10,
                  marginTop: space.xs,
                  borderRadius: 4,
                  overflow: 'hidden',
                }}
              >
                <Each of={parts(deck())}>
                  {(n, i) => (
                    <If when={n() > 0}>
                      <View style={{flex: n(), backgroundColor: shade(i())}} />
                    </If>
                  )}
                </Each>
              </View>
              <If when={props.overview.decks.length > 1}>
                <Text
                  class="text-muted-foreground"
                  style={{...small, numberOfLines: 2}}
                >
                  {written(deck()).join('  ·  ')}
                </Text>
              </If>
            </Tap>
          )}
        </Each>
      </View>
    </Card>
  );
}

/** The day [ago] days before today. */
function dayBefore(ago: number): Date {
  const now = new Date();
  return new Date(now.getFullYear(), now.getMonth(), now.getDate() - ago);
}

/** The last seven days as bars, today's in full colour. */
function Bars(props: {counts: number[]}) {
  const most = () => Math.max(0, ...props.counts);
  const weekday = new Intl.DateTimeFormat(language(), {weekday: 'narrow'});
  const day = (i: number) => weekday.format(dayBefore(6 - i));
  const height = (n: number) =>
    most() === 0 ? 4 : Math.max(4, (n / most()) * 100);
  const line = (i: number) => ({
    class: i === 6 ? 'text-primary' : 'text-muted-foreground',
    style: {fontSize: type.small, minHeight: 14, numberOfLines: 1},
  });
  return (
    <View style={{flexDirection: 'row', flex: 1}}>
      <Each of={props.counts}>
        {(n, i) => (
          <View
            accessible
            accessibilityLabel={`${day(i())} ${n()}`}
            style={{
              flex: 1,
              alignItems: 'center',
              paddingHorizontal: space.xs,
              gap: space.xs,
            }}
          >
            <Text {...line(i())}>{n() > 0 ? String(n()) : ''}</Text>
            <View
              style={{
                flex: 1,
                width: '100%',
                maxWidth: 40,
                justifyContent: 'flex-end',
              }}
            >
              <Grow
                style={{
                  height: `${height(n())}%`,
                  borderTopLeftRadius: 6,
                  borderTopRightRadius: 6,
                  backgroundImage: `linear-gradient(to bottom, ${tint('primary', i() === 6 ? 1 : 0.42)}, ${tint('primary', i() === 6 ? 0.72 : 0.18)})`,
                }}
              />
            </View>
            <Text
              {...line(i())}
              style={{
                fontSize: type.small,
                fontWeight: i() === 6 ? '700' : '500',
              }}
            >
              {day(i())}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/** Half a year of days as squares, a column a week, Monday on top, the
 * last column holding today, and the months under them. */
function Heat(props: {counts: number[]}) {
  const width = signal(0);
  /** Days since Monday. */
  const past = (new Date().getDay() + 6) % 7;
  const before = 7 * (HEAT.weeks - 1) + past;
  const cells = () => props.counts.slice(-(before + 1));
  const total = () => cells().reduce((a, b) => a + b, 0);
  const most = () => Math.max(1, ...cells());
  const size = () =>
    Math.max(
      HEAT.least,
      Math.min(
        HEAT.most,
        (width() - HEAT.gap * (HEAT.weeks - 1)) / HEAT.weeks,
        (DAYS_HEIGHT - HEAT.lines - HEAT.gap * 6) / 7,
      ),
    );
  const weeks = Array.from({length: HEAT.weeks}, (_, i) => i);
  const month = new Intl.DateTimeFormat(language(), {
    month: 'short',
    day: 'numeric',
  });
  /** The first of a month under the week it falls in. */
  const months = weeks.slice(0, -1).flatMap(week => {
    const sunday = dayBefore(before - week * 7 - 6);
    if (sunday.getDate() > 7) return [];
    sunday.setDate(1);
    return [{week, name: month.format(sunday)}];
  });
  const fill = (n: number) =>
    n === 0
      ? tint('foreground', 0.07)
      : tint('primary', STRENGTH[Math.ceil((n * 4) / most()) - 1]);
  const said = () => tr('Past six months · {0} reviews', total());
  return (
    <View
      accessible
      accessibilityLabel={said()}
      onLayout={e => width.set(e.bounds.size.width)}
      style={{gap: space.xs}}
    >
      <Text
        class="text-muted-foreground"
        style={{...small, marginBottom: space.xs, numberOfLines: 1}}
      >
        {said()}
      </Text>
      <View style={{flexDirection: 'row', gap: HEAT.gap}}>
        <Each of={weeks}>
          {week => (
            <View style={{gap: HEAT.gap}}>
              <Each of={cells().slice(week() * 7, week() * 7 + 7)}>
                {n => (
                  <View
                    style={{
                      width: size(),
                      height: size(),
                      borderRadius: size() / 3,
                      backgroundColor: fill(n()),
                    }}
                  />
                )}
              </Each>
            </View>
          )}
        </Each>
      </View>
      <View style={{height: 18}}>
        <Each of={months}>
          {m => (
            <Text
              class="text-muted-foreground"
              style={{
                position: 'absolute',
                left: m().week * (size() + HEAT.gap),
                fontSize: type.small,
              }}
            >
              {m().name}
            </Text>
          )}
        </Each>
      </View>
    </View>
  );
}

/** Half a year rather than a week, kept for the session. */
const months = signal(false);

/** Reviews by day: the last seven days as bars, or half a year as squares,
 * with this week against the last below (`_ActivityCard`). */
function ActivityCard(props: {overview: BookOverview; fill: boolean}) {
  const all = () => props.overview.activity;
  const sum = (from: number, to?: number) =>
    all()
      .slice(from, to)
      .reduce((a, b) => a + b, 0);
  const thisWeek = () => sum(-7);
  const lastWeek = () => sum(-14, -7);
  const change = () =>
    Math.round(((thisWeek() - lastWeek()) * 100) / lastWeek());
  const label = (text: string) => (
    <Text class="text-muted-foreground" style={small}>
      {text}
    </Text>
  );
  const pills = () => (
    <View style={{flexDirection: 'row', gap: space.xs}}>
      <Each of={[false, true]}>
        {six => (
          <Button
            label={six() ? tr('Six months') : tr('Last 7 days')}
            variant={months() === six() ? 'picked' : 'chip'}
            active={months() === six()}
            height={PILL}
            onPress={() => {
              tick();
              months.set(six());
            }}
          />
        )}
      </Each>
    </View>
  );
  return (
    <Card
      title={tr('Study activity')}
      fill={props.fill}
      // On a phone the title would be cut beside them: they go under it.
      trailing={isPhone() ? undefined : pills()}
      foot={
        <View style={{gap: space.sm}}>
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              alignItems: 'flex-end',
              columnGap: space.xxl,
              rowGap: space.md,
            }}
          >
            <Stat
              value={String(thisWeek())}
              label={label(tr('Reviewed this week'))}
            />
            <Stat
              value={(thisWeek() / 7).toFixed(thisWeek() % 7 === 0 ? 0 : 1)}
              label={label(tr('Daily average'))}
            />
            <If when={lastWeek() > 0}>
              <Tag
                text={tr(
                  'vs last week {0}',
                  `${change() > 0 ? '+' : ''}${change()}%`,
                )}
                hue="primary"
              />
            </If>
          </View>
          {label(
            tr(
              'About {0} s per word',
              Math.round(props.overview.secondsPerWord),
            ),
          )}
        </View>
      }
    >
      <If when={isPhone()}>{pills()}</If>
      <View style={{height: DAYS_HEIGHT, marginTop: space.xs}}>
        <If when={months()} else={<Bars counts={all().slice(-7)} />}>
          <Heat counts={all()} />
        </If>
      </View>
    </Card>
  );
}

/** The videos most words were saved from; pressing one shows its words
 * (`_SourcesCard`). */
function SourcesCard(props: {
  overview: BookOverview;
  fill: boolean;
  onVideo: (video: string) => void;
}) {
  const sources = () => props.overview.sources;
  const words = (n: number) => tr('{0} words', n);
  return (
    <Card title={tr('Where your words come from')} fill={props.fill}>
      <If when={sources().length === 0}>
        <Text class="text-muted-foreground" style={small}>
          {tr("Tap a word in a video's subtitles to save it.")}
        </Text>
      </If>
      <View>
        <Each of={sources()}>
          {source => (
            <Tap
              label={`${source().title || source().video}, ${words(source().words)}`}
              onPress={() => props.onVideo(source().video)}
            >
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.md,
                }}
              >
                <View style={{width: 112}}>
                  <VideoPicture video={source().video} />
                </View>
                <View style={{flex: 1, gap: space.xs}}>
                  <Text
                    class="text-foreground"
                    style={{
                      fontSize: type.body,
                      fontWeight: '600',
                      numberOfLines: 2,
                    }}
                  >
                    {source().title || source().video}
                  </Text>
                  <View
                    style={{
                      flexDirection: 'row',
                      alignItems: 'center',
                      gap: space.sm,
                    }}
                  >
                    <View style={{flex: 1}}>
                      <Meter
                        value={source().words / sources()[0].words}
                        height={4}
                      />
                    </View>
                    <Text class="text-muted-foreground" style={small}>
                      {words(source().words)}
                    </Text>
                  </View>
                </View>
              </View>
            </Tap>
          )}
        </Each>
      </View>
    </Card>
  );
}

/** The four cards, two and two beside each other where there is room
 * ([wide]). */
export function VocabularyOverview(props: {
  overview: BookOverview;
  wide: boolean;
  /** Shows the words of one language, or of one video, in the list. */
  onLanguage: (language: string) => void;
  onVideo: (video: string) => void;
}) {
  const pair = (first: JSX.Element, second: JSX.Element) => (
    <View style={{flexDirection: props.wide ? 'row' : 'column', gap: space.lg}}>
      <View style={{flex: props.wide ? 3 : undefined}}>{first}</View>
      <View style={{flex: props.wide ? 2 : undefined}}>{second}</View>
    </View>
  );
  return (
    <View style={{gap: space.lg}}>
      {pair(
        <TodayCard fill={props.wide} />,
        <StatesCard
          overview={props.overview}
          fill={props.wide}
          onLanguage={props.onLanguage}
        />,
      )}
      {pair(
        <ActivityCard overview={props.overview} fill={props.wide} />,
        <SourcesCard
          overview={props.overview}
          fill={props.wide}
          onVideo={props.onVideo}
        />,
      )}
    </View>
  );
}
