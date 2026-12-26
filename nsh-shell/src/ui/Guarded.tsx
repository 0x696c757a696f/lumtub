import {Logs} from 'lumtub-native';
import {ErrorBoundary, type JSX, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {Button} from './Button';
import {space, type} from './tokens';

/** A part that fails again this soon after it was built anew is given up. */
const AGAIN_MS = 2000;

/** Its children, built anew once something in them failed, and a short note
 * in their place when that fails too (`BuildErrorBox`), so the rest of the
 * window goes on. [strict], as in debug builds, lets the failure through. */
export function Guarded(props: {strict?: boolean; children?: JSX.Element}) {
  let last = -Infinity;
  const failed = (error: unknown, again: () => void) => {
    if (props.strict ?? Logs.strict()) throw error;
    // The engine's stack names the places only, not what went wrong.
    const what =
      error instanceof Error
        ? `${error.name}: ${error.message}\n${error.stack ?? ''}`
        : String(error);
    Logs.write('error', `A part of the window failed: ${what}`);
    const now = performance.now();
    const givenUp = now - last < AGAIN_MS;
    last = now;
    if (!givenUp) setTimeout(again);
    return (
      <If when={givenUp}>
        <View
          role="alert"
          class="border border-border rounded-lg"
          style={{alignItems: 'center', gap: space.sm, padding: space.lg}}
        >
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.menu, textAlign: 'center'}}
          >
            {tr(
              'This part could not be shown; the details are in the error log',
            )}
          </Text>
          <Button label={tr('Retry')} variant="ghost" onPress={again} />
        </View>
      </If>
    );
  };
  return <ErrorBoundary fallback={failed}>{props.children}</ErrorBoundary>;
}
