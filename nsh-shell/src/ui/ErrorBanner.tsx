import {Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {Button} from './Button';
import {Icon} from './Icon';
import {space, type} from './tokens';

/** A failure to load beside what is there, and the way to try again, or
 * what else has gone wrong (`ErrorBanner`). */
export function ErrorBanner(props: {
  text: string;
  onRetry?: () => void;
  /** What the button says when it does not try again. */
  action?: string;
}) {
  return (
    <View
      role="alert"
      class="bg-danger-wash rounded-lg"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.md,
        paddingVertical: space.sm,
        paddingStart: space.lg,
        paddingEnd: space.sm,
      }}
    >
      <Icon name="warningCircle" size={20} tone="danger-wash-foreground" />
      <Text
        class="text-danger-wash-foreground select-text"
        style={{
          flex: 1,
          fontSize: type.body,
          lineHeight: 20,
          numberOfLines: 8,
        }}
      >
        {props.text}
      </Text>
      <If when={props.onRetry}>
        <Button
          label={props.action ?? tr('Retry')}
          variant="ghost"
          onPress={props.onRetry}
        />
      </If>
    </View>
  );
}
