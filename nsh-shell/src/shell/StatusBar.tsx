import {Text} from 'nsh';
import {componentStatus} from '../app/components';
import {tr} from '../app/l10n';
import {space, Surface, type} from '../ui';

/** The line along the window's bottom, as the Flutter app's: the libmpv in
 * use and how the app is doing. */
export function StatusBar() {
  return (
    <Surface
      part="statusBar"
      plain="bg-topbar border-t border-border/40"
      style={{
        height: 26,
        flexDirection: 'row',
        alignItems: 'center',
        paddingHorizontal: space.lg,
      }}
    >
      <Text
        class="text-statusbar-foreground font-mono"
        style={{fontSize: type.caption, numberOfLines: 1}}
      >
        {`${componentStatus().libmpv ?? 'libmpv'}  ·  ${tr('Ready · Decoding method will be verified during playback')}`}
      </Text>
    </Surface>
  );
}
