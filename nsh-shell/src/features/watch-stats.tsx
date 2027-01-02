import {Scroll, signal, Text, View} from 'nsh';
import {type WatchStats, WatchTime} from 'lumtub-native';
import {textGrowth} from '../app/form';
import {language, tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {recordHistory} from '../app/preferences';
import {tv} from '../app/tv';
import {flushWatchTime} from '../app/watch-time';
import {
  smoothWheel,
  Button,
  confirm,
  Grow,
  Meter,
  PageBar,
  Panel,
  Pressable,
  rests,
  space,
  tint,
  tip,
  type,
} from '../ui';

/** The days the statistics look back over. */
const SPAN = 30;
/** The days under one date of the chart; the last ends with today. */
const DATE_EVERY = 6;
/** From this width, more for larger text, the chart and the channels stand side by side. */
const PAIR_FROM = 900;
/** From this width, more for larger text, the four numbers stand in one row
 * with each on one line, else two by two; a TV has the width. */
const ROW_FROM = 860;
/** The least height of the bars; beside a longer list they grow with it. */
const CHART_LEAST = 168;

/** [seconds] as a duration, such as 1 h 5 min or 12 min (`watchDuration`). */
export function watchDuration(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  if (minutes < 1) return seconds > 0 ? tr('Under 1 min') : tr('0 min');
  if (minutes < 60) return tr('{0} min', minutes);
  const rest = minutes % 60;
  return rest === 0
    ? tr('{0} h', Math.floor(minutes / 60))
    : tr('{0} h {1} min', Math.floor(minutes / 60), rest);
}

/** Today in local time, as `YYYY-MM-DD`. */
function today(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}

/** One number of the page, large, with what it counts over it, and how it
 * changed beside that. */
function Figure(props: {
  label: string;
  value: string;
  change?: number | null;
  inRow: boolean;
}) {
  return (
    <View
      class="bg-calm rounded-(--radius-lg) border border-border"
      style={{
        flexGrow: 1,
        // Two of 40 % fill a line, a third goes to the next. A TV's row is
        // short: each number takes what it needs.
        flexBasis: !props.inRow ? '40%' : tv() ? 'auto' : 0,
        padding: space.lg,
        gap: space.xs,
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          justifyContent: 'space-between',
          columnGap: space.sm,
        }}
      >
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {props.label}
        </Text>
        <If when={props.change != null}>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr(
              'vs last week {0}',
              `${props.change! > 0 ? '+' : ''}${props.change}%`,
            )}
          </Text>
        </If>
      </View>
      <Text
        class="text-foreground"
        style={{
          fontSize: type.heading,
          fontWeight: '700',
          fontVariant: ['tabular-nums'],
        }}
      >
        {props.value}
      </Text>
    </View>
  );
}

/** Each day as a bar, today's in full colour, with the lengths of time at
 * its side and dates under it. */
function Days(props: {stats: WatchStats}) {
  const date = new Intl.DateTimeFormat(language(), {
    month: 'numeric',
    day: 'numeric',
  });
  const days = () => props.stats.days;
  const last = () => days().length - 1;
  const named = (day: string) => date.format(new Date(`${day}T12:00:00`));
  const said = (i: number) =>
    `${i === last() ? tr('Today') : named(days()[i].day)} · ${watchDuration(days()[i].seconds)}`;
  const dated = () =>
    days().flatMap((d, i) => ((i + 1) % DATE_EVERY === 0 ? [{i, d}] : []));
  const scale = () => props.stats.scale;
  return (
    <View
      style={{
        flexGrow: 1,
        flexDirection: 'row',
        gap: space.sm,
        paddingTop: space.sm,
      }}
    >
      <View style={{flex: 1, gap: space.sm}}>
        <View
          style={{flexGrow: 1, minHeight: CHART_LEAST, flexDirection: 'row'}}
        >
          <View
            style={{
              position: 'absolute',
              top: 0,
              bottom: 0,
              left: 0,
              right: 0,
              justifyContent: 'space-between',
            }}
          >
            <Each of={[0.12, 0.12, 0.3]}>
              {strength => (
                <View
                  style={{
                    height: 1,
                    backgroundColor: tint('foreground', strength()),
                  }}
                />
              )}
            </Each>
          </View>
          <Each of={days()}>
            {(day, i) => (
              <View
                tooltip={tip(said(i()))}
                onMouseEnter={rests}
                accessible
                accessibilityLabel={said(i())}
                style={{
                  flex: 1,
                  justifyContent: 'flex-end',
                  paddingHorizontal: 1.5,
                }}
              >
                <If when={day().seconds > 0}>
                  <Grow
                    style={{
                      height: `${Math.max(2, (day().seconds / scale()) * 100)}%`,
                      borderTopLeftRadius: 3,
                      borderTopRightRadius: 3,
                      backgroundColor: tint(
                        'primary',
                        i() === last() ? 1 : 0.42,
                      ),
                    }}
                  />
                </If>
              </View>
            )}
          </Each>
        </View>
        <View style={{flexDirection: 'row'}}>
          <Each of={dated()}>
            {at => (
              <Text
                class={
                  at().i === last() ? 'text-primary' : 'text-muted-foreground'
                }
                style={{
                  flex: 1,
                  textAlign: 'right',
                  fontSize: type.small,
                  fontWeight: at().i === last() ? '700' : '400',
                  numberOfLines: 1,
                }}
              >
                {at().i === last() ? tr('Today') : named(at().d.day)}
              </Text>
            )}
          </Each>
        </View>
      </View>
      <View style={{gap: space.sm}}>
        <View style={{flexGrow: 1, justifyContent: 'space-between'}}>
          <Each of={[1, 0.5, 0]}>
            {part => (
              // Each stands with its middle on its line.
              <View style={{height: 0, justifyContent: 'center'}}>
                <If when={part() * scale() > 0}>
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.small, numberOfLines: 1}}
                  >
                    {watchDuration(part() * scale())}
                  </Text>
                </If>
              </View>
            )}
          </Each>
        </View>
        {/* As tall as the dates beside it. */}
        <Text style={{fontSize: type.small}}> </Text>
      </View>
    </View>
  );
}

/** A channel watched much, its bar against the first one's; pressing it opens
 * the channel. */
function Channel(props: {channel: WatchStats['top'][number]; most: number}) {
  const name = () => props.channel.name || tr('Unknown channel');
  const time = () => watchDuration(props.channel.seconds);
  return (
    <Pressable
      look="tile"
      accessibilityLabel={`${name()}, ${time()}`}
      disabled={props.channel.key.startsWith('name:')}
      onPress={() =>
        navigate({
          name: 'channel',
          channel: {
            id: props.channel.key,
            name: props.channel.name,
            avatar: '',
            subscribers: '',
          },
        })
      }
      style={{padding: space.sm, gap: space.sm}}
    >
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
        <Text
          class="text-foreground"
          style={{flex: 1, fontSize: type.body, numberOfLines: 1}}
        >
          {name()}
        </Text>
        <Text
          class="text-foreground"
          style={{
            fontSize: type.body,
            fontWeight: '600',
            fontVariant: ['tabular-nums'],
          }}
        >
          {time()}
        </Text>
      </View>
      <Meter value={props.channel.seconds / props.most} height={4} />
    </Pressable>
  );
}

/** Watch statistics (lib/ui/pages/watch_stats_page.dart): how long videos played
 * today, in the last week and month, each day as a bar, and the channels
 * watched most. */
export function WatchStatsPage() {
  const stats = signal<WatchStats>(WatchTime.stats(today(), SPAN));
  void flushWatchTime().then(() => stats.set(WatchTime.stats(today(), SPAN)));
  const width = signal(0);
  const inRow = () => tv() || width() >= ROW_FROM * textGrowth();
  const pair = () => width() >= PAIR_FROM * textGrowth();
  const clear = async () => {
    const sure = await confirm(
      tr('Clear watch statistics?'),
      tr('The daily watch time kept on this computer will be deleted.'),
      tr('Clear'),
    );
    if (!sure) return;
    WatchTime.clear();
    stats.set(WatchTime.stats(today(), SPAN));
  };
  return (
    <View style={{flex: 1}} onLayout={e => width.set(e.bounds.size.width)}>
      <PageBar
        title={tr('Watch statistics')}
        trailing={
          <Button
            label={tr('Clear watch statistics')}
            icon="trash"
            iconOnly
            variant="bar"
            onPress={() => void clear()}
          />
        }
      />
      <Scroll
        smoothWheel={smoothWheel()}
        style={{flex: 1}}
        contentStyle={{
          padding: tv() ? space.xl : space.lg,
          paddingBottom: 40,
          gap: space.lg,
        }}
      >
        <If when={!recordHistory()}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, lineHeight: 20}}
          >
            {tr(
              'Record watch history is off, so new watch time is not counted.',
            )}
          </Text>
        </If>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}>
          <Figure
            label={tr('Today')}
            value={watchDuration(stats().today)}
            inRow={inRow()}
          />
          <Figure
            label={tr('Last 7 days')}
            value={watchDuration(stats().week)}
            change={stats().change}
            inRow={inRow()}
          />
          <Figure
            label={tr('Last 30 days')}
            value={watchDuration(stats().month)}
            inRow={inRow()}
          />
          <Figure
            label={tr('Daily average')}
            value={watchDuration(stats().average)}
            inRow={inRow()}
          />
        </View>
        <View
          style={{
            flexDirection: pair() ? 'row' : 'column',
            gap: space.lg,
          }}
        >
          <View style={{flex: pair() ? 3 : undefined}}>
            <Panel title={tr('Each day, last 30 days')} fill={pair()}>
              <Days stats={stats()} />
            </Panel>
          </View>
          <View style={{flex: pair() ? 2 : undefined}}>
            <Panel
              title={tr('Most watched channels, last 30 days')}
              fill={pair()}
            >
              <If when={stats().top.length === 0}>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.body, paddingVertical: space.sm}}
                >
                  {tr('Nothing recorded yet')}
                </Text>
              </If>
              <View style={{marginHorizontal: -space.sm}}>
                <Each of={stats().top}>
                  {channel => (
                    <Channel
                      channel={channel()}
                      most={stats().top[0]?.seconds || 1}
                    />
                  )}
                </Each>
              </View>
            </Panel>
          </View>
        </View>
      </Scroll>
    </View>
  );
}
