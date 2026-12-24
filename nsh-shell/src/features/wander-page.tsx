// What Wander's own pages share: the collections, and the pool and rules
// (lib/ui/wander/wander_collections_page.dart).
import {fontScale, type JSX, Scroll, signal, Text, View} from 'nsh';
import {isPhone} from '../app/form';
import {scrollKeys} from '../app/page-scroll';
import {tv} from '../app/tv';
import {PageBar, space, type} from '../ui';

/** The widest the pages read, their margins with them. */
const PAGE_WIDTH = 960;
/** Room under a page. */
const FOOT = 48;
/** Larger text needs more room, up to a point. */
const GROWS = 1.35;

/** Counts the changes to the collections: Wander's page asks for them
 * again. */
export const changes = signal(0);

/** [width] in points, more for larger text (`textGrowth`). */
export const grown = (width: number) => width * Math.min(fontScale(), GROWS);

/** A page of Wander's: a way back and a scrolling column, whose width its
 * [children] are told. */
export function WanderPage(props: {
  title: string;
  children: (width: () => number) => JSX.Element;
}) {
  const width = signal(0);
  const sides = () => (tv() ? space.xxl : isPhone() ? space.lg : space.xl);
  return (
    <View style={{flex: 1}}>
      <PageBar title={props.title} />
      <Scroll
        {...scrollKeys()}
        style={{flex: 1}}
        contentStyle={{
          paddingHorizontal: sides(),
          paddingTop: space.lg,
          paddingBottom: FOOT,
          alignItems: 'center',
        }}
      >
        <View
          onLayout={e => width.set(e.bounds.size.width)}
          style={{width: '100%', maxWidth: PAGE_WIDTH - 2 * sides()}}
        >
          {props.children(width)}
        </View>
      </Scroll>
    </View>
  );
}

/** What a part of a page is about, with a line under it. */
export function Heading(props: {
  mark?: JSX.Element;
  title: string;
  subtitle: string;
}) {
  return (
    <View
      style={{
        gap: space.xs,
        paddingTop: space.xxl,
        paddingBottom: space.md,
      }}
    >
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        {props.mark}
        <Text
          role="header"
          class="text-foreground"
          style={{
            flex: 1,
            fontSize: type.title,
            lineHeight: 24,
            fontWeight: '700',
          }}
        >
          {props.title}
        </Text>
      </View>
      <Small text={props.subtitle} />
    </View>
  );
}

/** Small words that explain. */
export function Small(props: {text: string}) {
  return (
    <Text
      class="text-muted-foreground"
      style={{fontSize: type.caption, lineHeight: 16}}
    >
      {props.text}
    </Text>
  );
}
