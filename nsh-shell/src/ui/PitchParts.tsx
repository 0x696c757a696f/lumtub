// The pieces of the learning pack's sales page (lib/ui/learning/
// learning_pitch.dart): a feature with its icon, the price, the trial's
// bar and the still of a tapped word.
import {Text, View} from 'nsh';
import {cardInk, cardQuiet, GlassCard, WORD_COLORS} from './GlassCard';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {Meter} from './Panel';
import {space, type} from './tokens';
import {tint} from './colors';

/** A feature of the pack: its icon in a tinted tile, its title and a line. */
export function Feature(props: {
  icon: IconName;
  title: string;
  detail: string;
  width: number;
}) {
  return (
    <View
      style={{
        width: props.width,
        flexDirection: 'row',
        alignItems: 'flex-start',
        gap: space.md,
      }}
    >
      <View
        class="bg-primary/12 rounded-(--radius)"
        style={{
          width: 40,
          height: 40,
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Icon name={props.icon} size={20} tone="primary" />
      </View>
      <View style={{flex: 1, gap: 2}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '700'}}
        >
          {props.title}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 19}}
        >
          {props.detail}
        </Text>
      </View>
    </View>
  );
}

/** A line with a tick before it. */
export function Assurance(props: {text: string}) {
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}>
      <Icon name="checkCircle" size={16} color={WORD_COLORS.learning} />
      <Text class="text-foreground" style={{fontSize: type.body}}>
        {props.text}
      </Text>
    </View>
  );
}

/** The price: the pre-sale price big, the price after launch struck
 * through beside it, and that it is paid once. */
export function PriceTag(props: {
  price: string;
  was: string;
  pre: string;
  once: string;
  until?: string;
  size?: number;
}) {
  const small = type.caption + 1;
  return (
    <Text>
      <Text
        class="text-primary"
        style={{fontSize: small, fontWeight: '600'}}
      >{`${props.pre} `}</Text>
      <Text
        class="text-primary"
        style={{fontSize: props.size ?? 16, fontWeight: '700'}}
      >
        {props.price}
      </Text>
      <Text
        class="text-muted-foreground"
        style={{fontSize: small, textDecorationLine: 'line-through'}}
      >{`  ${props.was}`}</Text>
      <Text
        class="text-muted-foreground"
        style={{fontSize: small}}
      >{`  ${props.once}`}</Text>
      <If when={props.until}>
        {until => (
          <Text
            class="text-primary"
            style={{fontSize: small}}
          >{`\n${until()}`}</Text>
        )}
      </If>
    </Text>
  );
}

/** How much of the free trial is used. */
export function TrialBar(props: {used: number}) {
  return (
    <View style={{maxWidth: 320}}>
      <Meter value={props.used} />
    </View>
  );
}

/** What a tap on a subtitle word gives, drawn as a still: a frame of a
 * video, its line with the word picked, and the word's card above it. */
export function PitchDemo(props: {
  source: string;
  word: string;
  phonetic: string;
  meaning: string;
  add: string;
  before: string;
  after: string;
}) {
  return (
    <View
      accessible={false}
      style={{
        width: '100%',
        maxWidth: 480,
        aspectRatio: 16 / 10,
        borderRadius: 16,
        overflow: 'hidden',
        alignItems: 'center',
        justifyContent: 'flex-end',
        paddingBottom: space.lg,
        gap: space.xs,
        backgroundImage: `linear-gradient(135deg, ${tint('poster-start')}, ${tint('poster-middle')} 55%, ${tint('poster-end')})`,
      }}
    >
      {/* The accent's glow at the top right. */}
      <View
        style={{
          position: 'absolute',
          right: 0,
          top: 0,
          width: '60%',
          height: '70%',
          backgroundImage: `radial-gradient(farthest-side at top right, ${tint('primary', 0.35)}, ${tint('primary', 0)})`,
        }}
      />
      <View
        style={{
          position: 'absolute',
          left: space.lg,
          top: space.lg,
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.xs,
        }}
      >
        <Icon name="playCircle" size={16} color={tint('on-video', 0.72)} />
        <Text style={{color: tint('on-video', 0.72), fontSize: type.caption}}>
          {props.source}
        </Text>
      </View>
      <GlassCard width={256}>
        <View style={{padding: space.md, gap: space.xs}}>
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'baseline',
              gap: space.sm,
            }}
          >
            <Text
              style={{
                color: cardInk(),
                fontSize: type.heading,
                fontWeight: '700',
              }}
            >
              {props.word}
            </Text>
            <Text style={{flex: 1, color: cardQuiet(), numberOfLines: 1}}>
              {props.phonetic}
            </Text>
            <Icon name="speakerHigh" size={16} color={tint('on-video', 0.75)} />
          </View>
          <Text style={{color: tint('on-video', 0.92), fontSize: type.body}}>
            {props.meaning}
          </Text>
          <View
            style={{
              alignSelf: 'flex-start',
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.xs,
              paddingHorizontal: 10,
              paddingVertical: space.xs,
              borderRadius: 999,
              backgroundColor: tint('learn', 0x2e / 255),
            }}
          >
            <Icon name="plus" size={14} color={WORD_COLORS.learning} />
            <Text
              style={{
                color: WORD_COLORS.learning,
                fontSize: type.caption,
                fontWeight: '600',
                numberOfLines: 1,
              }}
            >
              {props.add}
            </Text>
          </View>
        </View>
      </GlassCard>
      {/* Points from the card to the word's line. */}
      <View style={{marginVertical: -space.sm}}>
        <Icon name="caretDown" fill size={20} color={tint('video', 0.58)} />
      </View>
      <View
        style={{
          paddingHorizontal: space.md,
          paddingVertical: 6,
          borderRadius: 8,
          backgroundColor: tint('video', 0.58),
        }}
      >
        <Text
          style={{
            color: tint('on-video'),
            fontSize: type.large,
            fontWeight: '600',
          }}
        >
          {props.before}
          <Text
            style={{
              color: WORD_COLORS.learning,
              textDecorationLine: 'underline',
            }}
          >
            {props.word}
          </Text>
          {props.after}
        </Text>
      </View>
    </View>
  );
}
