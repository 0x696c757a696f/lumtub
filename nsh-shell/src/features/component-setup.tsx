import {Text, View} from 'nsh';
import {retrySetup, setupError} from '../app/components';
import {tr, trMessage} from '../app/l10n';
import {Notice, space, type, ProgressBar} from '../ui';

/** What the first start shows while yt-dlp and Deno are downloaded, and
 * when that fails, with Retry (lib/ui/app_shell.dart `_SetupView`). */
export function ComponentSetup() {
  return (
    <View
      class="bg-background"
      style={{
        position: 'absolute',
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
      }}
    >
      <If
        when={setupError()}
        else={
          <View
            role="alert"
            style={{
              flex: 1,
              alignItems: 'center',
              justifyContent: 'center',
              gap: space.md,
              padding: space.xl,
            }}
          >
            <Text
              class="text-foreground"
              style={{
                fontSize: type.title,
                fontWeight: '600',
                textAlign: 'center',
              }}
            >
              {tr('Preparing player components')}
            </Text>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.body, textAlign: 'center', maxWidth: 420}}
            >
              {tr(
                '{0}\nThe first run downloads components from GitHub; after that Lumtub can start offline.',
                tr('Preparing components…'),
              )}
            </Text>
            <View style={{width: 240}}>
              <ProgressBar
                value={0}
                indeterminate
                label={tr('Preparing player components')}
              />
            </View>
          </View>
        }
      >
        {error => (
          <Notice
            failed
            icon="warningCircle"
            title={tr('Component installation ran into a problem')}
            detail={trMessage(error())}
            action={{
              label: tr('Retry'),
              icon: 'arrowsClockwise',
              onPress: retrySetup,
            }}
          />
        )}
      </If>
    </View>
  );
}
