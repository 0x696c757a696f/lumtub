import {Text, View} from 'nsh';
import {isPhone} from '../app/form';
import {tv} from '../app/tv';
import {type} from './tokens';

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
