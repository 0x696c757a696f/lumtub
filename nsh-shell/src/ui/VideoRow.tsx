import {Image, Text, View} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import type {VideoSummary} from 'lumtub-native';
import {Button} from './Button';
import {space, STATE_LAYER, type} from './tokens';
import {WithVideoMenu} from './VideoMenu';
import {MembersBadge, spokenFacts, statusOf} from './VideoBadges';
import {WatchedBar} from './WatchedBar';
import {tr} from '../app/l10n';
import {age, audience, readReason, ReasonTag, WatchedLine} from './VideoCard';
import {thumbnailFor, titleFor} from '../app/dearrow';
import {translatedTitle} from '../app/titles';
import {spokenTitle, TitleText} from './TitleText';
import {tint} from './colors';

/** The width of a row's picture, in points (16:9). */
const PICTURE = 168;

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
  /** Why the home feed shows it, as [VideoCard]'s. */
  reason?: string;
  watched?: string;
  onRemove?: (video: VideoSummary) => void;
  removeLabel?: string;
}) {
  const translation = translatedTitle(
    () => titleFor(props.video),
    () => props.video,
  );
  const why = () => readReason(props.reason);
  const status = () => statusOf(props.video);
  const details = () =>
    [
      status(),
      audience(props.video),
      age(props.video),
      props.text && !status() ? props.video.length : '',
    ]
      .filter(part => part)
      .join(' · ');
  return (
    <WithVideoMenu video={props.video} onOpen={() => props.onOpen(props.video)}>
      <View class="group" style={{flexDirection: 'row', alignItems: 'center'}}>
        <BaseButton
          accessibilityLabel={[
            spokenTitle(titleFor(props.video), translation()),
            why()?.text ?? '',
            ...spokenFacts(props.video),
            props.video.channel,
            details(),
            props.watched ? tr('Watched {0}', props.watched) : '',
          ]
            .filter(part => part)
            .join(', ')}
          onPress={() => props.onOpen(props.video)}
          class={`rounded-(--radius-lg) ${STATE_LAYER} focus-visible:ring-2 focus-visible:ring-ring`}
          style={{
            flex: 1,
            flexDirection: 'row',
            gap: space.md,
            padding: space.sm,
            alignItems: 'flex-start',
          }}
        >
          <If when={!props.text}>
            <View
              class="bg-muted rounded-(--radius-thumbnail)"
              style={{
                width: PICTURE,
                height: (PICTURE * 9) / 16,
                overflow: 'hidden',
              }}
            >
              <Image
                src={thumbnailFor(props.video)}
                accessible={false}
                style={{width: '100%', height: '100%', objectFit: 'cover'}}
              />
              <If when={status() || props.video.length}>
                <Text
                  class="text-on-video rounded-sm"
                  style={{
                    position: 'absolute',
                    right: 4,
                    bottom: 4,
                    paddingHorizontal: 4,
                    fontSize: type.small,
                    backgroundColor: props.video.live
                      ? tint('live')
                      : tint('video', 0.75),
                  }}
                >
                  {status() || props.video.length}
                </Text>
              </If>
              <If when={props.video.members}>
                <MembersBadge />
              </If>
              <WatchedBar id={props.video.id} />
            </View>
          </If>
          <View style={{flex: 1, gap: space.xs, paddingTop: 2}}>
            <TitleText
              text={titleFor(props.video)}
              translation={translation()}
              lines={props.text ? 1 : 2}
              look={{fontSize: type.title, fontWeight: '600'}}
            />
            <If when={!props.text && props.video.channel}>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.body, numberOfLines: 1}}
              >
                {props.video.channel}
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
                class={
                  props.video.live ? 'text-primary' : 'text-muted-foreground'
                }
                style={{
                  flexShrink: 1,
                  fontSize: type.caption,
                  numberOfLines: 1,
                }}
              >
                {props.text
                  ? [props.video.channel, details()]
                      .filter(part => part)
                      .join(' · ')
                  : details()}
              </Text>
            </View>
            <If when={props.watched}>
              {when => <WatchedLine when={when()} />}
            </If>
          </View>
        </BaseButton>
        <If when={props.onRemove}>
          {remove => (
            <View class="opacity-0 group-hover:opacity-100 focus-within:opacity-100">
              <Button
                label={props.removeLabel ?? tr('Remove')}
                icon="x"
                iconOnly
                variant="ghost"
                size="sm"
                onPress={() => remove()(props.video)}
              />
            </View>
          )}
        </If>
      </View>
    </WithVideoMenu>
  );
}
