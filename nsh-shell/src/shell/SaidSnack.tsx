// The bar over the page's foot that says what the app last did (`say`), as
// the Flutter app's snack bars (`snackBarTheme` in lib/ui/theme.dart).
import {effect, signal, Text, untracked, View} from 'nsh';
import {Toast} from 'nsh/base';
import {isPhone} from '../app/form';
import {tr} from '../app/l10n';
import {dismissSaid, type Said, said} from '../app/say';
import {tv, TV} from '../app/tv';
import {Button, motion, moving, space, type} from '../ui';

/** Its width; a phone's fills the screen up to these margins. */
const WIDTH = 480;
const SIDE = 15;
const BOTTOM = 10;
/** The page swiped away with a finger or the mouse goes after this way. */
const SWIPE = 32;

/** [above] is what the bar keeps clear of at the window's foot: the bottom
 * bar's height, or none where it is not shown. */
export function SaidSnack(props: {above: number | undefined}) {
  /** What is drawn: the last message still while it fades out. */
  const drawn = signal<Said | null>(null);
  effect(() => {
    const now = said();
    if (now) {
      drawn.set(now);
      return;
    }
    if (!untracked(drawn)) return;
    const gone = setTimeout(() => drawn.set(null), motion.fast);
    return () => clearTimeout(gone);
  });
  return (
    <View
      style={{
        position: 'absolute',
        left: 0,
        right: 0,
        bottom: 0,
        alignItems: 'center',
        paddingHorizontal: SIDE,
        paddingBottom: props.above ?? 'env(safe-area-inset-bottom)',
        pointerEvents: 'box-none',
      }}
    >
      <If when={drawn()}>
        {message => (
          <Toast
            role="status"
            accessibilityLabel={message().text}
            transitionStatus={said() ? 'starting' : 'ending'}
            class={`bg-popover border border-border rounded-(--radius-lg) shadow-lg ${moving('transition-opacity duration-150')}`}
            startingClass="opacity-0"
            endingClass="opacity-0"
            swipeDirection="down"
            swipeThreshold={SWIPE}
            onDismissRequest={dismissSaid}
            style={{
              width: isPhone() ? '100%' : WIDTH,
              maxWidth: '100%',
              marginBottom: BOTTOM + (tv() ? TV.safeY : 0),
              flexDirection: 'row',
              alignItems: 'center',
              paddingStart: space.lg,
              paddingEnd: message().closes
                ? space.xs
                : message().action
                  ? space.sm
                  : space.lg,
            }}
          >
            <Text
              class="text-popover-foreground"
              style={{
                flex: 1,
                fontSize: type.body,
                lineHeight: 20,
                paddingVertical: 14,
              }}
            >
              {message().text}
            </Text>
            <If when={message().action}>
              {action => (
                <Button
                  label={action().label}
                  variant="ghost"
                  onPress={() => (dismissSaid(), action().run())}
                />
              )}
            </If>
            <If when={message().closes}>
              <Button
                label={tr('Close')}
                icon="x"
                iconOnly
                variant="ghost"
                onPress={dismissSaid}
              />
            </If>
          </Toast>
        )}
      </If>
    </View>
  );
}
