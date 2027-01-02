import {
  fontScale,
  type PressEvent,
  Text,
  View,
  type ViewRef,
  windowSize,
} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {type ColorRole, tint} from './colors';
import {DifficultyBadge} from './DifficultyBadge';
import {DurationBadge} from './DurationBadge';
import {heldOk} from './held-ok';
import {pressScale} from './press-scale';
import {pressMotion, space, STATE_LAYER, type} from './tokens';
import {RippleButton} from './Ripple';
import {WithTvVideoMenu, WithVideoMenu} from './VideoMenu';
import {MembersBadge, spokenFacts, statusOf} from './VideoBadges';
import {WatchedBar} from './WatchedBar';
import {openFrom} from '../app/stage';
import {tr} from '../app/l10n';
import {
  age,
  audience,
  lead,
  PlaylistStrip,
  readReason,
  ReasonTag,
  WatchedLine,
} from './VideoCard';
import {startOf} from '../app/schedule';
import {titleFor} from '../app/dearrow';
import {Thumbnail} from './Thumbnail';
import {translatedTitle} from '../app/titles';
import {tv} from '../app/tv';
import {withFacts} from '../app/video-facts';
import {spokenTitle, TitleText} from './TitleText';

/** The width of a row's picture, in points (16:9): a list's, and the one
 * beside a video. */
const PICTURE = 168;
const SMALL_PICTURE = 152;
/** The same in a window narrower than this, where the views and the age need
 * the room beside it. */
const NARROW = {window: 400, picture: 120};
/** The height of a row of text only, and of the line a small row's facts
 * take. */
const TEXT_ROW = 60;
const FACT_LINE = 17;

/** The height of a [small] row: its picture's, or with larger text that of
 * the title's two lines and the facts under it. */
export function smallRowHeight(): number {
  const words = (2 * 16 + 2 * FACT_LINE) * fontScale() + space.xs;
  return Math.max((SMALL_PICTURE * 9) / 16, words) + 2 * space.xs;
}

/** A line of a video's facts, or a word of it in a [tone] of its own. */
function Fact(props: {text: string; tone?: ColorRole; strong?: boolean}) {
  return (
    <Text
      class="text-muted-foreground"
      style={{
        color: props.tone && tint(props.tone),
        flexShrink: 1,
        fontSize: type.caption,
        lineHeight: FACT_LINE,
        fontWeight: props.strong ? '600' : '400',
        numberOfLines: 1,
      }}
    >
      {props.text}
    </Text>
  );
}

/**
 * A video as one row of a list (lib/ui/video_card.dart `VideoRow`): a
 * small picture, or none ([text] only), the title, the channel and facts;
 * pressing it opens the video. [small], it is the tile beside a video and
 * in the play queue (`CompactVideoTile`).
 */
export function VideoRow(props: {
  video: VideoSummary;
  onOpen: (video: VideoSummary) => void;
  text?: boolean;
  small?: boolean;
  /** Why the home feed shows it, as [VideoCard]'s. */
  reason?: string;
  watched?: string;
  /** Its menu's entry that takes the video off its list. */
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
  /** Its place in a playlist, before the row. */
  number?: number;
}) {
  const video = withFacts(() => props.video);
  const translation = translatedTitle(
    () => titleFor(video()),
    () => video(),
  );
  const picture = () =>
    !props.small
      ? PICTURE
      : windowSize().width < NARROW.window
        ? NARROW.picture
        : SMALL_PICTURE;
  const corner = () =>
    props.small ? 'rounded-(--radius-lg)' : 'rounded-(--radius)';
  const why = () => readReason(props.reason);
  const status = () => statusOf(video());
  const join = (...parts: string[]) => parts.filter(part => part).join(' · ');
  const facts = () => join(audience(video()), age(video()));
  const starts = () => {
    const at = video().starts;
    return at == null ? '' : tr('Starts {0}', startOf(at));
  };
  const press = pressScale();
  let thumbnail: ViewRef | undefined;
  let row: ViewRef | undefined;
  const open = () => {
    openFrom(thumbnail, () => props.onOpen(video()));
  };
  const ok = tv() ? heldOk(open) : undefined;
  const line = (hold?: (e: PressEvent) => void) => (
    <View {...ok?.keys} class={press.class()}>
      <RippleButton
        accessibilityLabel={[
          spokenTitle(titleFor(video()), translation()),
          why()?.text ?? '',
          video().kind === 'playlist' ? tr('Playlist') : '',
          ...spokenFacts(video()),
          video().channel,
          facts(),
          props.watched ? tr('Watched {0}', props.watched) : '',
        ]
          .filter(part => part)
          .join(', ')}
        ref={(view: ViewRef) => (row = view)}
        onPress={open}
        onLongPress={hold}
        onPressDown={press.down}
        onPressUp={press.up}
        class={`${corner()} ${STATE_LAYER} ${pressMotion()} focus-visible:ring-2 focus-visible:ring-ring`}
        style={{
          flexDirection: 'row',
          gap: props.small ? space.sm : space.md,
          minHeight: props.text ? TEXT_ROW : undefined,
          paddingHorizontal: space.xs,
          paddingVertical: props.small ? space.xs : space.sm,
          alignItems: 'flex-start',
        }}
      >
        <If when={props.number}>
          <View
            style={{
              width: 28,
              marginRight: -space.md,
              height: props.text ? 20 : (picture() * 9) / 16,
              justifyContent: 'center',
              alignItems: 'center',
            }}
          >
            <Text
              class="text-muted-foreground"
              style={{
                fontSize: type.caption,
                fontVariant: ['tabular-nums'],
                numberOfLines: 1,
              }}
            >
              {String(props.number)}
            </Text>
          </View>
        </If>
        <If when={!props.text}>
          <View
            ref={(view: ViewRef) => (thumbnail = view)}
            class={`bg-raised ${corner()}`}
            style={{
              width: picture(),
              height: (picture() * 9) / 16,
              overflow: 'hidden',
            }}
          >
            <Thumbnail video={video()} small />
            <If when={video().kind === 'playlist'}>
              <PlaylistStrip video={video()} narrow />
            </If>
            <If when={status() || video().length}>
              <DurationBadge
                label={status() || video().length}
                live={video().live}
                right={4}
                bottom={4}
              />
            </If>
            <If when={video().members}>
              <MembersBadge />
            </If>
            <DifficultyBadge id={video().id} inset={4} />
            <WatchedBar id={video().id} />
          </View>
        </If>
        <View style={{flex: 1, gap: space.xs}}>
          <TitleText
            text={titleFor(video())}
            translation={translation()}
            lines={props.text ? 1 : 2}
            look={{
              fontSize: props.small ? type.caption : type.body,
              lineHeight: props.small ? 16 : 19,
              fontWeight: '500',
            }}
          />
          <View>
            <If
              when={props.small}
              else={
                <>
                  <If when={props.text ? '' : lead(video())}>
                    {text => <Fact text={text()} />}
                  </If>
                  <View
                    style={{
                      flexDirection: 'row',
                      alignItems: 'center',
                      gap: space.sm,
                    }}
                  >
                    <If when={props.text ? status() : ''}>
                      {text => (
                        <Fact
                          strong
                          text={text()}
                          tone={video().live ? 'live' : 'primary'}
                        />
                      )}
                    </If>
                    <If when={props.text && video().members}>
                      <Fact strong text={tr('Members only')} tone="members" />
                    </If>
                    <If when={why()}>
                      {reason => (
                        <ReasonTag label={reason().label} tip={reason().text} />
                      )}
                    </If>
                    <Fact
                      text={
                        props.text
                          ? join(
                              lead(video()),
                              facts(),
                              status() ? '' : video().length,
                            )
                          : facts()
                      }
                    />
                  </View>
                </>
              }
            >
              <If when={starts()}>
                {text => <Fact text={text()} tone="primary" />}
              </If>
              <Fact text={video().channel || tr('YouTube')} />
              <If when={facts()}>{text => <Fact text={text()} />}</If>
            </If>
          </View>
          <If when={props.watched}>{when => <WatchedLine when={when()} />}</If>
        </View>
      </RippleButton>
    </View>
  );
  return ok ? (
    <WithTvVideoMenu
      video={video()}
      onOpen={open}
      onRemove={props.onRemove}
      removeLabel={props.removeLabel}
      open={ok.menu()}
      onOpenChange={open => ok.menu.set(open)}
      disabled={video().kind === 'playlist'}
    >
      {line()}
    </WithTvVideoMenu>
  ) : (
    <WithVideoMenu
      video={video()}
      disabled={video().kind === 'playlist'}
      onOpen={open}
      onRemove={props.onRemove}
      removeLabel={props.removeLabel}
      returnFocus={() => row?.focus()}
    >
      {line}
    </WithVideoMenu>
  );
}
