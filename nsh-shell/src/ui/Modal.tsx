import {
  computed,
  createMotion,
  effect,
  type JSX,
  cleanup,
  keyboardFrame,
  keymap,
  safeArea,
  Scroll,
  signal,
  Text,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {Dialog} from 'nsh/base';
import {Button} from './Button';
import {EdgeSheet} from './EdgeSheet';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {Plate} from './Panel';
import {display, motionReduced, smoothWheel, space, type} from './tokens';
import {
  DIALOG_FROM,
  DIALOG_FROM_PRESS,
  EASE,
  EASE_IN,
  TIMES,
} from '../app/motion';
import {isPhone, touchFirst} from '../app/form';
import {tr} from '../app/l10n';
import {recentPress} from '../app/tap-origin';
import {tv, TV, TvLayer} from '../app/tv';

/** The open dialogs' ways out, the last opened last. */
const leavers: ((done: () => void) => void)[] = [];
const openDialogs = signal(0);

/** Whether a dialog is open over the page. */
export const dialogOpen = (): boolean => openDialogs() > 0;

/** Closes the dialog on top with its way out, then runs [done], which may
 * take the dialog away: for a button that removes its own dialog. */
export function dismiss(done: () => void) {
  const leave = leavers[leavers.length - 1];
  if (leave) leave(done);
  else done();
}

/** Gives Escape to what is [open] over the page, the last opened first:
 * else the app's own Escape, which leaves the page, would take it. */
export function escapeCloses(open: () => boolean, close: () => void) {
  effect(() => {
    if (open()) cleanup(keymap.bind({escape: close}));
  });
}

interface ModalProps {
  open: boolean;
  title: string;
  /** Before the title, and a word in a frame after it. */
  icon?: IconName;
  badge?: string;
  onClose: () => void;
  /** A dialog's width. */
  width?: number;
  /** Where a `panel` or a `sheet` is not a dialog: in a wide window both
   * slide in from its end edge, and on a phone a `panel` rises from the
   * bottom, up to the player (`showPanel`, `showSheet`). */
  as?: 'panel' | 'sheet';
  /** The content scrolls a list of its own ([LIST]), and what is over the
   * list stays. */
  filled?: boolean;
  /** The content of a dialog is rows that go from edge to edge: it is as
   * wide as the widest needs, and has less room around them. */
  rows?: boolean;
  /** The content of a dialog says itself what it is: [title] is only read
   * out, and only the content is drawn, on a [Plate]. */
  bare?: boolean;
  /** Stands in the place of a dialog's title, which is only read out. */
  head?: JSX.Element;
  children?: JSX.Element;
  actions?: JSX.Element;
}

/** A list that scrolls in a [ModalProps.filled]: the room a sheet has, and
 * its own height in a dialog. */
export const LIST = {flexBasis: 420, flexGrow: 1, flexShrink: 1} as const;

/** A window this wide takes a sheet at its side (`sideSheetBreakpoint`). */
const SIDE_FROM = 720;
/** The width of a sheet at the side, of the window's and at least and at
 * most (`sideSheetWidth`). */
const SIDE_WIDTH = {share: 0.4, least: 360, most: 560};
/** What a dialog leaves free of the window at least (Flutter's
 * `insetPadding`). */
const AROUND = {sides: 40, ends: 24};
/** How far a field's label rises over the top of a dialog's or a sheet's
 * content. */
const OVER = space.sm;
/** The width of a dialog of rows, at least and at most (Material's). */
const ROWS = {least: 280, most: 560};

/** Something over the page with a title, the content and the actions at
 * its end: a dialog, or the sheet that [ModalProps.as] says. Escape, a
 * press beside it and buttons using [dismiss] draw it back before [onClose]
 * or their own work runs. */
export function Modal(props: ModalProps) {
  const fitting = () => {
    if (!props.as) return 'dialog';
    if (isPhone()) return props.as === 'panel' ? 'bottom' : 'dialog';
    return windowSize().width >= SIDE_FROM ? 'side' : 'dialog';
  };
  // One that is open stays as it opened.
  const form = computed<ReturnType<typeof fitting>>(was =>
    props.open && was ? was : fitting(),
  );
  return (
    <If when={form() !== 'dialog'} else={<DialogModal {...props} />}>
      <SheetModal {...props} bottom={form() === 'bottom'} />
    </If>
  );
}

/** The title of a dialog or a sheet. */
function Title(props: {
  text: string;
  icon?: IconName;
  badge?: string;
  /** A sheet's, smaller and heavier than a dialog's (`titleLarge`). */
  sheet?: boolean;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        flexShrink: 1,
      }}
    >
      <If when={props.icon}>
        {name => <Icon name={name()} size={24} tone="primary" />}
      </If>
      <Text
        role="header"
        class="text-popover-foreground"
        style={{
          flexShrink: 1,
          ...(props.sheet
            ? {fontSize: type.titleLarge, lineHeight: 28, fontWeight: '600'}
            : {fontSize: display.sm}),
        }}
      >
        {props.text}
      </Text>
      <If when={props.badge}>
        <View
          class="border border-border rounded-(--radius)"
          style={{paddingHorizontal: space.xs}}
        >
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {props.badge}
          </Text>
        </View>
      </If>
    </View>
  );
}

/** The buttons at the end of a dialog or a sheet. */
function Actions(props: {children?: JSX.Element}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        justifyContent: 'flex-end',
        gap: space.sm,
      }}
    >
      {props.children}
    </View>
  );
}

/** In [leavers] while [open]: the one opened last is on top. */
function listing(leave: (done: () => void) => void) {
  const listed = (open: boolean) => {
    const at = leavers.indexOf(leave);
    if (at >= 0) leavers.splice(at, 1);
    if (open) leavers.push(leave);
    openDialogs.set(leavers.length);
  };
  cleanup(() => listed(false));
  return listed;
}

/** A sheet's inside (`PanelDialog` in a sheet). */
function SheetModal(props: ModalProps & {bottom: boolean}) {
  /** It slides away before what [after] does. */
  const leaving = signal(false);
  let after: (() => void) | undefined;
  const leave = (done: () => void) => {
    if (untracked(leaving)) return;
    if (!untracked(() => props.open)) return done();
    after = done;
    leaving.set(true);
  };
  const listed = listing(leave);
  effect(() => {
    const open = props.open;
    untracked(() => listed(open));
  });
  const close = () => leave(props.onClose);
  escapeCloses(() => props.open, close);
  const width = () =>
    Math.min(
      SIDE_WIDTH.most,
      Math.max(SIDE_WIDTH.least, windowSize().width * SIDE_WIDTH.share),
    );
  const room = () => (props.bottom ? {flexShrink: 1} : {flex: 1});
  return (
    <EdgeSheet
      open={props.open && !leaving()}
      label={props.title}
      bottom={props.bottom}
      width={width()}
      onClose={close}
      onGone={() => {
        const done = after;
        after = undefined;
        done?.();
        // Still wanted (its caller kept it): back again.
        leaving.set(false);
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          justifyContent: 'space-between',
          paddingStart: space.xl,
          paddingEnd: props.bottom ? space.xl : space.md,
          paddingTop: props.bottom ? 0 : space.md,
          paddingBottom: props.bottom ? space.md : space.sm,
        }}
      >
        <Title sheet text={props.title} icon={props.icon} badge={props.badge} />
        <If when={!props.bottom}>
          <Button
            label={tr('Close')}
            icon="x"
            iconOnly
            variant="ghost"
            onPress={close}
          />
        </If>
      </View>
      <If
        when={props.filled}
        else={
          <Scroll
            smoothWheel={smoothWheel()}
            style={{...room(), marginTop: -OVER}}
            contentStyle={{
              paddingTop: OVER,
              paddingHorizontal: space.xl,
              paddingBottom: space.sm,
            }}
          >
            {props.children}
          </Scroll>
        }
      >
        <View style={{...room(), paddingHorizontal: space.xl}}>
          {props.children}
        </View>
      </If>
      <If when={props.actions}>
        <View
          class={props.bottom ? '' : 'border-t border-border'}
          style={{paddingHorizontal: space.lg, paddingVertical: space.sm}}
        >
          <Actions>{props.actions}</Actions>
        </View>
      </If>
    </EdgeSheet>
  );
}

/** A dialog over the page (`showAppDialog`'s AlertDialog), its title in
 * Material's 24-point headline. */
function DialogModal(props: ModalProps) {
  // It grows out of the place just pressed, or a little in place, and draws
  // back there as it goes (`DialogGrowth`).
  const grow = createMotion();
  const shown = signal(false);
  let from = DIALOG_FROM;
  let press: {x: number; y: number} | undefined;
  /** How far the dialog's middle is moved at [from], so that it grows about
   * the press: none until its own place is known. */
  let shift = {x: 0, y: 0};
  const move = (opening: boolean) => {
    const at = (rest: number, away: number) =>
      opening ? [away, rest] : [rest, away];
    void grow.play({
      duration: opening
        ? touchFirst
          ? TIMES.dialogTouch
          : TIMES.dialog
        : TIMES.dialogClose,
      easing: opening ? EASE : EASE_IN,
      keyframes: {
        // Coming in the platform's fade does this; going it is over before
        // the dialog is taken away.
        opacity: opening ? [1, 1] : [1, 0],
        scale: at(1, from),
        translateX: at(0, shift.x),
        translateY: at(0, shift.y),
      },
    });
  };
  let closing: ReturnType<typeof setTimeout> | undefined;
  let leaving = false;
  const leave = (done: () => void) => {
    if (leaving) return;
    if (motionReduced() || !shown()) return done();
    leaving = true;
    move(false);
    closing = setTimeout(() => {
      leaving = false;
      shown.set(false);
      done();
      // Still wanted (its caller kept it): back again.
      if (!gone && props.open) {
        grow.reset();
        shown.set(true);
      }
    }, TIMES.dialogClose);
  };
  escapeCloses(
    () => props.open,
    () => leave(props.onClose),
  );
  let gone = false;
  const listed = listing(leave);
  effect(() => {
    const open = props.open;
    untracked(() => {
      clearTimeout(closing);
      leaving = false;
      listed(!!open);
      if (open) {
        grow.reset();
        press = recentPress();
        from = press ? DIALOG_FROM_PRESS : DIALOG_FROM;
        shift = {x: 0, y: 0};
        shown.set(true);
        if (!motionReduced()) move(true);
      } else if (shown()) {
        if (motionReduced()) return shown.set(false);
        move(false);
        closing = setTimeout(() => shown.set(false), TIMES.dialogClose);
      }
    });
  });
  cleanup(() => {
    gone = true;
    clearTimeout(closing);
  });
  /** What the system covers of the window's ends: the status bar, and the
   * on-screen keyboard or else the home indicator. */
  const covered = () => ({
    top: safeArea().top,
    bottom: Math.max(keyboardFrame().height, safeArea().bottom),
  });
  /** The height they leave: the dialog's middle is its middle. */
  const room = () => windowSize().height - covered().top - covered().bottom;
  /** The dialog is in place: grow about the press from here on. */
  const placed = () => {
    if (!press || shift.x || shift.y || motionReduced()) return;
    const window = windowSize();
    const clamp = (v: number, max: number) => Math.min(Math.max(v, 0), max);
    shift = {
      x: (1 - from) * (clamp(press.x, window.width) - window.width / 2),
      y:
        (1 - from) *
        (clamp(press.y, window.height) - covered().top - room() / 2),
    };
    move(true);
  };
  return (
    <Dialog
      open={shown()}
      animation="fade"
      accessibilityLabel={props.title}
      closeOnEscape={false}
      closeOnBackdropPress={false}
      onCancel={() => leave(props.onClose)}
      backdropClass="bg-scrim/54"
      class={
        props.bare
          ? 'bg-transparent'
          : 'bg-dialog border border-border rounded-(--radius-dialog)'
      }
      style={{
        margin: 'auto',
        top: (covered().top - covered().bottom) / 2,
        ...(props.rows
          ? {
              minWidth: ROWS.least,
              maxWidth: Math.min(
                ROWS.most,
                windowSize().width - 2 * AROUND.sides,
              ),
              paddingTop: space.xl,
              paddingBottom: space.md,
            }
          : {
              width: props.width ?? 420,
              maxWidth: windowSize().width - 2 * AROUND.sides,
              padding: props.bare ? 0 : space.xl,
            }),
        maxHeight: room() - 2 * (AROUND.ends + (tv() ? TV.safeY : 0)),
        opacity: grow.opacity,
        transform: grow.transform,
      }}
    >
      <View style={{flexShrink: 1}} onLayout={placed}>
        <TvLayer.Provider value="none">
          <If
            when={props.bare}
            else={
              <>
                <View style={{paddingHorizontal: props.rows ? space.xl : 0}}>
                  {props.head ?? (
                    <Title
                      text={props.title}
                      icon={props.icon}
                      badge={props.badge}
                    />
                  )}
                </View>
                <If
                  when={props.filled}
                  else={
                    <Scroll
                      smoothWheel={smoothWheel()}
                      style={{
                        flexShrink: 1,
                        marginTop: (props.rows ? space.md : space.lg) - OVER,
                      }}
                      contentStyle={{paddingTop: OVER}}
                    >
                      {props.children}
                    </Scroll>
                  }
                >
                  <View style={{flexShrink: 1, marginTop: space.lg}}>
                    {props.children}
                  </View>
                </If>
                <If when={props.actions}>
                  <View
                    style={{
                      paddingTop: props.rows ? space.md : space.xl,
                      paddingHorizontal: props.rows ? space.xl : 0,
                    }}
                  >
                    <Actions>{props.actions}</Actions>
                  </View>
                </If>
              </>
            }
          >
            <Plate style={{flexShrink: 1}}>
              <Scroll smoothWheel={smoothWheel()} style={{flexShrink: 1}}>
                {props.children}
              </Scroll>
            </Plate>
          </If>
        </TvLayer.Provider>
      </View>
    </Dialog>
  );
}
