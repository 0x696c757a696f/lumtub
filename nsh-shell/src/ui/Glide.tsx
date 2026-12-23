import {
  createMotion,
  effect,
  type JSX,
  signal,
  untracked,
  View,
  type ViewRef,
} from 'nsh';
import {between, travel} from '../app/glide';
import {type Rect, rectOf} from '../app/stage';
import {touchFirst} from '../app/form';
import {motionReduced} from './tokens';

/** One mark for the chosen item of a row or column (`SelectionGlide`):
 * [Mark] goes first in the container, under the items, and travels when
 * [selected] changes. Until the chosen item is measured, [ready] is false
 * and the items mark themselves. A change of layout moves the mark at once. */
export function createGlide(selected: () => string | undefined) {
  const items = new Map<string, ViewRef>();
  let container: ViewRef | undefined;
  const target = signal<Rect | undefined>(undefined);
  const motion = createMotion();
  const duration = touchFirst ? 420 : 300;
  let measuredFor: string | undefined;
  let journey: {from: Rect; to: Rect; at: number} | undefined;
  let turn = 0;
  const measure = async () => {
    const run = ++turn;
    const key = untracked(selected);
    const [outer, inner] = await Promise.all([
      rectOf(container),
      rectOf(key === undefined ? undefined : items.get(key)),
    ]);
    if (run !== turn) return;
    if (!outer || !inner) return target.set(undefined);
    const to = {...inner, x: inner.x - outer.x, y: inner.y - outer.y};
    const before = untracked(target);
    const travels = before !== undefined && key !== measuredFor;
    measuredFor = key;
    if (
      before &&
      !travels &&
      before.x === to.x &&
      before.y === to.y &&
      before.width === to.width &&
      before.height === to.height
    )
      return;
    // A new choice on the way turns it from where it is.
    const from =
      journey &&
      between(journey.from, journey.to, (Date.now() - journey.at) / duration);
    motion.reset();
    target.set(to);
    journey = undefined;
    if (travels && !motionReduced()) {
      journey = {from: from ?? before, to, at: Date.now()};
      void motion.play(travel(journey.from, to, duration));
    }
  };
  const remeasure = () => void Promise.resolve().then(measure);
  effect(() => {
    selected();
    untracked(remeasure);
  });
  return {
    ready: () => target() !== undefined,
    /** Where the mark rests in the container, once measured. */
    place: () => target(),
    container: (view: ViewRef) => {
      container = view;
    },
    item: (key: string, view: ViewRef) => {
      items.set(key, view);
    },
    /** For the container's and items' `onLayout`. */
    laid: remeasure,
    Mark: (props: {class: string}): JSX.Element => (
      <If when={target()}>
        {to => (
          <View
            testID="glide-mark"
            accessible={false}
            class={props.class}
            style={{
              position: 'absolute',
              left: to().x,
              top: to().y,
              width: to().width,
              height: to().height,
              pointerEvents: 'none',
              transform: motion.style.transform,
            }}
          />
        )}
      </If>
    ),
  };
}

export type Glide = ReturnType<typeof createGlide>;
