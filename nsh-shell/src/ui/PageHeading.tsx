import {type JSX, Text, View} from 'nsh';
import {isPhone} from '../app/form';
import {tr} from '../app/l10n';
import {back} from '../app/nav';
import {tv} from '../app/tv';
import {Button} from './Button';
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
        alignItems: isPhone() ? 'center' : 'flex-end',
        columnGap: space.xs,
        rowGap: isPhone() ? space.sm : space.xs,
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
          flexBasis: isPhone() ? '100%' : 0,
          minWidth: isPhone() ? undefined : 160,
        }}
      >
        <Button
          label={tr('Back (Alt+←)')}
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
              fontWeight: '700',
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
