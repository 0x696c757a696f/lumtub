// A look to choose, drawn as a small window with its name under it (the
// Flutter app's `SkinCard` and `SchemeCard`).
import {type JSX, signal, Text, View} from 'nsh';
import {tint} from './colors';
import {Icon} from './Icon';
import {Pressable} from './Pressable';
import {tip} from './Tip';
import {moving, space, type} from './tokens';

/** The card of a look called [name], its picture [children] [width] by
 * [height]. One that [lifts] comes forward a little under the pointer. */
export function LookCard(props: {
  name: string;
  width: number;
  height: number;
  selected: boolean;
  lifts?: boolean;
  /** Which sides it has, in small words under its name. */
  sides?: string;
  note?: string;
  onPress: () => void;
  children?: JSX.Element;
}) {
  const hovered = signal(false);
  const lifted = () => !!props.lifts && hovered();
  return (
    <Pressable
      look="card"
      role="button"
      selected={props.selected}
      accessibilityLabel={props.name}
      tooltip={tip(props.note)}
      onPress={props.onPress}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
      style={{width: props.width, alignItems: 'center'}}
    >
      <View
        class={moving('transition-transform')}
        style={{
          width: props.width,
          height: props.height,
          borderRadius: CORNER,
          overflow: 'hidden',
          transform: [{scale: lifted() ? 1.03 : 1}],
          boxShadow: lifted()
            ? `0 4px 12px ${tint('shadow', 0.18)}`
            : undefined,
        }}
      >
        {props.children}
        {/* Over the picture, which keeps its size as the line grows. */}
        <View
          class={
            props.selected
              ? 'border-primary'
              : lifted()
                ? 'border-muted-foreground'
                : 'border-border'
          }
          style={{
            position: 'absolute',
            top: 0,
            left: 0,
            right: 0,
            bottom: 0,
            borderRadius: CORNER,
            borderWidth: props.selected ? 2.5 : lifted() ? 1.5 : 1,
          }}
        />
      </View>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.xs,
          paddingTop: space.xs,
          maxWidth: '100%',
        }}
      >
        <If when={props.selected}>
          <Icon name="checkCircle" fill size={14} tone="primary" />
        </If>
        <Text
          class={props.selected ? 'text-primary' : 'text-muted-foreground'}
          style={{
            flexShrink: 1,
            fontSize: type.caption,
            lineHeight: 17,
            fontWeight: props.selected ? '600' : '400',
            numberOfLines: 1,
          }}
        >
          {props.name}
        </Text>
      </View>
      <If when={props.sides}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.small, lineHeight: 16, fontWeight: '600'}}
        >
          {props.sides}
        </Text>
      </If>
      <If when={props.note}>
        <Text
          class="text-muted-foreground"
          style={{
            fontSize: type.small,
            lineHeight: 16,
            textAlign: 'center',
            numberOfLines: 2,
          }}
        >
          {props.note}
        </Text>
      </If>
    </Pressable>
  );
}

const CORNER = 8;
