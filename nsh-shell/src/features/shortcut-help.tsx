// The dialog listing the keys of every action (lib/ui/player_shortcuts.dart
// `showShortcutHelp`).
import {keymap, Scroll, signal, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {shortcutKeys} from '../app/shortcuts';
import {dismiss, Button, Modal, space, type} from '../ui';
import {shortcutNames} from './settings';

/** Whether the help is showing. */
export const shortcutHelpOpen = signal(false);

interface Row {
  action: string;
  title: string;
  keys: string;
}

/** Each action that has keys now, with the keys as they are written. */
function rows(): Row[] {
  return shortcutNames().flatMap(({action, title}) => {
    const keys = shortcutKeys().find(a => a.action === action)?.keys ?? [];
    return keys.length > 0
      ? [{action, title, keys: keys.map(k => keymap.label(k)).join(', ')}]
      : [];
  });
}

export function ShortcutHelp() {
  return (
    <Modal
      open={shortcutHelpOpen()}
      title={tr('Keyboard shortcuts')}
      width={460}
      onClose={() => shortcutHelpOpen.set(false)}
      actions={
        <Button
          label={tr('Close')}
          variant="ghost"
          onPress={() => dismiss(() => shortcutHelpOpen.set(false))}
        />
      }
    >
      <Scroll style={{maxHeight: 420}}>
        <Each of={rows()} key={(r: Row) => r.action}>
          {row => (
            <View
              style={{
                flexDirection: 'row',
                gap: space.md,
                paddingVertical: space.xs,
              }}
            >
              <Text
                class="text-muted-foreground font-mono"
                style={{fontSize: type.caption, width: 150}}
              >
                {row().keys}
              </Text>
              <Text
                class="text-foreground"
                style={{fontSize: type.caption, flex: 1}}
              >
                {row().title}
              </Text>
            </View>
          )}
        </Each>
      </Scroll>
    </Modal>
  );
}
