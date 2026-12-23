import {Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {Button} from './Button';
import {space, type} from './tokens';

/** A failure to load, and the way to try again (`ErrorBanner`). */
export function ErrorBanner(props: {text: string; onRetry: () => void}) {
  return (
    <View
      role="alert"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        justifyContent: 'center',
        gap: space.md,
        padding: space.lg,
      }}
    >
      <Text
        class="text-destructive"
        style={{fontSize: type.body, flexShrink: 1}}
      >
        {props.text}
      </Text>
      <Button
        label={tr('Retry')}
        icon="arrowClockwise"
        variant="secondary"
        onPress={props.onRetry}
      />
    </View>
  );
}
