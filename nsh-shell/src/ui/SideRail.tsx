import {type JSX, View} from 'nsh';
import {ResizablePanel, ResizablePanelGroup} from 'nsh/base';

/** A column down the left of a wide page beside its content, as the
 * Flutter app's Explore and Subscriptions have: dragging the gap between
 * them resizes the column between [min] and [max]; [onResize] hears the
 * width to keep. */
export function SideRail(props: {
  width: number;
  min: number;
  max: number;
  label: string;
  onResize: (width: number) => void;
  rail: JSX.Element;
  children?: JSX.Element;
}) {
  return (
    <ResizablePanelGroup
      handleAccessibilityLabel={props.label}
      style={{flex: 1}}
    >
      <ResizablePanel
        size={props.width}
        minSize={props.min}
        maxSize={props.max}
        fixed
        onResize={e => props.onResize(e.size)}
      >
        {props.rail}
      </ResizablePanel>
      <ResizablePanel minSize={240}>
        {/* With the handle's own point, the gap Flutter drags. */}
        <View style={{flex: 1, paddingStart: 7}}>{props.children}</View>
      </ResizablePanel>
    </ResizablePanelGroup>
  );
}
