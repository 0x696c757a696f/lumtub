import {type JSX, Text, View} from 'nsh';
import {Dialog} from 'nsh/base';
import {space, type} from './tokens';
import {TvLayer} from '../app/tv';

/** A dialog over the page (`showAppDialog`'s AlertDialog): a title, the
 * content and the actions at its end. Escape and a press beside it close
 * it through [onClose]. */
export function Modal(props: {
  open: boolean;
  title: string;
  onClose: () => void;
  width?: number;
  children?: JSX.Element;
  actions?: JSX.Element;
}) {
  return (
    <Dialog
      open={props.open}
      animation="fade"
      accessibilityLabel={props.title}
      onOpenChange={e => {
        if (!e.open) props.onClose();
      }}
      backdropClass="bg-scrim/40"
      class="bg-popover border border-border rounded-(--radius-lg)"
      style={{
        marginHorizontal: 'auto',
        marginTop: '10%',
        width: props.width ?? 420,
        maxWidth: '92%',
        maxHeight: '80%',
        padding: space.xl,
        gap: space.md,
      }}
    >
      <Text
        role="header"
        class="text-popover-foreground"
        style={{fontSize: type.title, fontWeight: '600'}}
      >
        {props.title}
      </Text>
      <TvLayer.Provider value="none">
        {props.children}
        <View
          style={{
            flexDirection: 'row',
            justifyContent: 'flex-end',
            gap: space.sm,
          }}
        >
          {props.actions}
        </View>
      </TvLayer.Provider>
    </Dialog>
  );
}
