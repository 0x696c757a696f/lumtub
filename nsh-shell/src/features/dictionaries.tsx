import {signal, Text, View} from 'nsh';
import type {PackRow} from 'lumtub-native';
import {grown} from '../app/form';
import {tr} from '../app/l10n';
import {learningState} from '../app/learning';
import {Button, dismiss, Modal, space, tint, type} from '../ui';
import {
  PackAction,
  packName,
  packSample,
  packStatus,
} from './learning-settings';

/** The least width of a language's cell; as many stand in a row as fit. */
const CELL = 256;

/** Every language's dictionary, to download or delete
 * (`_showDictionaries`, lib/ui/learning/learning_dashboard.dart). */
export function Dictionaries(props: {open: boolean; onClose: () => void}) {
  const width = signal(0);
  const columns = () =>
    Math.min(3, Math.max(1, Math.floor(width() / grown(CELL, 2))));
  return (
    <Modal
      open={props.open}
      title={tr('Dictionaries')}
      width={760}
      onClose={props.onClose}
      actions={
        <Button
          label={tr('Close')}
          variant="ghost"
          onPress={() => dismiss(props.onClose)}
        />
      }
    >
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr('Download the languages you watch; then everything works offline')}
      </Text>
      <View
        onLayout={e => width.set(e.bounds.size.width)}
        style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}
      >
        <Each of={learningState().packs} key={(p: PackRow) => p.language}>
          {pack => (
            <View
              style={{
                width: (width() - space.md * (columns() - 1)) / columns() - 0.5,
              }}
            >
              <PackCell pack={pack()} />
            </View>
          )}
        </Each>
      </View>
    </Modal>
  );
}

/** One language (`_PackCell`): its sample, its name and how its dictionary
 * stands, in the accent once it is there. */
function PackCell(props: {pack: PackRow}) {
  const on = () =>
    ['ready', 'downloaded', 'loading'].includes(props.pack.state);
  return (
    <View
      class={`border rounded-(--radius) ${on() ? '' : 'border-border'}`}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.md,
        paddingVertical: space.sm,
        paddingLeft: space.md,
        paddingRight: space.xs,
        backgroundColor: on() ? tint('primary', 0.06) : undefined,
        borderColor: on() ? tint('primary', 0.5) : undefined,
      }}
    >
      <View
        accessible={false}
        class={`rounded-(--radius) ${on() ? 'bg-primary' : 'bg-raised'}`}
        style={{
          width: 36,
          height: 36,
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Text
          class={on() ? 'text-primary-foreground' : 'text-muted-foreground'}
          style={{fontSize: type.body, fontWeight: '700'}}
        >
          {packSample(props.pack.language)}
        </Text>
      </View>
      <View style={{flex: 1}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '600', numberOfLines: 1}}
        >
          {packName(props.pack.language)}
        </Text>
        <Text
          class={
            props.pack.state === 'failed'
              ? 'text-destructive'
              : 'text-muted-foreground'
          }
          style={{
            fontSize: type.caption,
            // Why it failed is a sentence, read whole.
            numberOfLines: props.pack.state === 'failed' ? undefined : 1,
          }}
        >
          {packStatus(props.pack)}
        </Text>
      </View>
      <PackAction pack={props.pack} />
    </View>
  );
}
