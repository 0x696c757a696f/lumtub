import {Text} from 'nsh';
import {Button, space, Surface, type} from '../ui';
import type {SaidAction} from '../app/say';

/** The line along the window's bottom, as the Flutter app's: what the app
 * last did, in a word. */
export function StatusBar(props: {text: string; action?: SaidAction | null}) {
  return (
    <Surface
      part="statusBar"
      class="border-t border-border"
      style={{
        height: 26,
        flexDirection: 'row',
        alignItems: 'center',
        paddingHorizontal: space.lg,
      }}
    >
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.caption, numberOfLines: 1}}
      >
        {props.text}
      </Text>
      <If when={props.action}>
        {action => (
          <Button
            label={action().label}
            size="sm"
            variant="ghost"
            onPress={action().run}
          />
        )}
      </If>
    </Surface>
  );
}
