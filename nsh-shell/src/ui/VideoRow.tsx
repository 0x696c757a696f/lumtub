import {Image, Text, View, type ViewRef} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {Button} from './Button';
import {DurationBadge} from './DurationBadge';
import {pressScale} from './press-scale';
import {duration, pressMotion, space, STATE_LAYER, type} from './tokens';
import {RippleButton} from './Ripple';
import {WithVideoMenu} from './VideoMenu';
import {MembersBadge, spokenFacts, statusOf} from './VideoBadges';
import {WatchedBar} from './WatchedBar';
import {openFrom} from '../app/stage';
import {tr} from '../app/l10n';
import {age, audience, readReason, ReasonTag, WatchedLine} from './VideoCard';
import {thumbnailFor, titleFor} from '../app/dearrow';
import {translatedTitle} from '../app/titles';
import {withFacts} from '../app/video-facts';
import {spokenTitle, TitleText} from './TitleText';

/** The width of a row's picture, in points (16:9): a list's, and the one
 * beside a video (`CompactVideoTile`). */
const PICTURE = 168;
const SMALL_PICTURE = 152;

/**
 * A video as one row of a list (lib/ui/video_card.dart `VideoRow`): a
 * small picture, or none [text] only, the title, the channel and details;
 * pressing it opens the video. Fewer and smaller pictures than the grid,
 * so long lists scroll lighter.
 */
export function VideoRow(props: {
  video: VideoSummary;
  onOpen: (video: VideoSummary) => void;
  text?: boolean;
  /** The smaller row of a video's related list. */
  small?: boolean;
  /** Why the home feed shows it, as [VideoCard]'s. */
  reason?: string;
  watched?: string;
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
  const picture = () => (props.small ? SMALL_PICTURE : PICTURE);
  const fine = () => (props.small ? type.caption : type.body);
  const why = () => readReason(props.reason);
  const status = () => statusOf(video());
  const details = () =>
    [
      status(),
      audience(video()),
      age(video()),
      props.text && !status() ? video().length : '',
    ]
      .filter(part => part)
      .join(' · ');
  const press = pressScale();
  let thumbnail: ViewRef | undefined;
  const open = () => {
    openFrom(thumbnail, () => props.onOpen(video()));
  };
  return (
    <WithVideoMenu
      video={video()}
      onOpen={open}
      onRemove={props.onRemove}
      removeLabel={props.removeLabel}
    >
      <View
        class={`group ${press.class()}`}
        style={{flexDirection: 'row', alignItems: 'center'}}
      >
        <RippleButton
          accessibilityLabel={[
            spokenTitle(titleFor(video()), translation()),
            why()?.text ?? '',
            ...spokenFacts(video()),
            video().channel,
            details(),
            props.watched ? tr('Watched {0}', props.watched) : '',
          ]
            .filter(part => part)
            .join(', ')}
          onPress={open}
          onPressDown={press.down}
          onPressUp={press.up}
          class={`rounded-(--radius-lg) ${STATE_LAYER} ${pressMotion()} focus-visible:ring-2 focus-visible:ring-ring`}
          style={{
            flex: 1,
            flexDirection: 'row',
            gap: props.small ? space.sm : space.md,
            padding: props.small ? space.xs : space.sm,
            alignItems: 'flex-start',
          }}
        >
          <If when={props.number}>
            <View
              style={{
                width: 28,
                height: props.text ? 20 : (picture() * 9) / 16,
                justifyContent: 'center',
                alignItems: 'center',
              }}
            >
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption, numberOfLines: 1}}
              >
                {String(props.number)}
              </Text>
            </View>
          </If>
          <If when={!props.text}>
            <View
              ref={(view: ViewRef) => (thumbnail = view)}
              class="bg-muted rounded-(--radius-thumbnail)"
              style={{
                width: picture(),
                height: (picture() * 9) / 16,
                overflow: 'hidden',
              }}
            >
              <Image
                src={thumbnailFor(video())}
                accessible={false}
                fadeDuration={duration('normal')}
                style={{width: '100%', height: '100%', objectFit: 'cover'}}
              />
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
              <WatchedBar id={video().id} />
            </View>
          </If>
          <View
            style={{
              flex: 1,
              gap: props.small ? 2 : space.xs,
              paddingTop: props.small ? 0 : 2,
            }}
          >
            <TitleText
              text={titleFor(video())}
              translation={translation()}
              lines={props.text ? 1 : 2}
              look={
                props.small
                  ? {fontSize: type.caption, lineHeight: 16, fontWeight: '500'}
                  : {fontSize: type.title, fontWeight: '600'}
              }
            />
            <If when={!props.text && video().channel}>
              <Text
                class="text-muted-foreground"
                style={{fontSize: fine(), numberOfLines: 1}}
              >
                {video().channel}
              </Text>
            </If>
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.xs,
              }}
            >
              <If when={why()}>
                {reason => <ReasonTag label={reason().label} />}
              </If>
              <Text
                class={video().live ? 'text-primary' : 'text-muted-foreground'}
                style={{
                  flexShrink: 1,
                  fontSize: type.caption,
                  numberOfLines: 1,
                }}
              >
                {props.text
                  ? [video().channel, details()]
                      .filter(part => part)
                      .join(' · ')
                  : details()}
              </Text>
            </View>
            <If when={props.watched}>
              {when => <WatchedLine when={when()} />}
            </If>
          </View>
        </RippleButton>
        <If when={props.onRemove}>
          {remove => (
            <View class="opacity-0 group-hover:opacity-100 focus-within:opacity-100">
              <Button
                label={props.removeLabel ?? tr('Remove')}
                icon="x"
                iconOnly
                variant="ghost"
                size="sm"
                onPress={() => remove()(video())}
              />
            </View>
          )}
        </If>
      </View>
    </WithVideoMenu>
  );
}
