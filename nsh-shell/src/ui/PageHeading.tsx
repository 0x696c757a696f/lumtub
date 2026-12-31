import {type JSX, Text, View, windowSize} from 'nsh';
import {grown, isPhone, textGrowth} from '../app/form';
import {keyNames, tr} from '../app/l10n';
import {back} from '../app/nav';
import {tv} from '../app/tv';
import {Button} from './Button';
import {displayWeight, space, type} from './tokens';

/** A window under this many points stacks a heading and its buttons, a
 * wider one with larger text (`stackBelow`). */
const STACKED_BELOW = 600;
const stacks = () =>
  isPhone() || windowSize().width < STACKED_BELOW * textGrowth();

/** A page's title with a line about it under it (the Flutter app's
 * `PageHeader` heading). A TV leaves the line out, so its height goes to
 * the videos; on a phone the heading takes its whole row, and what follows
 * it in a wrapping row goes under it. */
export function PageHeading(props: {
  title: string;
  subtitle?: string;
  /** The least width beside what follows it, on a wider page. */
  minWidth?: number;
}) {
  return (
    <View
      style={{
        flexGrow: 1,
        flexShrink: 1,
        flexBasis: stacks() ? '100%' : 0,
        minWidth:
          stacks() || !props.minWidth ? undefined : grown(props.minWidth, 2),
        gap: 2,
      }}
    >
      <Text
        role="header"
        class="text-foreground font-display"
        style={{
          fontSize: type.heading,
          fontWeight: displayWeight(tv() ? '600' : '700'),
          lineHeight: tv() ? undefined : 32,
          numberOfLines: 1,
        }}
      >
        {props.title}
      </Text>
      <If when={!tv() && props.subtitle}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, lineHeight: 20, numberOfLines: 2}}
        >
          {props.subtitle}
        </Text>
      </If>
    </View>
  );
}

/** A page's heading with its buttons: beside it with their bottoms lined
 * up, or under it on a phone (`PageHeader`, `HeadingLine`). [alone] when
 * the page's rows follow it at once. */
export function HeadingLine(props: {
  gap?: number;
  alone?: boolean;
  children: JSX.Element;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: stacks() ? 'center' : 'flex-end',
        columnGap: props.gap ?? space.md,
        rowGap: space.xs,
        paddingTop: props.alone && !tv() ? space.sm : 0,
        paddingBottom: props.alone ? (tv() ? space.sm : space.lg) : 0,
      }}
    >
      {props.children}
    </View>
  );
}

/** The heading of a page opened from another (`BackHeading`): the way back,
 * its title with [about] and a smaller [note] under it, and its buttons
 * beside it, or under it on a phone. */
export function BackHeading(props: {
  title: string;
  about: string;
  note?: string;
  children?: JSX.Element;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: stacks() ? 'center' : 'flex-end',
        columnGap: space.xs,
        rowGap: stacks() ? space.sm : space.xs,
        marginStart: -space.sm,
        paddingTop: space.sm,
        paddingBottom: space.lg,
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.sm,
          flexGrow: 1,
          flexShrink: 1,
          flexBasis: stacks() ? '100%' : 0,
          minWidth: stacks() ? undefined : grown(160, 2),
        }}
      >
        <Button
          label={keyNames(tr('Back (Alt+←)'))}
          icon="arrowLeft"
          iconOnly
          variant="ghost"
          onPress={() => back()}
        />
        <View style={{flex: 1}}>
          <Text
            role="header"
            class="text-foreground font-display"
            style={{
              fontSize: type.heading,
              lineHeight: 32,
              fontWeight: displayWeight('700'),
              numberOfLines: 2,
            }}
          >
            {props.title}
          </Text>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, lineHeight: 20, numberOfLines: 2}}
          >
            {props.about}
          </Text>
          <If when={props.note}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, lineHeight: 17}}
            >
              {props.note}
            </Text>
          </If>
        </View>
      </View>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: space.xs,
          maxWidth: '100%',
          marginStart: isPhone() ? space.sm : 0,
        }}
      >
        {props.children}
      </View>
    </View>
  );
}
