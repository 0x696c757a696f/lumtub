import {DurationBadge} from './DurationBadge';
import {signal, Text, token, View, type ViewRef} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {heldOk} from './held-ok';
import {skinSurface} from './Surface';
import {moving, space, type} from './tokens';
import {Thumbnail} from './Thumbnail';
import {WithTvVideoMenu} from './VideoMenu';
import {MembersBadge, statusOf} from './VideoBadges';
import {WatchedBar} from './WatchedBar';
import {openFrom} from '../app/stage';
import {tr} from '../app/l10n';
import {titleFor} from '../app/dearrow';
import {translatedTitle} from '../app/titles';
import {tvStop, TV} from '../app/tv';
import {withFacts} from '../app/video-facts';
import {age, audience, PlaylistStrip, readReason} from './VideoCard';
import {spokenTitle, TitleText} from './TitleText';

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
  /** The menu's entry that takes the video off its list. */
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
}) {
  const video = withFacts(() => props.video);
  const translation = translatedTitle(
    () => titleFor(video()),
    () => video(),
  );
  const stop = tvStop({
    group: props.group,
    content: true,
    key: `${props.group}|${video().id}`,
    onFocused: () => tvFocusedVideo.set(video()),
  });
  let thumbnail: ViewRef | undefined;
  const open = () => {
    returnTo = video().id;
    openFrom(thumbnail, () => props.onOpen(video()));
  };
  if (returnTo === video().id) {
    returnTo = '';
    setTimeout(stop.focus, 0);
  }
  const ok = heldOk(open);
  /** OK is down on it, while the remote is still there. */
  const sunk = () => ok.held() && stop.focused();
  /** The skin's card surface, lit in its focused look. */
  const look = skinSurface(() => (stop.focused() ? 'card:focused' : 'card'));
  const pad = () => token('card-padding');
  const inner = () => Math.max(0, props.width - pad() * 2);
  const badge = () => statusOf(video()) || video().length;
  return (
    <WithTvVideoMenu
      video={video()}
      width={props.width}
      onOpen={open}
      onRemove={props.onRemove}
      removeLabel={props.removeLabel}
      open={ok.menu()}
      onOpenChange={open => ok.menu.set(open)}
      disabled={video().kind === 'playlist'}
    >
      <View
        {...stop.props}
        {...ok.keys}
        role="button"
        accessibilityLabel={[
          spokenTitle(titleFor(video()), translation()),
          readReason(props.reason)?.text ?? '',
          video().kind === 'playlist' ? tr('Playlist') : '',
          video().channel,
          video().kind === 'playlist' ? audience(video()) : '',
          age(video()),
          badge(),
          video().members ? tr('Members only') : '',
          props.watched ? tr('Watched {0}', props.watched) : '',
        ]
          .filter(part => part)
          .join(', ')}
        onPress={open}
        onLayout={e => look.measure(e.bounds.size.width, e.bounds.size.height)}
        class={moving('transition-transform duration-200')}
        style={{
          width: props.width,
          padding: pad(),
          gap: space.sm,
          borderRadius: token('radius-lg'),
          // Held, the card sinks back to its own size and dims (docs/TV.md
          // section 2, pressed).
          transform: [{scale: stop.focused() && !sunk() ? TV.focusScale : 1}],
          opacity: sunk() ? TV.pressOpacity : 1,
          ...look.style(),
        }}
      >
        {look.layer(token('radius-lg'))}
        <View
          testID={stop.focused() ? 'tv-focus' : undefined}
          ref={(view: ViewRef) => (thumbnail = view)}
          class="bg-raised rounded-(--radius-thumbnail)"
          style={{
            width: inner(),
            height: (inner() * 9) / 16,
            overflow: 'hidden',
            borderWidth: stop.focused() ? TV.focusBorder : 0,
            borderColor: token('foreground'),
          }}
        >
          <Thumbnail video={video()} />
          <If
            when={video().kind === 'playlist'}
            else={<WatchedBar id={video().id} />}
          >
            <PlaylistStrip video={video()} />
          </If>
          <If when={video().members}>
            <MembersBadge top />
          </If>
          <If when={badge()}>
            <DurationBadge
              label={badge()}
              live={video().live}
              right={space.sm}
              bottom={space.sm}
            />
          </If>
        </View>
        <View style={{paddingHorizontal: 2}}>
          <TitleText
            text={titleFor(video())}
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
            {video().kind === 'playlist'
              ? video().channel
                ? tr('{0} · Playlist', video().channel)
                : tr('Playlist')
              : video().channel || tr('YouTube')}
          </Text>
        </View>
      </View>
    </WithTvVideoMenu>
  );
}
