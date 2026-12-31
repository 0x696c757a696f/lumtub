// A text with a soft shadow between two strips, for the App tests.
import {mount, View} from 'nsh';
import {OutlinedText} from '../src/ui';

function Glow() {
  return (
    <View style={{flexDirection: 'row', alignItems: 'flex-start', padding: 40}}>
      <View testID="before" style={{width: 8, height: 48}} />
      <View testID="box">
        <OutlinedText outline={0} style={{fontSize: 20, lineHeight: 30}}>
          Glowing
        </OutlinedText>
      </View>
      <View testID="after" style={{width: 8, height: 48}} />
    </View>
  );
}

mount(Glow);
