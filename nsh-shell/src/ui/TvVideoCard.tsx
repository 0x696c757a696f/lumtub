import {Image, signal, Text, token, View} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {skinSurface} from './Surface';
import {moving, space, type} from './tokens';
import {WithVideoMenu} from './VideoMenu';
import {MembersBadge, statusOf} from './VideoBadges';
import {WatchedBar} from './WatchedBar';
import {tr} from '../app/l10n';
import {thumbnailFor, titleFor} from '../app/dearrow';
import {translatedTitle} from '../app/titles';
import {tvStop, TV} from '../app/tv';
import {age, readReason} from './VideoCard';
import {spokenTitle, TitleText} from './TitleText';
import {tint} from './colors';

/** The video whose card has the remote's focus, for the details above the
 * home page's rows (`tvFocusedVideo`). */
export const tvFocusedVideo = signal<VideoSummary | null>(null);

/** The video opened last from a card: coming back, its card takes the
 * remote's focus again (`ReturnFocus.video`). */
let returnTo = '';

/** The height of a TV card [width] wide: the picture, two lines of title
 * and one of channel, as `TvVideoCard.heightFor` counts them. */
export function tvCardHeight(width: number): number {
  return (width * 9) / 16 + space.sm + 2 * 20 * TV.text + 16 * TV.text;
}

/** A video card for the remote (lib/ui/tv/tv_video_card.dart): the
 * picture, its title on two lines and the channel, nothing else to reach
 * inside it. The focused card grows and gets a ring in the text colour;
 * OK opens it when let go, OK held or the Menu key opens its menu. Cards
 * of one [group] (a row) give the focus back to the one left last. */
export function TvVideoCard(props: {
  video: VideoSummary;
  width: number;
  group: string;
  onOpen: (video: VideoSummary) => void;
  reason?: string;
  watched?: string;
}) {
  const translation = translatedTitle(
    () => titleFor(props.video),
    () => props.video,
  );
  const stop = tvStop({
    group: props.group,
    key: `${props.group}|${props.video.id}`,
    onFocused: () => tvFocusedVideo.set(props.video),
  });
  const menu = signal(false);
  const open = () => {
    returnTo = props.video.id;
    props.onOpen(props.video);
  };
  if (returnTo === props.video.id) {
    returnTo = '';
    setTimeout(stop.focus, 0);
  }
  let hold: ReturnType<typeof setTimeout> | undefined;
  /** The skin's card surface, lit in its focused look. */
  const look = skinSurface(() => (stop.focused() ? 'card:focused' : 'card'));
  const pad = () => token('card-padding');
  const inner = () => Math.max(0, props.width - pad() * 2);
  const badge = () => statusOf(props.video) || props.video.length;
  return (
    <WithVideoMenu
      video={props.video}
      width={props.width}
      onOpen={() => props.onOpen(props.video)}
      open={menu()}
      onOpenChange={open => menu.set(open)}
    >
      <View
        {...stop.props}
        role="button"
        accessibilityLabel={[
          spokenTitle(titleFor(props.video), translation()),
          readReason(props.reason)?.text ?? '',
          props.video.channel,
          age(props.video),
          badge(),
          props.video.members ? tr('Members only') : '',
          props.watched ? tr('Watched {0}', props.watched) : '',
        ]
          .filter(part => part)
          .join(', ')}
        onPress={open}
        captureKeys={['enter']}
        onKeyDown={e => {
          if (e.key === 'ContextMenu') menu.set(true);
          if (e.key !== 'Enter' || e.repeat) return;
          clearTimeout(hold);
          hold = setTimeout(() => {
            hold = undefined;
            menu.set(true);
          }, TV.holdForMenu);
        }}
        onKeyUp={e => {
          if (e.key !== 'Enter' || hold === undefined) return;
          clearTimeout(hold);
          hold = undefined;
          if (!e.cancelled) open();
        }}
        onLayout={e => look.measure(e.bounds.size.width, e.bounds.size.height)}
        class={moving('transition-transform duration-200')}
        style={{
          width: props.width,
          padding: pad(),
          gap: space.sm,
          borderRadius: token('radius-lg'),
          transform: [{scale: stop.focused() ? TV.focusScale : 1}],
          ...look.style(),
        }}
      >
        {look.layer()}
        <View
          testID={stop.focused() ? 'tv-focus' : undefined}
          class="bg-muted rounded-(--radius-thumbnail)"
          style={{
            width: inner(),
            height: (inner() * 9) / 16,
            overflow: 'hidden',
            borderWidth: stop.focused() ? TV.focusBorder : 0,
            borderColor: token('foreground'),
          }}
        >
          <Image
            src={thumbnailFor(props.video)}
            accessible={false}
            style={{
              position: 'absolute',
              width: '100%',
              height: '100%',
              objectFit: 'cover',
            }}
          />
          <WatchedBar id={props.video.id} />
          <If when={props.video.members}>
            <MembersBadge top />
          </If>
          <If when={badge()}>
            <View
              style={{
                position: 'absolute',
                right: space.sm,
                bottom: space.sm,
                borderRadius: 4,
                paddingHorizontal: 4,
                paddingVertical: 1,
                backgroundColor: props.video.live
                  ? tint('live')
                  : tint('video', 0.8),
              }}
            >
              <Text
                class="font-mono"
                style={{
                  color: tint('on-video'),
                  fontSize: type.caption,
                  fontWeight: '600',
                  fontVariant: ['tabular-nums'],
                }}
              >
                {badge()}
              </Text>
            </View>
          </If>
        </View>
        <View style={{paddingHorizontal: 2}}>
          <TitleText
            text={titleFor(props.video)}
            translation={translation()}
            lines={2}
            look={{
              fontSize: type.body,
              lineHeight: 20,
              fontWeight: stop.focused() ? '600' : '500',
            }}
          />
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, lineHeight: 16, numberOfLines: 1}}
          >
            {props.video.channel || tr('YouTube')}
          </Text>
        </View>
      </View>
    </WithVideoMenu>
  );
}
