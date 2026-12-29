import {platform} from 'nsh';
import {createNavStack, NavPage, NavStack} from 'nsh/base';

/** The way a phone's screen is held; empty while it turns with the phone. */
export type Held = '' | 'portrait' | 'landscape';

/** Turns an iPhone's screen [way]. iOS takes that only from a page of a
 * navigation stack in the window, so an empty one is in it for as long. */
export function HeldScreen(props: {way: Held}) {
  if (platform.os !== 'ios') return null;
  const stack = createNavStack(['held']);
  return (
    <If when={props.way || null}>
      {way => (
        <NavStack state={stack} style={{position: 'absolute', width: 0}}>
          {() => (
            <NavPage
              headerVisible={false}
              ios={{supportedOrientations: [way()]}}
            />
          )}
        </NavStack>
      )}
    </If>
  );
}
