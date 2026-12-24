import {createMotion, effect, untracked, View} from 'nsh';
import {Icon, type IconProps} from './Icon';
import {motionReduced, moving} from './tokens';

/** `FillIcon`'s time, in milliseconds, and how far it grows. */
const POP = {time: 350, size: 1.1};

/** An icon that is its outline when off and filled when [selected]: the
 * filled face fades in as the icon pops slightly, the way a like button
 * answers a tap (lib/ui/fill_icon.dart). */
export function FillIcon(
  props: Omit<IconProps, 'fill'> & {selected?: boolean},
) {
  const pop = createMotion();
  let was = untracked(() => !!props.selected);
  effect(() => {
    const now = !!props.selected;
    if (now && !was && !untracked(motionReduced)) {
      void pop.play({
        duration: POP.time,
        easing: 'easeInOut',
        keyframes: {scale: [1, POP.size, 1]},
      });
    }
    was = now;
  });
  const face = (filled: boolean) => (
    <View
      class={moving('transition-opacity duration-350 ease-in-out')}
      style={{
        position: filled ? 'absolute' : undefined,
        opacity: !!props.selected === filled ? 1 : 0,
        pointerEvents: 'none',
      }}
    >
      <Icon
        name={props.name}
        size={props.size}
        tone={props.tone}
        color={props.color}
        fill={filled}
      />
    </View>
  );
  return (
    <View accessible={false} style={pop.style}>
      {face(false)}
      {face(true)}
    </View>
  );
}
