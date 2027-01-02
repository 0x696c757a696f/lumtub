import {Text} from 'nsh';
import {componentsSaid, componentStatus} from '../app/components';
import {tr} from '../app/l10n';
import {space, Surface, type} from '../ui';

/** The line along the window's bottom, as the Flutter app's: the libmpv in
 * use and how the app is doing. */
export function StatusBar() {
  /** What the components are doing, or how that ended (Flutter `status`). */
  const doing = () => {
    const now = componentStatus();
    const told = componentsSaid();
    // With no yt-dlp yet (offline on the first start) the check's own
    // sentence stays, as after lib/tool_manager.dart `checkUpdates`: the app
    // works, and yt-dlp comes once the network is back.
    if (told && (now.checking || !now.ytDlp)) return told;
    return tr('Ready · Decoding method will be verified during playback');
  };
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
        {`${componentStatus().libmpv ?? 'libmpv'}  ·  ${doing()}`}
      </Text>
    </Surface>
  );
}
