import {cleanup, createAnimatedValue, signal, Text, View} from 'nsh';
import {duration, Icon, type IconName, space, tint, type} from '../ui';

/** How long it stays, in milliseconds. */
const SHOWN = 700;

/** What a key, the wheel or a gesture did to the player. */
export interface Feedback {
  icon: IconName;
  /** Drawn filled. */
  fill: boolean;
  text: string;
}

/** What was just done, said for a moment in the middle of the picture
 * (lib/ui/player_controls_widgets.dart `_FeedbackBubble`): it fades in and
 * out, and a new one while it shows takes its place. */
export function createFeedback() {
  const shown = signal<Feedback | null>(null);
  const opacity = createAnimatedValue(0);
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  const fade = (to: number) =>
    opacity.timing(to, {duration: duration('normal'), easing: 'linear'});
  const show = (icon: IconName, text: string, fill = false) => {
    shown.set({icon, text, fill});
    void fade(1);
    clearTimeout(timer);
    timer = setTimeout(
      () =>
        void fade(0).then(({finished}) => {
          if (finished) shown.set(null);
        }),
      SHOWN,
    );
  };
  const bubble = () => (
    <If when={shown()}>
      {now => (
        <View
          style={{
            position: 'absolute',
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
            alignItems: 'center',
            justifyContent: 'center',
            pointerEvents: 'none',
            opacity,
          }}
        >
          <View
            role="status"
            accessibilityLabel={now().text}
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.xs,
              borderRadius: 8,
              paddingHorizontal: space.md,
              paddingVertical: space.sm,
              backgroundColor: tint('video', 0.53),
            }}
          >
            <Icon
              name={now().icon}
              fill={now().fill}
              size={22}
              tone="on-video"
            />
            <Text style={{color: tint('on-video'), fontSize: type.caption}}>
              {now().text}
            </Text>
          </View>
        </View>
      )}
    </If>
  );
  return {show, bubble};
}

/** Says what was done: a sign, what it says and whether the sign is filled. */
export type ShowFeedback = ReturnType<typeof createFeedback>['show'];
