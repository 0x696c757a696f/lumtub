// Open source licences, read on the device: the list of texts, then the one
// picked.
import {List, resource, signal, Text, View} from 'nsh';
import {Licenses} from 'lumtub-native';
import {tr} from '../app/l10n';
import {scrollKeys} from '../app/page-scroll';
import {Button, PageBar, space, type, smoothWheel} from '../ui';

export function LicensesPage() {
  const picked = signal(-1);
  const names = resource(
    () => true,
    () => Licenses.names(),
  );
  const text = resource(
    () => picked(),
    at => (at < 0 ? Promise.resolve([] as string[]) : Licenses.read(at)),
  );
  return (
    <View style={{flex: 1}}>
      <PageBar title={tr('Open source licenses')} />
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
        <Each of={names() ?? []}>
          {(name, at) => (
            <Button
              label={name()}
              variant={picked() === at() ? 'picked' : 'chip'}
              active={picked() === at()}
              onPress={() => picked.set(at())}
            />
          )}
        </Each>
      </View>
      <List
        smoothWheel={smoothWheel()}
        each={text() ?? []}
        keyExtractor={(_, at) => String(at)}
        estimatedItemSize={60}
        style={{flex: 1}}
        contentStyle={{paddingTop: space.sm, paddingBottom: 40}}
        {...scrollKeys()}
      >
        {line => (
          <Text
            class="text-foreground select-text"
            style={{
              fontSize: type.caption,
              paddingHorizontal: space.lg,
              paddingVertical: space.xs,
            }}
          >
            {line()}
          </Text>
        )}
      </List>
    </View>
  );
}
