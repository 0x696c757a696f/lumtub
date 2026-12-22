import {Scroll, signal, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {Button} from './Button';
import {Icon} from './Icon';
import {dismiss, Modal} from './Modal';
import {space, type} from './tokens';

/** A dialog listing [items] to put in order, each moved up, down or to the
 * top (`showArrangeDialog`); [onDone] gets the new order when saved,
 * nothing when cancelled. */
export function Arrange<T>(props: {
  title: string;
  items: T[];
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
      width={460}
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
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr('Drag to reorder, pin to move to the top.')}
      </Text>
      <Scroll style={{height: 420}}>
        <Each of={order()}>
          {(item, i) => (
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.xs,
                paddingVertical: space.xs,
              }}
            >
              <Icon name="dotsSixVertical" size={18} tone="muted-foreground" />
              <View style={{flex: 1}}>
                <Text
                  class="text-foreground"
                  style={{fontSize: type.body, numberOfLines: 1}}
                >
                  {props.labelOf(item())}
                </Text>
                <If when={props.detailOf}>
                  {detail => (
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption, numberOfLines: 1}}
                    >
                      {detail()(item())}
                    </Text>
                  )}
                </If>
              </View>
              <Button
                label={tr('Drag to reorder')}
                accessibilityLabel={`${tr('Drag to reorder')}: ${props.labelOf(item())}`}
                icon="caretUp"
                iconOnly
                variant="ghost"
                size="sm"
                disabled={i() === 0}
                onPress={() => move(i(), i() - 1)}
              />
              <Button
                label={tr('Drag to reorder')}
                accessibilityLabel={`${tr('Drag to reorder')}: ${props.labelOf(item())}`}
                icon="caretDown"
                iconOnly
                variant="ghost"
                size="sm"
                disabled={i() === order().length - 1}
                onPress={() => move(i(), i() + 1)}
              />
              <Button
                label={tr('Move to top')}
                accessibilityLabel={`${tr('Move to top')}: ${props.labelOf(item())}`}
                icon="alignTop"
                iconOnly
                variant="ghost"
                size="sm"
                disabled={i() === 0}
                onPress={() => move(i(), 0)}
              />
            </View>
          )}
        </Each>
      </Scroll>
    </Modal>
  );
}
