import {
  cleanup,
  createAnimatedValue,
  createMotion,
  Easing,
  effect,
  type JSX,
  signal,
  View,
} from 'nsh';
import {tr} from '../app/l10n';
import {unseen} from '../app/page-away';
import {tv, TV} from '../app/tv';
import {tint} from './colors';
import {motionReduced, space} from './tokens';
import {columnsIn, gap, rowGap} from './VideoGrid';

/** How long a load may take before a placeholder shows, and how it comes in
 * (`DelayedReveal`). */
const WAIT = 400;
const ENTER = 300;
/** One sweep of the highlight (`Skeleton`). */
const SWEEP = 1200;
/** What a card's words take under its picture: the gaps and three lines. */
const CARD_WORDS = 67;

/** Shows [children] only once a moment has passed, so a load that finishes
 * quickly never flashes a placeholder. */
export function Delayed(props: {children?: JSX.Element}) {
  const shown = signal(false);
  const timer = setTimeout(() => shown.set(true), WAIT);
  cleanup(() => clearTimeout(timer));
  return (
    <If when={shown()}>
      <Entered>{props.children}</Entered>
    </If>
  );
}

function Entered(props: {children?: JSX.Element}) {
  const reduced = motionReduced();
  const m = createMotion({
    enter: {
      duration: reduced ? 150 : ENTER,
      easing: Easing.bezier(0.05, 0.7, 0.1, 1),
      keyframes: reduced
        ? {opacity: [0, 1]}
        : {opacity: [0, 1], scale: [0.92, 1]},
    },
  });
  return (
    <View style={{opacity: m.opacity, transform: m.transform}}>
      {props.children}
    </View>
  );
}

/** Gives a placeholder made of [SkeletonBox]es a highlight that sweeps across
 * it (`Skeleton`): one animation over the whole of it, whatever it holds,
 * still while animations are reduced. The highlight is the page's colour, so
 * it shows on the boxes only. A screen reader hears one word for it all. */
export function Skeleton(props: {children?: JSX.Element}) {
  const width = signal(0);
  const x = createAnimatedValue(0);
  const hidden = unseen();
  // No sweep while nothing shows it (Flutter mutes the ticker).
  effect(() => {
    const w = width();
    if (!w || hidden()) void x.stop();
    else if (motionReduced()) x.set(w / 2);
    else
      void x.keyframes([-w / 2, w * 1.5], {
        duration: SWEEP,
        easing: 'linear',
        iterations: 'infinite',
      });
  });
  const glow = () => tint('background', 60 / 255);
  const clear = () => tint('background', 0);
  return (
    <View
      accessible
      role="progressbar"
      accessibilityLabel={tr('Loading…')}
      accessibilityState={{busy: true}}
      style={{overflow: 'hidden'}}
      onLayout={e => width.set(e.bounds.size.width)}
    >
      {props.children}
      <View
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          bottom: 0,
          width: width(),
          translate: [x, 0],
          pointerEvents: 'none',
          backgroundImage: `linear-gradient(105deg, ${clear()} 10%, ${glow()} 30%, ${glow()} 50%, ${clear()} 70%)`,
        }}
      />
    </View>
  );
}

/** A rounded block standing in for text or a picture while it loads. */
export function SkeletonBox(props: {
  width?: number | `${number}%`;
  height?: number;
  /** A picture's corners, as a card's thumbnail. */
  picture?: boolean;
}) {
  return (
    <View
      class={
        props.picture ? 'bg-raised rounded-(--radius-thumbnail)' : 'bg-raised'
      }
      style={{
        width: props.width ?? '100%',
        height: props.height ?? 12,
        borderRadius: props.picture ? undefined : 4,
      }}
    />
  );
}

/** Placeholder cards shown while a list loads, once that has taken a moment
 * (`SliverSkeletonGrid`), in the columns the cards will take, or
 * [columns]. [flush] where the place around it has the page's margin
 * already. */
export function SkeletonGrid(props: {
  rows?: number;
  flush?: boolean;
  columns?: number;
}) {
  const width = signal(0);
  const between = () => (tv() ? TV.gap : gap());
  const columns = () =>
    props.columns ??
    (tv()
      ? Math.max(1, Math.floor((width() + TV.gap) / (TV.cardWidth + TV.gap)))
      : columnsIn(width()));
  const cardWidth = () =>
    Math.max(0, (width() - between() * (columns() - 1)) / columns());
  const cards = () =>
    width()
      ? Array.from({length: columns() * (props.rows ?? 3)}, (_, i) => i)
      : [];
  return (
    <View
      style={{
        alignSelf: 'stretch',
        paddingHorizontal: props.flush ? 0 : space.xl,
      }}
    >
      <View onLayout={e => width.set(e.bounds.size.width)}>
        <Delayed>
          <Skeleton>
            <View
              style={{
                flexDirection: 'row',
                flexWrap: 'wrap',
                columnGap: between(),
                rowGap: rowGap(),
              }}
            >
              <Each of={cards()} key={(i: number) => i}>
                {() => (
                  <View
                    style={{
                      width: Math.floor(cardWidth()),
                      height: (cardWidth() * 9) / 16 + CARD_WORDS + space.lg,
                    }}
                  >
                    <SkeletonBox picture height={(cardWidth() * 9) / 16} />
                    <View style={{height: 12}} />
                    <SkeletonBox height={14} />
                    <View style={{height: 8}} />
                    <SkeletonBox width="60%" height={14} />
                    <View style={{height: 8}} />
                    <SkeletonBox width="40%" height={11} />
                  </View>
                )}
              </Each>
            </View>
          </Skeleton>
        </Delayed>
      </View>
    </View>
  );
}

/** How much of a row its two lines take, one row after the other. */
const LINES: readonly (readonly [`${number}%`, `${number}%`])[] = [
  ['30%', '90%'],
  ['22%', '65%'],
  ['36%', '80%'],
];

/** Placeholder rows shown while a list of texts loads, once that has taken a
 * moment: comments, messages, settings rows. [avatar] is the size of the
 * round picture the rows begin with, none without it. */
export function SkeletonRows(props: {rows?: number; avatar?: number}) {
  const rows = () => Array.from({length: props.rows ?? 3}, (_, i) => i);
  return (
    <View style={{alignSelf: 'stretch'}}>
      <Delayed>
        <Skeleton>
          <View
            testID="skeleton-rows"
            style={{gap: space.lg, paddingVertical: space.sm}}
          >
            <Each of={rows()} key={(i: number) => i}>
              {i => (
                <View style={{flexDirection: 'row', gap: space.md}}>
                  <If when={props.avatar}>
                    {size => (
                      <View
                        class="bg-raised rounded-full"
                        style={{width: size(), height: size()}}
                      />
                    )}
                  </If>
                  <View style={{flex: 1, gap: space.sm}}>
                    <SkeletonBox width={LINES[i() % LINES.length][0]} />
                    <SkeletonBox
                      width={LINES[i() % LINES.length][1]}
                      height={14}
                    />
                  </View>
                </View>
              )}
            </Each>
          </View>
        </Skeleton>
      </Delayed>
    </View>
  );
}
