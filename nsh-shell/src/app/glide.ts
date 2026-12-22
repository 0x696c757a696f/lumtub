// The way of the one mark that travels from the old choice to the new, as
// the Flutter app's (lib/ui/selection_glide.dart `SelectionGlide.between`):
// the edge facing the way leads and the other follows, so the mark
// stretches, a little thinner, and draws together on arrival.

import type {MotionSpec} from 'nsh';
import type {Rect} from './stage';

/** A cubic Bézier easing's value at [t] (`Cubic.transform`). */
export function cubic(
  [x1, y1, x2, y2]: [number, number, number, number],
  t: number,
): number {
  const at = (a: number, b: number, s: number) =>
    3 * a * (1 - s) * (1 - s) * s + 3 * b * (1 - s) * s * s + s * s * s;
  let low = 0;
  let high = 1;
  for (let i = 0; i < 24; i++) {
    const mid = (low + high) / 2;
    if (at(x1, x2, mid) < t) low = mid;
    else high = mid;
  }
  return at(y1, y2, (low + high) / 2);
}

const ease = (t: number) =>
  cubic([0.22, 1, 0.36, 1], Math.max(0, Math.min(1, t)));

/** [from] on its way to [to] at [t]. */
export function between(from: Rect, to: Rect, t: number): Rect {
  if (t <= 0) return from;
  if (t >= 1) return to;
  const lead = ease(t / 0.75);
  const trail = ease((t - 0.2) / 0.8);
  const dx = to.x + to.width / 2 - (from.x + from.width / 2);
  const dy = to.y + to.height / 2 - (from.y + from.height / 2);
  const edge = (a: number, b: number, leads: boolean) =>
    a + (b - a) * (leads ? lead : trail);
  const left = edge(from.x, to.x, dx < 0);
  const top = edge(from.y, to.y, dy < 0);
  let width = edge(from.x + from.width, to.x + to.width, dx > 0) - left;
  let height = edge(from.y + from.height, to.y + to.height, dy > 0) - top;
  const [cx, cy] = [left + width / 2, top + height / 2];
  const across = Math.abs(dx) >= Math.abs(dy);
  const rest = across
    ? Math.max(from.width, to.width)
    : Math.max(from.height, to.height);
  const now = across ? width : height;
  const stretch = rest <= 0 ? 0 : Math.max(0, Math.min(1, (now - rest) / rest));
  const thin = 1 - 0.15 * stretch;
  if (across) height *= thin;
  else width *= thin;
  return {x: cx - width / 2, y: cy - height / 2, width, height};
}

/** How finely the way is sampled. */
const STEPS = 24;

/** The motion of a mark laid out at [to], coming from [from]. */
export function travel(from: Rect, to: Rect, duration: number): MotionSpec {
  const way = Array.from({length: STEPS + 1}, (_, i) =>
    between(from, to, i / STEPS),
  );
  return {
    duration,
    easing: 'linear',
    keyframes: {
      translateX: way.map(r => r.x + r.width / 2 - (to.x + to.width / 2)),
      translateY: way.map(r => r.y + r.height / 2 - (to.y + to.height / 2)),
      scaleX: way.map(r => r.width / to.width),
      scaleY: way.map(r => r.height / to.height),
    },
  };
}
