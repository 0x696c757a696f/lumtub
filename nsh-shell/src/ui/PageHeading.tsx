import {type JSX, Text, View} from 'nsh';
import {isPhone} from '../app/form';
import {tv} from '../app/tv';
import {space, type} from './tokens';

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
        flexBasis: isPhone() ? '100%' : 0,
        minWidth: isPhone() ? undefined : props.minWidth,
        gap: 2,
      }}
    >
      <Text
        role="header"
        class="text-foreground font-display"
        style={{
          fontSize: type.heading,
          fontWeight: tv() ? '600' : '700',
          lineHeight: tv() ? undefined : 32,
          numberOfLines: 1,
        }}
      >
        {props.title}
      </Text>
      <If when={!tv() && props.subtitle}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, lineHeight: 20, numberOfLines: 1}}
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
        alignItems: isPhone() ? 'center' : 'flex-end',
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
