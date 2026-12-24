import {signal, Text, token, View} from 'nsh';
import type {LevelVideo, VideoSummary} from 'lumtub-native';
import {tr} from '../app/l10n';
import {bandName} from '../app/level-videos';
import {tv, tvStop, TV} from '../app/tv';
import {
  Choice,
  Icon,
  type Ink,
  inkOf,
  RippleButton,
  space,
  Thumbnail,
  type,
} from '../ui';
import {tint} from '../ui/colors';
import {DurationBadge} from '../ui/DurationBadge';
import {fingers, moving, pressTarget} from '../ui/tokens';

/** The ink of each difficulty, 0 easy to 4 too hard
 * (`LearningStyle.difficulty`). */
const BAND_INKS: Ink[] = ['learning', 'good', 'hard', 'hardest', 'forgot'];
/** The "Too hard or too easy?" button beside the title, as it is drawn. */
const MENU = 32;

/** A recommended video of the learning home (`_PickTile`,
 * lib/ui/learning/learning_dashboard.dart): a card with the picture, how
 * hard it is and how much of it the learner knows, the title and the
 * channel, and a menu that says it was too hard or too easy. */
export function PickTile(props: {
  found: LevelVideo;
  width: number;
  onOpen: (video: VideoSummary) => void;
  onFelt: (tooHard: boolean) => void;
}) {
  const video = () => props.found.video;
  const known = () =>
    props.found.known == null
      ? ''
      : `${tr('Words known')} ${Math.floor(props.found.known * 100)}%`;
  const band = () =>
    props.found.known == null ? null : (props.found.level ?? null);
  const stop = tv() ? tvStop({content: true}) : null;
  const lit = () => !!stop?.focused();
  const small = () => (stop ? type.body : type.caption);
  const pad = stop ? space.lg : space.md;
  /** Where the words begin under the picture, and how much the line on the
   * difficulty takes: the menu's button stands level with the title. */
  const picture = () => (props.width * 9) / 16;
  const line = signal(0);
  /** A finger's target reaches this far past the button on each side. */
  const spare = fingers() ? (pressTarget - MENU) / 2 : 0;
  return (
    <View
      class={`group bg-calm border border-border rounded-(--radius-lg) ${moving('transition-transform duration-200')}`}
      style={{
        width: props.width,
        overflow: 'hidden',
        transform: [{scale: lit() ? TV.focusScale : 1}],
      }}
    >
      <RippleButton
        {...stop?.props}
        accessibilityLabel={[
          video().title,
          video().channel,
          band() == null ? '' : bandName(band()!),
          known(),
        ]
          .filter(part => part)
          .join(', ')}
        onPress={() => props.onOpen(video())}
        class="rounded-(--radius-lg) hover:bg-foreground/4 active:bg-foreground/10 focus-visible:ring-2 focus-visible:ring-ring"
        style={{
          alignItems: 'stretch',
          borderWidth: lit() ? TV.focusBorder : 0,
          borderColor: token('foreground'),
        }}
      >
        <View class="bg-raised" style={{height: picture(), overflow: 'hidden'}}>
          <Thumbnail video={video()} />
          <View
            class={`opacity-0 group-hover:opacity-100 ${moving('transition-opacity duration-180')}`}
            style={{
              position: 'absolute',
              left: 0,
              right: 0,
              top: 0,
              bottom: 0,
              alignItems: 'center',
              justifyContent: 'center',
              backgroundColor: tint('video', 0.3),
            }}
          >
            <View
              style={{
                padding: space.sm,
                borderRadius: 20,
                backgroundColor: tint('video', 0.65),
              }}
            >
              <Icon name="playFill" size={24} tone="on-video" />
            </View>
          </View>
          <If when={video().length}>
            <DurationBadge label={video().length} bottom={space.sm} strong />
          </If>
        </View>
        <View style={{padding: pad}}>
          <If when={known()}>
            <Text
              class="text-muted-foreground"
              onLayout={e => line.set(e.bounds.size.height)}
              style={{
                fontSize: small(),
                lineHeight: small() + 4,
                paddingBottom: space.xs,
                numberOfLines: 2,
              }}
            >
              <If when={band() != null}>
                <Text
                  style={{color: inkOf(BAND_INKS[band()!]), fontWeight: '700'}}
                >
                  {bandName(band()!)}
                </Text>
                {' · '}
              </If>
              {known()}
            </Text>
          </If>
          <Text
            class="text-foreground"
            style={{
              fontSize: type.title,
              lineHeight: 24,
              fontWeight: '600',
              numberOfLines: 2,
              marginRight: stop ? 0 : MENU,
              minHeight: stop ? undefined : MENU,
            }}
          >
            {video().title}
          </Text>
          <If when={video().channel}>
            <Text
              class="text-muted-foreground"
              style={{
                fontSize: small(),
                paddingTop: space.xs,
                numberOfLines: 1,
              }}
            >
              {video().channel}
            </Text>
          </If>
        </View>
      </RippleButton>
      <If when={!stop}>
        <View
          style={{
            position: 'absolute',
            top: picture() + pad + line() - spare,
            right: pad - spare,
          }}
        >
          <Choice
            bare
            icon="dotsThreeVertical"
            label={tr('Too hard or too easy?')}
            items={[
              {value: 'hard', title: tr('Too hard for me')},
              {value: 'easy', title: tr('Too easy for me')},
            ]}
            value=""
            onChange={value => props.onFelt(value === 'hard')}
          />
        </View>
      </If>
    </View>
  );
}
