// A part of the window that fails when asked to, beside one that does not
// (App.test.tsx).

import {mount, signal, Text, View} from 'nsh';
import {Button, Guarded} from '../src/ui';

let built = 0;
let broken = false;

function Part() {
  if (broken) throw new Error('it is still broken');
  const count = ++built;
  const failing = signal(false);
  const fail = (forGood: boolean) => {
    broken = forGood;
    failing.set(true);
  };
  const text = (count: number) => {
    if (failing()) throw new Error('it broke');
    return `Built ${count}`;
  };
  return (
    <View>
      <Text>{text(count)}</Text>
      <Button label="Break once" onPress={() => fail(false)} />
      <Button label="Break for good" onPress={() => fail(true)} />
    </View>
  );
}

function Broken() {
  return (
    <View style={{width: 400, height: 300}}>
      <Guarded strict={false}>
        <Part />
      </Guarded>
      <Button label="Mend" onPress={() => (broken = false)} />
    </View>
  );
}

mount(Broken);
