// A view for each fault the sweep of the app tests looks for, beside ones
// without (App.test.tsx).

import {mount, Text, View} from 'nsh';
import {Button} from '../src/ui';

function Faulty() {
  return (
    <View style={{width: 400, height: 300, gap: 20, padding: 20}}>
      <View onPress={() => undefined} style={{width: 60, height: 60}}>
        <Text>Bare</Text>
      </View>
      <View
        role="button"
        onPress={() => undefined}
        style={{width: 60, height: 60}}
      />
      <View
        role="button"
        accessibilityLabel="Small"
        onPress={() => undefined}
        hitSlop={4}
        style={{width: 20, height: 20}}
      />
      <View
        role="button"
        onPress={() => undefined}
        style={{width: 60, height: 60}}
      >
        <Text style={{numberOfLines: 1}}>Words too long for their room</Text>
      </View>
      <Button label="Sound" onPress={() => undefined} />
    </View>
  );
}

mount(Faulty);
