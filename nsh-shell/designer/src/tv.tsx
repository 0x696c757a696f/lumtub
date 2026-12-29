// Lumtub on a TV, as docs/TV.md lays it out: the side menu, the focused
// video's details at the top, rows of large cards that grow and take a ring
// under the remote (here the pointer), and the player's bars.
import {Scroll, signal, Text, View} from 'nsh';
import {VIDEOS, Words} from './preview';
import {Icon, Ornaments, SkinBox, draws} from './skin';
import {num, page, tok} from './state';
import type {IconName} from '../../src/ui/icons';

/** The TV layout's sizes (docs/TV.md): the picture's safe area, the closed
 * menu, a card, and how a focused one grows. */
const SAFE_X = 48;
const SAFE_Y = 27;
const NAV = 72;
const CARD = 180;
const GAP = 16;
const HERO = 172;
const FOCUS_SCALE = 1.06;
const FOCUS_RING = 3;
const FOCUS_MIN = 56;

const MENU: [IconName, string][] = [
  ['magnifyingGlass', 'Search'],
  ['house', 'Home'],
  ['compass', 'Explore'],
  ['stack', 'Subscriptions'],
  ['clockCounterClockwise', 'History'],
  ['filmReel', 'Playlists'],
  ['arrowCircleDown', 'Downloads'],
];

const focused = signal(0);

function Menu() {
  const at = signal(-1);
  return (
    <View
      style={{
        position: 'absolute',
        left: 0,
        top: 0,
        bottom: 0,
        width: NAV,
        alignItems: 'center',
        justifyContent: 'center',
        gap: 4,
      }}
    >
      <Each of={MENU}>
        {(item, index) => (
          <View
            role="button"
            accessibilityLabel={item()[1]}
            onMouseEnter={() => at.set(index())}
            onMouseLeave={() => at.set(-1)}
            style={{
              width: FOCUS_MIN,
              height: FOCUS_MIN - 8,
              borderRadius: num('radius-lg'),
              alignItems: 'center',
              justifyContent: 'center',
              backgroundColor:
                at() === index()
                  ? tok('tv-focus')
                  : index() === 1
                    ? tok('tv-chosen')
                    : undefined,
            }}
          >
            <Icon
              name={item()[0]}
              size={24}
              fill={index() === 1}
              color={at() === index() ? tok('tv-focus-foreground') : tok('foreground')}
            />
          </View>
        )}
      </Each>
      <View style={{position: 'absolute', bottom: 0}}>
        <Icon name="gear" size={24} color={tok('foreground')} />
      </View>
    </View>
  );
}

function Card(props: {at: number}) {
  const video = () => VIDEOS[props.at];
  const on = () => focused() === props.at;
  return (
    <SkinBox
      part={on() && draws('card:focused') ? 'card:focused' : 'card'}
      radius={num('radius-lg')}
      label={video()[0]}
      onPress={() => page.set('watch')}
      onEnter={() => focused.set(props.at)}
      style={{
        width: CARD,
        padding: draws('card') ? num('card-padding') : 0,
        scale: on() ? FOCUS_SCALE : 1,
      }}
    >
      <View
        style={{
          aspectRatio: 16 / 9,
          borderRadius: num('radius-thumbnail'),
          backgroundImage: `linear-gradient(135deg, ${video()[3]}, ${video()[4]})`,
          overflow: 'hidden',
          borderWidth: on() ? FOCUS_RING : 0,
          borderColor: tok('foreground'),
        }}
      >
        <SkinBox
          part="durationBadge"
          radius={4}
          style={{
            position: 'absolute',
            right: 8,
            bottom: 8,
            paddingHorizontal: 5,
            paddingVertical: 2,
            backgroundColor: draws('durationBadge') ? undefined : '#000000bf',
          }}
        >
          <Words color={tok('duration-foreground') || '#ffffff'} size={12} weight={600} face="font-mono">
            {video()[2]}
          </Words>
        </SkinBox>
      </View>
      <View style={{height: 8}} />
      <Words
        color={tok('foreground')}
        size={14}
        weight={on() ? 600 : 500}
        lines={2}
        style={{lineHeight: 20, height: 40}}
      >
        {video()[0]}
      </Words>
      <Words color={tok('muted-foreground')} size={12} lines={1}>
        {video()[1]}
      </Words>
    </SkinBox>
  );
}

function Row(props: {title: string; from: number; count: number}) {
  const places = Array.from({length: props.count}, (_, index) => props.from + index);
  return (
    <View>
      <View style={{paddingLeft: 24, paddingTop: 16, paddingBottom: 8}}>
        <Words color={tok('foreground')} size={22} weight={600} face="font-display">
          {props.title}
        </Words>
      </View>
      <Scroll horizontal>
        <View
          style={{flexDirection: 'row', gap: GAP, paddingHorizontal: 24, paddingVertical: 16}}
        >
          <Each of={places}>{at => <Card at={at()} />}</Each>
        </View>
      </Scroll>
    </View>
  );
}

function Home() {
  const video = () => VIDEOS[focused()] ?? VIDEOS[0];
  return (
    <View style={{flex: 1, marginLeft: NAV}}>
      <View
        style={{
          height: HERO,
          justifyContent: 'flex-end',
          paddingLeft: 24,
          paddingRight: 32,
          paddingTop: 16,
          paddingBottom: 8,
          gap: 4,
        }}
      >
        <Words color={tok('muted-foreground')} size={14} weight={600}>
          {video()[1]}
        </Words>
        <Words color={tok('foreground')} size={28} weight={600} lines={2} face="font-display">
          {video()[0]}
        </Words>
        <Words color={tok('muted-foreground')} size={14}>
          {`86K views · 3 days ago · ${video()[2]}`}
        </Words>
      </View>
      <Scroll style={{flex: 1}}>
        <Row title="Continue watching" from={0} count={6} />
        <Row title="Recommended" from={6} count={6} />
      </Scroll>
    </View>
  );
}

const BUTTONS: [IconName, string][] = [
  ['pauseFill', 'Pause'],
  ['closedCaptioning', 'Subtitles'],
  ['speedometer', 'Speed'],
  ['highDefinition', 'Quality'],
  ['slidersHorizontal', 'More settings'],
  ['arrowLeft', 'Back'],
];

function Player() {
  const video = () => VIDEOS[focused()] ?? VIDEOS[0];
  const at = signal(0);
  return (
    <View
      style={{
        flex: 1,
        backgroundImage: `linear-gradient(135deg, ${video()[3]}, ${video()[4]})`,
      }}
    >
      <View
        style={{
          flex: 1,
          paddingHorizontal: SAFE_X,
          paddingVertical: SAFE_Y,
          backgroundImage:
            'linear-gradient(180deg, #000000bf 0%, #00000000 40%, #000000bf 100%)',
        }}
      >
        <Words color="#ffffff" size={28} weight={600} lines={2} face="font-display">
          {video()[0]}
        </Words>
        <Words color="#ffffffb3" size={16} weight={500} style={{marginTop: 4}}>
          {video()[1]}
        </Words>
        <View style={{flex: 1}} />
        <View style={{height: 4, borderRadius: 2, backgroundColor: '#ffffff3d'}}>
          <View
            style={{
              width: '36%',
              height: 4,
              borderRadius: 2,
              backgroundColor: tok('progress'),
            }}
          />
        </View>
        <Words color="#ffffff" size={14} style={{marginTop: 4}}>
          {`15:12 / ${video()[2]}`}
        </Words>
        <View style={{flexDirection: 'row', marginTop: 8}}>
          <Each of={BUTTONS}>
            {(button, index) => (
              <View style={{width: FOCUS_MIN + 16, alignItems: 'center', gap: 4}}>
                <View
                  role="button"
                  accessibilityLabel={button()[1]}
                  onMouseEnter={() => at.set(index())}
                  onPress={() => {
                    if (button()[1] === 'Back') page.set('home');
                  }}
                  style={{
                    width: FOCUS_MIN,
                    height: FOCUS_MIN,
                    borderRadius: FOCUS_MIN / 2,
                    alignItems: 'center',
                    justifyContent: 'center',
                    scale: at() === index() ? FOCUS_SCALE : 1,
                    backgroundColor: at() === index() ? '#ffffff' : '#ffffff33',
                  }}
                >
                  <Icon
                    name={button()[0]}
                    size={26}
                    fill
                    color={at() === index() ? '#000000' : '#ffffff'}
                  />
                </View>
                <Text
                  allowFontScaling={false}
                  style={{
                    color: '#ffffff',
                    fontSize: 12,
                    numberOfLines: 1,
                    opacity: at() === index() ? 1 : 0,
                  }}
                >
                  {button()[1]}
                </Text>
              </View>
            )}
          </Each>
        </View>
      </View>
    </View>
  );
}

/** Lumtub's TV picture in the skin, `width` × `height` points. */
export function Tv(props: {width: number; height: number}) {
  return (
    <If
      when={page() === 'home'}
      else={
        <View style={{width: props.width, height: props.height}}>
          <Player />
        </View>
      }
    >
      <SkinBox
        part="window"
        plain="background"
        style={{
          width: props.width,
          height: props.height,
          backgroundColor: tok('background'),
        }}
      >
        <Ornaments width={props.width} height={props.height} above={false} />
        <View style={{flex: 1, marginHorizontal: SAFE_X, marginVertical: SAFE_Y}}>
          <Home />
          <Menu />
        </View>
        <Ornaments width={props.width} height={props.height} above />
      </SkinBox>
    </If>
  );
}
