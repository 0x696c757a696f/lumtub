import {effect, Image, lifecycle, signal, Text, View} from 'nsh';
import {isPhone} from '../app/form';
import {lowResource} from '../app/looks';
import {tr} from '../app/l10n';
import {startOf, startsIn} from '../app/schedule';
import {Button, Icon, space, Spinner, tint, type} from '../ui';
import {PictureWarmth} from '../ui/PictureWarmth';

/** Covers the player while a live stream or premiere has not started: its
 * thumbnail, when it starts and a countdown (lib/ui/upcoming_card.dart
 * `UpcomingCard`). The watch page opens the video again by itself;
 * [onRetry] does it now. */
export function UpcomingCard(props: {
  thumbnail: string;
  /** When it is scheduled to start, in seconds since 1970, when known. */
  start?: number;
  /** In the mini player: only that it is to come, a phone's by its mark. */
  mini?: boolean;
  onRetry: () => void;
}) {
  const now = signal(Date.now() / 1000);
  // No ticking while the window is not visible; it catches up on return.
  effect(() => {
    if (lifecycle() === 'background') return;
    now.set(Date.now() / 1000);
    const tick = setInterval(() => now.set(Date.now() / 1000), 1000);
    return () => clearInterval(tick);
  });
  const left = () => (props.start == null ? undefined : props.start - now());
  /** A minute past its time and still not begun. */
  const late = () => (left() ?? 0) < -60;
  return (
    <View
      style={{
        width: '100%',
        height: '100%',
        alignItems: 'center',
        justifyContent: 'center',
        overflow: 'hidden',
        backgroundColor: tint('video'),
      }}
    >
      <Image
        src={props.thumbnail}
        accessible={false}
        class={lowResource() ? '' : 'blur-xl'}
        style={{
          position: 'absolute',
          width: '100%',
          height: '100%',
          objectFit: 'cover',
        }}
      />
      <PictureWarmth />
      <View
        accessible={false}
        style={{
          position: 'absolute',
          width: '100%',
          height: '100%',
          backgroundImage: `linear-gradient(to bottom, ${tint('video', 0.6)}, ${tint('video', 0.8)})`,
        }}
      />
      <View style={{alignItems: 'center', gap: space.md, padding: space.sm}}>
        <View
          class="rounded-(--radius)"
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.xs,
            paddingHorizontal: space.md,
            paddingVertical: space.xs,
            backgroundColor: tint('live'),
          }}
        >
          <Icon name="broadcast" size={16} tone="on-video" />
          <If when={!(props.mini && isPhone())}>
            <Text
              style={{
                color: tint('on-video'),
                fontSize: type.caption,
                fontWeight: '600',
              }}
            >
              {tr('Upcoming live')}
            </Text>
          </If>
        </View>
        <If when={!props.mini}>
          <View style={{alignItems: 'center', gap: space.sm}}>
            <Text
              role="timer"
              style={{
                color: tint('on-video'),
                fontSize: 30,
                fontWeight: '700',
                fontVariant: ['tabular-nums'],
              }}
            >
              {late() ? tr('Starting soon') : startsIn(left())}
            </Text>
            <If when={props.start}>
              {start => (
                <Text
                  style={{color: tint('on-video', 0.87), fontSize: type.body}}
                >
                  {late()
                    ? tr(
                        'Scheduled for {0}, waiting for the stream to begin',
                        startOf(start()),
                      )
                    : tr('Starts {0}', startOf(start()))}
                </Text>
              )}
            </If>
          </View>
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.sm,
              marginTop: space.sm,
            }}
          >
            <Spinner size={14} />
            <Text
              style={{color: tint('on-video', 0.67), fontSize: type.caption}}
            >
              {tr('Plays as soon as it begins')}
            </Text>
            <Button
              label={tr('Try now')}
              variant="video"
              size="sm"
              onPress={props.onRetry}
            />
          </View>
        </If>
      </View>
    </View>
  );
}
