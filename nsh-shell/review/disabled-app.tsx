// Controls that are off beside strips that say when a pointer reaches them
// (a turned wheel, which the headless runner gives to what is there), for the
// App tests.
import {type JSX, mount, signal, Text, View} from 'nsh';
import {Button, OnOff} from '../src/ui';

function Beside() {
  const turned = signal('nothing');
  const beside = (name: string, off: JSX.Element) => (
    <View style={{flexDirection: 'row'}}>
      <View
        testID={name}
        onWheel={() => turned.set(name)}
        style={{width: 8, height: 48}}
      />
      {off}
    </View>
  );
  return (
    <View style={{padding: 40, gap: 40}}>
      {beside('button', <Button size="sm" label="Off" disabled />)}
      {beside(
        'switch',
        <OnOff label="Off too" checked disabled onChange={() => {}} />,
      )}
      <Text>{`Turned ${turned()}`}</Text>
    </View>
  );
}

mount(Beside);
