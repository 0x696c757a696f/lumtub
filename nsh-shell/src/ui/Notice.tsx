import {type JSX, Text, View} from 'nsh';
import {Button} from './Button';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {space, type} from './tokens';

export interface NoticeProps {
  icon: IconName;
  title: string;
  /** A sentence under the title. */
  detail?: string;
  /** The one thing to do about it. */
  action?: {label: string; icon?: IconName; onPress: () => void};
  /** More content after [action], such as chips. */
  extra?: JSX.Element;
}

/** An empty, failed or not-yet-available state, in place of content. */
export function Notice(props: NoticeProps) {
  return (
    <View
      role="alert"
      style={{
        flex: 1,
        alignItems: 'center',
        justifyContent: 'center',
        gap: space.md,
        padding: space.xl,
      }}
    >
      <Icon name={props.icon} size={32} tone="muted-foreground" />
      <Text
        class="text-foreground"
        style={{fontSize: type.title, fontWeight: '600', textAlign: 'center'}}
      >
        {props.title}
      </Text>
      <If when={props.detail}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, textAlign: 'center', maxWidth: 420}}
        >
          {props.detail}
        </Text>
      </If>
      <If when={props.action}>
        {action => (
          <Button
            label={action().label}
            icon={action().icon}
            variant="primary"
            onPress={action().onPress}
          />
        )}
      </If>
      {props.extra}
    </View>
  );
}
