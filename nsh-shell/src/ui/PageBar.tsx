import {type JSX, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {back} from '../app/nav';
import {Button} from './Button';
import {space, type} from './tokens';

/** The top of a page reached from another: a way back (the page before, or
 * [onBack]), the page's [title] and what goes [trailing] it. */
export function PageBar(props: {
  title: string;
  trailing?: JSX.Element;
  onBack?: () => void;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        padding: space.sm,
      }}
    >
      <Button
        label={tr('Back')}
        icon="arrowLeft"
        iconOnly
        variant="ghost"
        onPress={() => (props.onBack ?? back)()}
      />
      <Text
        role="header"
        class="text-foreground"
        style={{
          flex: 1,
          fontSize: type.titleLarge,
          fontWeight: '600',
          numberOfLines: 1,
        }}
      >
        {props.title}
      </Text>
      {props.trailing}
    </View>
  );
}
