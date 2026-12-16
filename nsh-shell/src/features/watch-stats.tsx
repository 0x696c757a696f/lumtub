import {Scroll, signal, Text, View} from 'nsh';
import {AlertDialog, Button as BaseButton} from 'nsh/base';
import {type WatchStats, WatchTime} from 'lumtub-native';
import {tr} from '../app/l10n';
import {back, navigate} from '../app/nav';
import {recordHistory} from '../app/preferences';
import {flushWatchTime} from '../app/watch-time';
import {Button, space, type} from '../ui';

/** The days the statistics look back over. */
const SPAN = 30;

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

function Tile(props: {label: string; value: string}) {
  return (
    <View
      class="bg-muted rounded-(--radius-lg)"
      style={{width: 160, padding: space.md, gap: space.xs}}
    >
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {props.label}
      </Text>
      <Text class="text-foreground" style={{fontSize: 18, fontWeight: '600'}}>
        {props.value}
      </Text>
    </View>
  );
}

/** 观看统计 (lib/ui/pages/watch_stats_page.dart): how long videos played
 * today, in the last week and month, each day as a bar, and the channels
 * watched most. */
export function WatchStatsPage() {
  flushWatchTime();
  const stats = signal<WatchStats>(WatchTime.stats(today(), SPAN));
  const clear = async () => {
    const answer = await AlertDialog.show({
      title: tr('Clear watch statistics?'),
      description: tr(
        'The daily watch time kept on this computer will be deleted.',
      ),
      actions: [
        {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
        {id: 'clear', label: tr('Clear'), role: 'destructive'},
      ],
      closeOnEscape: true,
    });
    if (answer.action !== 'clear') return;
    WatchTime.clear();
    stats.set(WatchTime.stats(today(), SPAN));
  };
  const most = () => Math.max(0, ...stats().days.map(d => d.seconds));
  return (
    <View style={{flex: 1}}>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.sm,
          padding: space.sm,
        }}
      >
        <Button
          label={tr('Back')}
          icon="arrowLeft"
          iconOnly
          variant="ghost"
          onPress={() => back()}
        />
        <Text
          role="header"
          class="text-foreground"
          style={{flex: 1, fontSize: type.title, fontWeight: '600'}}
        >
          {tr('Watch statistics')}
        </Text>
        <Button
          label={tr('Clear watch statistics')}
          icon="trash"
          iconOnly
          variant="ghost"
          onPress={() => void clear()}
        />
      </View>
      <Scroll
        style={{flex: 1}}
        contentStyle={{
          paddingHorizontal: space.lg,
          paddingTop: space.sm,
          paddingBottom: 40,
          gap: space.md,
        }}
      >
        <If when={!recordHistory()}>
          <Text class="text-muted-foreground">
            {tr(
              'Record watch history is off, so new watch time is not counted.',
            )}
          </Text>
        </If>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}>
          <Tile label={tr('Today')} value={watchDuration(stats().today)} />
          <Tile label={tr('Last 7 days')} value={watchDuration(stats().week)} />
          <Tile
            label={tr('Last 30 days')}
            value={watchDuration(stats().month)}
          />
          <Tile
            label={tr('Daily average')}
            value={watchDuration(stats().average)}
          />
        </View>
        <Text
          role="header"
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '600', paddingTop: space.md}}
        >
          {tr('Each day, last 30 days')}
        </Text>
        <View
          style={{height: 140, flexDirection: 'row', alignItems: 'flex-end'}}
        >
          <Each of={stats().days}>
            {day => (
              <View
                tooltip={`${day().day.slice(5)} · ${watchDuration(day().seconds)}`}
                accessibilityLabel={`${day().day.slice(5)} · ${watchDuration(day().seconds)}`}
                style={{
                  flex: 1,
                  height: '100%',
                  justifyContent: 'flex-end',
                  paddingHorizontal: 1.5,
                }}
              >
                <View
                  class={day().seconds === 0 ? 'bg-muted' : 'bg-primary'}
                  style={{
                    height: `${(most() === 0 ? 0.02 : Math.max(0.02, day().seconds / most())) * 100}%`,
                    borderTopLeftRadius: 2,
                    borderTopRightRadius: 2,
                  }}
                />
              </View>
            )}
          </Each>
        </View>
        <Text
          role="header"
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '600', paddingTop: space.md}}
        >
          {tr('Most watched channels, last 30 days')}
        </Text>
        <If when={stats().top.length === 0}>
          <Text
            class="text-muted-foreground"
            style={{paddingVertical: space.lg}}
          >
            {tr('Nothing recorded yet')}
          </Text>
        </If>
        <Each of={stats().top}>
          {channel => (
            <BaseButton
              accessibilityLabel={`${channel().name || tr('Unknown channel')}, ${watchDuration(channel().seconds)}`}
              disabled={channel().key.startsWith('name:')}
              onPress={() =>
                navigate({
                  name: 'channel',
                  channel: {
                    id: channel().key,
                    name: channel().name,
                    avatar: '',
                    subscribers: '',
                  },
                })
              }
              class="rounded-(--radius-lg) hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
              style={{padding: space.xs, gap: space.xs}}
            >
              <View style={{flexDirection: 'row'}}>
                <Text
                  class="text-foreground"
                  style={{flex: 1, numberOfLines: 1}}
                >
                  {channel().name || tr('Unknown channel')}
                </Text>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {watchDuration(channel().seconds)}
                </Text>
              </View>
              <View
                class="bg-muted"
                style={{height: 4, borderRadius: 2, overflow: 'hidden'}}
              >
                <View
                  class="bg-primary"
                  style={{
                    height: 4,
                    width: `${(stats().top[0].seconds === 0 ? 0 : channel().seconds / stats().top[0].seconds) * 100}%`,
                  }}
                />
              </View>
            </BaseButton>
          )}
        </Each>
      </Scroll>
    </View>
  );
}
