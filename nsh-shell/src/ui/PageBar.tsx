import {type JSX, platform, signal, Text} from 'nsh';
import {rtl, tr} from '../app/l10n';
import {back} from '../app/nav';
import {Button} from './Button';
import {labelWidth} from './FittingTabs';
import {Surface} from './Surface';
import {space, type} from './tokens';

/** Its height, in points (Material's `AppBar`), and where its title starts:
 * after the back button's own 56. */
const HEIGHT = 56;
const TITLE_START = 72;
const BACK = 40;
/** The line height of a title in two lines, in points. */
const TWO_LINES = 20;
/** The size [labelWidth] measures at. */
const MEASURED = 14;
/** The most its title grows with the system's text size. */
const TITLE_GROWS = 1.34;
/** Apple's systems go back by a chevron, the others by an arrow
 * (Material's `BackButtonIcon`). */
const APPLE = platform.os === 'ios' || platform.os === 'macos';

/** The top of a page reached from another: a way back (the page before, or
 * [onBack]), the page's [title] and what goes [trailing] it. A title too
 * long for its room stands smaller, in two lines. */
export function PageBar(props: {
  title: string;
  trailing?: JSX.Element;
  onBack?: () => void;
}) {
  const room = signal(0);
  const long = () =>
    room() > 0 &&
    (labelWidth(props.title) * type.titleLarge) / MEASURED > room() * 1.1;
  return (
    <Surface
      part="topBar"
      style={{
        height: HEIGHT,
        flexDirection: 'row',
        alignItems: 'center',
        paddingHorizontal: space.sm,
      }}
    >
      <Button
        label={tr('Back')}
        icon={APPLE ? (rtl() ? 'caretRight' : 'caretLeft') : 'arrowLeft'}
        iconOnly
        variant="bar"
        onPress={() => (props.onBack ?? back)()}
      />
      <Text
        role="header"
        class="text-topbar-foreground"
        maxFontSizeMultiplier={TITLE_GROWS}
        onLayout={e => room.set(e.bounds.size.width)}
        style={{
          flex: 1,
          marginStart: TITLE_START - BACK - space.sm,
          fontSize: long() ? type.title : type.titleLarge,
          lineHeight: long() ? TWO_LINES : undefined,
          fontWeight: '600',
          numberOfLines: long() ? 2 : 1,
        }}
      >
        {props.title}
      </Text>
      {props.trailing}
    </Surface>
  );
}
