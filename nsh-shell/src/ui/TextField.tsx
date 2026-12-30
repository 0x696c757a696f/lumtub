import {createMotion, type JSX, signal, Text, View} from 'nsh';
import {Input} from 'nsh/base';
import {tvControl} from '../app/tv';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {control, display, motionReduced, space, type} from './tokens';

/** The room at the sides of a field's text (Material's 12, and 4 beside an
 * outline that a label can break). */
const SIDE = space.lg;
/** The room of an icon before the text, and the text's from there. */
const ICON_ROOM = 48;
const ICON_GAP = space.xs;
/** A line of a field's text, and of what stands on or under its outline. */
const LINE = 24;
const SMALL_LINE = 16;
/** A line of a PIN's large digits. */
const DIGITS_LINE = 36;
/** The room of a mark before the text, and of a button after it. */
const LEAD_ROOM = 36;
const END_ROOM = 48;
/** How long the label takes to its other place. */
const MOVES_MS = 167;

/** The label coming in where it stands now, from [from] points off. */
function Moved(props: {from: number; children?: JSX.Element}) {
  const m = createMotion({
    enter: {
      duration: motionReduced() ? 0 : MOVES_MS,
      easing: 'easeOut',
      keyframes: {opacity: [0, 1], translateY: [props.from, 0]},
    },
  });
  return (
    <View style={{opacity: m.opacity, transform: m.transform}}>
      {props.children}
    </View>
  );
}

/** A labelled text field of a dialog (Flutter's `TextField` with a
 * `labelText`, helper and error text): one line, or several for a code or
 * a note, its characters hidden for a password. The label stands in the empty field
 * and rises onto its outline once there is text or the keyboard is on it;
 * only then does the empty field show its [placeholder]. */
export function TextField(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  onSubmit?: () => void;
  help?: string;
  error?: string;
  placeholder?: string;
  secret?: boolean;
  lines?: number;
  /** Grows with its text from [lines] to so many, then scrolls. */
  most?: number;
  disabled?: boolean;
  autoFocus?: boolean;
  /** What it is about, before the text. */
  icon?: IconName;
  /** A small mark in the icon's place, and a button after the text. */
  lead?: () => JSX.Element;
  end?: () => JSX.Element;
  /** At most so many characters, counted under it. */
  limit?: number;
  /** At most so many digits, in large type wide apart: a PIN. */
  digits?: number;
  /** A number that may have a fraction. */
  decimal?: boolean;
  /** An email address: its keyboard, nothing capitalised. */
  email?: boolean;
  /** A web address: its keyboard, nothing capitalised. */
  url?: boolean;
  /** No label drawn: its placeholder says what it is for. */
  bare?: boolean;
  /** The label of several empty lines stands on the first
   * (`alignLabelWithHint`), not in their middle. */
  labelTop?: boolean;
  /** In the system's monospace face. */
  code?: boolean;
}) {
  const focused = signal(false);
  /** The lines its text takes, as the field last measured them. */
  const written = signal(1);
  const several = () => (props.most ?? props.lines ?? 1) > 1;
  const lines = () =>
    Math.max(
      props.lines ?? 1,
      Math.min(props.value === '' ? 1 : written(), props.most ?? 1),
    );
  const raised = () => focused() || props.value !== '';
  const height = () =>
    control.field +
    (props.digits ? DIGITS_LINE - LINE : 0) +
    LINE * (lines() - 1);
  const start = () =>
    props.lead
      ? LEAD_ROOM + ICON_GAP
      : props.icon
        ? ICON_ROOM + ICON_GAP
        : SIDE;
  const stop = tvControl({
    arrows: several() ? 'none' : 'upDown',
    off: () => props.disabled,
  });
  const small = {fontSize: type.caption, lineHeight: SMALL_LINE};
  return (
    <View style={{gap: space.xs}}>
      <View style={{opacity: props.disabled ? 0.38 : 1}}>
        <Input
          {...stop}
          value={props.value}
          placeholder={props.bare || raised() ? props.placeholder : undefined}
          accessibilityLabel={props.label}
          masked={props.secret}
          multiline={several()}
          disabled={props.disabled}
          autoFocus={props.autoFocus}
          autoCorrect={false}
          keyboardType={
            props.digits
              ? 'number-pad'
              : props.decimal
                ? 'decimal-pad'
                : props.email
                  ? 'email-address'
                  : props.url
                    ? 'url'
                    : undefined
          }
          // As Flutter's fields: the platform's default is sentences.
          autoCapitalize="none"
          maxLength={props.digits ?? props.limit}
          onFocusIn={() => {
            focused.set(true);
            stop?.onFocusIn();
          }}
          onFocusOut={() => {
            focused.set(false);
            stop?.onFocusOut();
          }}
          onChange={e => props.onChange(e.value)}
          onSubmit={() => props.onSubmit?.()}
          onContentSizeChange={
            props.most
              ? e => written.set(Math.round(e.size.height / LINE))
              : undefined
          }
          class={`bg-field border rounded-(--radius) text-foreground placeholder:text-muted-foreground focus:border-ring ${props.error ? 'border-destructive' : 'border-input'}`}
          style={{
            height: height(),
            paddingStart: start(),
            paddingEnd: props.end ? END_ROOM : SIDE,
            paddingVertical: several() ? (control.field - LINE) / 2 : undefined,
            fontSize: props.digits ? display.sm : type.title,
            lineHeight: several() ? LINE : undefined,
            letterSpacing: props.digits ? space.sm : undefined,
            fontFamily: props.code ? 'monospace' : undefined,
          }}
        />
        <If when={props.icon}>
          {name => (
            <View
              style={{
                pointerEvents: 'none',
                position: 'absolute',
                start: 0,
                top: 0,
                width: ICON_ROOM,
                height: control.field,
                alignItems: 'center',
                justifyContent: 'center',
              }}
            >
              <Icon name={name()} size={18} tone="muted-foreground" />
            </View>
          )}
        </If>
        <If when={props.lead}>
          <View
            style={{
              pointerEvents: 'none',
              position: 'absolute',
              start: 0,
              top: 0,
              width: LEAD_ROOM,
              height: control.field,
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            {props.lead?.()}
          </View>
        </If>
        <If when={props.end}>
          <View
            style={{
              position: 'absolute',
              end: 0,
              top: 0,
              bottom: 0,
              width: END_ROOM,
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            {props.end?.()}
          </View>
        </If>
        <If when={!props.bare}>
          <View
            accessible={false}
            importantForAccessibility="no-hide-descendants"
            style={{
              pointerEvents: 'none',
              position: 'absolute',
              start: raised() ? SIDE - space.xs : start(),
              end: raised() ? undefined : SIDE,
              maxWidth: '100%',
              top: raised()
                ? -SMALL_LINE / 2
                : lines() > 1 && !props.labelTop
                  ? (height() - LINE) / 2
                  : (control.field - LINE) / 2,
            }}
          >
            <If
              when={raised()}
              else={
                <Moved from={-space.sm}>
                  <Text
                    class="text-muted-foreground"
                    style={{
                      fontSize: type.title,
                      lineHeight: LINE,
                      numberOfLines: 1,
                    }}
                  >
                    {props.label}
                  </Text>
                </Moved>
              }
            >
              <View
                class="bg-field"
                style={{
                  position: 'absolute',
                  left: 0,
                  right: 0,
                  top: SMALL_LINE / 2,
                  height: 2,
                }}
              />
              <Moved from={space.sm}>
                <Text
                  class={
                    props.error
                      ? 'text-destructive'
                      : focused()
                        ? 'text-primary'
                        : 'text-muted-foreground'
                  }
                  style={{
                    ...small,
                    paddingHorizontal: space.xs,
                    numberOfLines: 1,
                  }}
                >
                  {props.label}
                </Text>
              </Moved>
            </If>
          </View>
        </If>
      </View>
      <If when={props.error || props.help || props.limit}>
        <View
          style={{
            flexDirection: 'row',
            gap: space.sm,
            paddingHorizontal: SIDE,
          }}
        >
          <Text
            role={props.error ? 'alert' : undefined}
            class={props.error ? 'text-destructive' : 'text-muted-foreground'}
            style={{flex: 1, ...small}}
          >
            {props.error || props.help || ''}
          </Text>
          <If when={props.limit}>
            {limit => (
              <Text class="text-muted-foreground" style={small}>
                {`${[...props.value].length}/${limit()}`}
              </Text>
            )}
          </If>
        </View>
      </If>
    </View>
  );
}
