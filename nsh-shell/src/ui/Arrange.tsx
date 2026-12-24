import {signal, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {Button} from './Button';
import {dismiss, Modal} from './Modal';
import {ReorderList} from './ReorderList';
import {space, type} from './tokens';

/** How tall the list of a dialog that arranges is (Flutter's 480 less the
 * line over it). */
export const ARRANGED = 456;

/** A dialog listing [items] to put in order, each dragged to its place or
 * moved to the top (`showArrangeDialog`); [onDone] gets the new order when
 * saved, nothing when cancelled. */
export function Arrange<T>(props: {
  title: string;
  items: T[];
  keyOf: (item: T) => string;
  labelOf: (item: T) => string;
  detailOf?: (item: T) => string;
  onDone: (order?: T[]) => void;
}) {
  const order = signal([...props.items]);
  const move = (from: number, to: number) => {
    const next = [...order()];
    next.splice(to, 0, ...next.splice(from, 1));
    order.set(next);
  };
  return (
    <Modal
      open
      title={props.title}
      width={508}
      filled
      onClose={() => props.onDone()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(() => props.onDone())}
          />
          <Button
            label={tr('Save')}
            variant="primary"
            onPress={() => props.onDone(order())}
          />
        </>
      }
    >
      <Text
        class="text-muted-foreground"
        style={{
          fontSize: type.caption,
          lineHeight: 16,
          marginBottom: space.sm,
        }}
      >
        {tr('Drag to reorder, pin to move to the top.')}
      </Text>
      <ReorderList
        items={order()}
        keyOf={props.keyOf}
        labelOf={props.labelOf}
        rowHeight={props.detailOf ? 64 : 48}
        height={ARRANGED}
        onMove={move}
        row={(item, index) => (
          <>
            <View style={{flex: 1, marginEnd: space.lg}}>
              <Text
                class="text-foreground"
                style={{fontSize: 13, lineHeight: 20, numberOfLines: 1}}
              >
                {props.labelOf(item())}
              </Text>
              <If when={props.detailOf}>
                {detail => (
                  <Text
                    class="text-muted-foreground"
                    style={{
                      fontSize: type.caption,
                      lineHeight: 17,
                      numberOfLines: 1,
                    }}
                  >
                    {detail()(item())}
                  </Text>
                )}
              </If>
            </View>
            <Button
              label={tr('Move to top')}
              accessibilityLabel={`${tr('Move to top')}: ${props.labelOf(item())}`}
              icon="alignTop"
              iconOnly
              variant="ghost"
              disabled={index() === 0}
              onPress={() => move(index(), 0)}
            />
          </>
        )}
      />
    </Modal>
  );
}
