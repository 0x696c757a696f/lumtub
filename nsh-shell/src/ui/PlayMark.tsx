import {AnimatedValue, Canvas, effect, untracked} from 'nsh';
import {duration} from './tokens';

/** A half of the mark as four corners clockwise from its top left, each as
 * [x, y] in a unit square: paused (a half of the triangle), then playing
 * (one of the two bars). */
const HALVES = [
  [
    [
      [0.14, 0.06],
      [0.53, 0.28],
      [0.53, 0.72],
      [0.14, 0.94],
    ],
    [
      [0.16, 0.12],
      [0.4, 0.12],
      [0.4, 0.88],
      [0.16, 0.88],
    ],
  ],
  [
    [
      [0.525, 0.277],
      [0.92, 0.5],
      [0.92, 0.5],
      [0.525, 0.723],
    ],
    [
      [0.6, 0.12],
      [0.84, 0.12],
      [0.84, 0.88],
      [0.6, 0.88],
    ],
  ],
] as const;

/** The triangle of Play that turns into the bars of Pause and back
 * (Flutter's `AnimatedIcons.play_pause`), drawn by the platform with no
 * script on the way. Decorative: the button around it has the name. */
export function PlayMark(props: {
  playing: boolean;
  size: number;
  color: string;
}) {
  const turn = new AnimatedValue(untracked(() => props.playing) ? 1 : 0);
  effect(() => {
    const to = props.playing ? 1 : 0;
    void turn.timing(to, {duration: duration('normal')});
  });
  return (
    <Canvas
      accessible={false}
      draw={(cx, {width}) => {
        cx.fillStyle = props.color;
        for (const [paused, playing] of HALVES) {
          cx.beginPath();
          paused.forEach(([x, y], i) => {
            const [toX, toY] = playing[i]!;
            const at = (from: number, to: number) =>
              turn.interpolate({
                inputRange: [0, 1],
                outputRange: [from * width, to * width],
              });
            if (i === 0) cx.moveTo(at(x, toX), at(y, toY));
            else cx.lineTo(at(x, toX), at(y, toY));
          });
          cx.closePath();
          cx.fill();
        }
      }}
      style={{width: props.size, height: props.size, pointerEvents: 'none'}}
    />
  );
}
