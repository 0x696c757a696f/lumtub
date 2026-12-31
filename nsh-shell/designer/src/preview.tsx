// The window the skin is shown in: Lumtub's frame and two of its pages
// with made-up videos, laid out for a computer, a tablet or a phone. Every
// surface is the skin's own (`SkinBox`), every colour a token of its theme.
import {type JSX, signal, Text, type TextStyle, View} from 'nsh';
import {Skins} from 'lumtub-designer';
import {Icon, Ornaments, SkinBox, draws} from './skin';
import {dark, device, faces, num, page, revision, tok} from './state';
import type {IconName} from '../../src/ui/icons';

export const VIDEOS: [string, string, string, string, string][] = [
  ['Walking the old harbour at dawn, no talking', 'Slow City', '42:17', '#2f6f8f', '#f2b880'],
  ['How a mechanical watch keeps time', 'Small Machines', '18:05', '#3d3d3d', '#c9a15b'],
  ['Rain on a tin roof, 3 hours', 'Quiet Rooms', '3:00:00', '#27403a', '#8fb3a1'],
  ['Building a bookshelf from one board', 'Workbench', '24:48', '#6b4a2f', '#e7c9a0'],
  ['The night sky over the desert, time-lapse', 'Far Out', '9:12', '#0f1638', '#6a5acd'],
  ['Ten minute bread for busy mornings', 'Plain Kitchen', '10:31', '#b5652b', '#f6e3c5'],
  ['A train ride through the mountains', 'Window Seat', '1:12:40', '#3b5d3a', '#d8e2dc'],
  ['Learning the piano at forty: month one', 'Late Keys', '15:22', '#222222', '#f0f0f0'],
  ['Fixing a forty-year-old radio', 'Valve Shop', '31:09', '#5a3e36', '#e0a96d'],
  ['Snow falling in a quiet forest', 'Quiet Rooms', '1:00:00', '#9fb6c8', '#ffffff'],
  ['Street food tour of a night market', 'Hungry Maps', '27:54', '#7a1f1f', '#ffc857'],
  ['Origami crane, step by step', 'Paper Hands', '6:40', '#d94f70', '#fde2e4'],
];

const CHIPS = ['All', 'Music', 'Travel', 'Cooking', 'Live', 'Recently uploaded'];

const PLACES: [IconName, string][] = [
  ['house', 'Home'],
  ['compass', 'Explore'],
  ['stack', 'Subscriptions'],
  ['clockCounterClockwise', 'History'],
  ['filmReel', 'Playlist'],
  ['arrowCircleDown', 'Downloads'],
];

const PHONE_PLACES: [IconName, string][] = [
  ['house', 'Home'],
  ['compass', 'Explore'],
  ['stack', 'Subscriptions'],
  ['filmReel', 'Library'],
];

/** Text in a colour and a face of the skin. */
export function Words(props: {
  children?: JSX.Element;
  color: string;
  size?: number;
  weight?: number;
  face?: 'font-sans' | 'font-display' | 'font-mono';
  lines?: number;
  style?: TextStyle;
}) {
  return (
    <Text
      allowFontScaling={false}
      style={{
        color: props.color,
        fontFamily: faces()[props.face ?? 'font-sans'],
        fontSize: props.size ?? 14,
        fontWeight: props.weight ?? 400,
        numberOfLines: props.lines ?? 0,
        ...props.style,
      }}
    >
      {props.children}
    </Text>
  );
}

const place = signal(0);

function TitleBar() {
  const height = () => num('titlebar-height') || 32;
  const ink = () => tok('window-button-icon');
  const button = (kind: 'minimize' | 'maximize' | 'close', part: string) => (
    <SkinBox
      part={part}
      live
      style={{
        width: num('window-button-width') || 40,
        height: Math.min(num('window-button-height') || 26, height()),
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <If when={kind === 'close'}>
        <Icon name="x" size={14} color={ink()} />
      </If>
      <If when={kind === 'minimize'}>
        <View style={{width: 10, height: 1.4, backgroundColor: ink()}} />
      </If>
      <If when={kind === 'maximize'}>
        <View style={{width: 10, height: 10, borderWidth: 1.4, borderColor: ink()}} />
      </If>
    </SkinBox>
  );
  return (
    <SkinBox
      part="titleBar"
      plain="titlebar"
      style={{
        height: height(),
        flexDirection: 'row',
        alignItems: 'center',
        paddingLeft: 10,
        gap: 8,
      }}
    >
      <If when={tok('titlebar-icon') === '1'}>
        <Icon name="playCircle" size={16} fill color={tok('titlebar-foreground')} />
      </If>
      <Words
        color={tok('titlebar-foreground')}
        size={13}
        weight={600}
        style={{
          flex: 1,
          textAlign: tok('titlebar-center') === '1' ? 'center' : 'left',
        }}
      >
        Lumtub
      </Words>
      {button('minimize', 'minimizeButton')}
      {button('maximize', 'maximizeButton')}
      {button('close', 'closeButton')}
    </SkinBox>
  );
}

function MenuBar() {
  return (
    <SkinBox
      part="menuBar"
      plain="menubar"
      style={{
        height: num('menubar-height') || 26,
        flexDirection: 'row',
        alignItems: 'center',
        paddingHorizontal: 6,
      }}
    >
      <Each of={['File', 'View', 'Tools', 'Help']}>
        {name => (
          <Words
            color={tok('menubar-foreground')}
            size={13}
            style={{paddingHorizontal: 8}}
          >
            {name()}
          </Words>
        )}
      </Each>
    </SkinBox>
  );
}

function Logo() {
  const logo = () => (revision(), Skins.logo(dark()));
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: 8}}>
      <SkinBox
        part="logoBadge"
        plain="primary"
        radius={7}
        style={{width: 30, height: 30, alignItems: 'center', justifyContent: 'center'}}
      >
        <Icon
          name="playFill"
          size={16}
          color={logo()?.icon || tok('primary-foreground')}
        />
      </SkinBox>
      <Words
        color={logo()?.fill || tok('topbar-foreground') || tok('foreground')}
        size={logo()?.size ?? 22}
        weight={700}
        face="font-display"
        style={{
          fontFamily: logo()?.font || faces()['font-display'],
          textShadow: logo()?.glow
            ? [{x: 0, y: 0, blur: 8, color: logo()?.glow ?? ''}]
            : undefined,
        }}
      >
        {logo()?.text || 'Lumtub'}
      </Words>
    </View>
  );
}

function TopBar(props: {narrow: boolean}) {
  const ink = () => tok('topbar-foreground') || tok('foreground');
  return (
    <SkinBox
      part="topBar"
      style={{
        height: 64,
        flexDirection: 'row',
        alignItems: 'center',
        paddingHorizontal: props.narrow ? 12 : 20,
        gap: 16,
      }}
    >
      <Logo />
      <View style={{flex: 1, alignItems: 'center'}}>
        <If when={!props.narrow}>
          <View
            style={{
              width: '70%',
              maxWidth: 640,
              height: 40,
              flexDirection: 'row',
              alignItems: 'center',
              gap: 10,
              paddingHorizontal: 14,
              borderRadius: num('radius'),
              borderWidth: 1,
              borderColor: tok('input'),
              backgroundColor: tok('field'),
            }}
          >
            <Icon name="magnifyingGlass" size={18} color={tok('muted-foreground')} />
            <Words color={tok('muted-foreground')} size={15} style={{flex: 1}}>
              Search YouTube, or paste a video link
            </Words>
          </View>
        </If>
      </View>
      <If when={props.narrow}>
        <Icon name="magnifyingGlass" size={22} color={ink()} />
      </If>
      <Icon name="bell" size={22} color={ink()} />
      <Icon name="gear" size={22} color={ink()} />
    </SkinBox>
  );
}

function Rail() {
  return (
    <SkinBox
      part="sideBar"
      plain="rail"
      style={{width: num('rail-width') || 84, paddingVertical: 10, gap: 4, alignItems: 'center'}}
    >
      <Each of={PLACES}>
        {(item, index) => {
          const chosen = () => place() === index();
          const ink = () =>
            chosen() ? tok('nav-selected-foreground') : tok('rail-foreground');
          return (
            <SkinBox
              part={chosen() ? 'navSelected' : ''}
              plain={chosen() ? 'nav-selected' : undefined}
              radius={num('radius')}
              onPress={() => place.set(index())}
              label={item()[1]}
              style={{
                width: (num('rail-width') || 84) - 16,
                paddingVertical: 8,
                alignItems: 'center',
                gap: 4,
              }}
            >
              <Icon name={item()[0]} size={22} fill={chosen()} color={ink()} />
              <Words color={ink()} size={11} weight={chosen() ? 600 : 400} lines={1}>
                {item()[1]}
              </Words>
            </SkinBox>
          );
        }}
      </Each>
    </SkinBox>
  );
}

function TabBar() {
  const skinned = () => tok('skin-tabs') === '1';
  return (
    <SkinBox
      part="tabBar"
      plain="background"
      style={{
        height: num('tab-height') || 64,
        flexDirection: 'row',
        alignItems: 'stretch',
      }}
    >
      <Each of={PHONE_PLACES}>
        {(item, index) => {
          const chosen = () => place() === index();
          const ink = () =>
            skinned()
              ? chosen()
                ? tok('tab-selected-foreground')
                : tok('tab-foreground')
              : chosen()
                ? tok('foreground')
                : tok('muted-foreground');
          const word = () =>
            tok('tabs-caps') === '1' ? item()[1].toUpperCase() : item()[1];
          return (
            <SkinBox
              part={skinned() && chosen() ? 'tabSelected' : ''}
              onPress={() => place.set(index())}
              label={item()[1]}
              style={{flex: 1, alignItems: 'center', justifyContent: 'center', gap: 3}}
            >
              <If when={tok('tabs-text-only') !== '1'}>
                <View
                  style={{
                    paddingHorizontal: 16,
                    paddingVertical: 3,
                    borderRadius: 999,
                    backgroundColor:
                      !skinned() && chosen() ? tok('selected') : undefined,
                  }}
                >
                  <Icon name={item()[0]} size={22} fill={chosen()} color={ink()} />
                </View>
              </If>
              <Words color={ink()} size={11} weight={chosen() ? 600 : 400} lines={1}>
                {word()}
              </Words>
              <If when={skinned() && chosen() && tok('tab-line') === '1'}>
                <View
                  style={{
                    position: 'absolute',
                    left: 12,
                    right: 12,
                    bottom: 0,
                    height: 2,
                    backgroundColor: tok('tab-indicator'),
                  }}
                />
              </If>
            </SkinBox>
          );
        }}
      </Each>
    </SkinBox>
  );
}

function StatusBar() {
  return (
    <SkinBox
      part="statusBar"
      style={{height: 24, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 12}}
    >
      <Words color={tok('statusbar-foreground')} size={12} face="font-mono">
        Ready
      </Words>
    </SkinBox>
  );
}

function Thumbnail(props: {from: string; to: string; length: string}) {
  return (
    <View
      style={{
        aspectRatio: 16 / 9,
        borderRadius: num('radius-thumbnail'),
        backgroundImage: `linear-gradient(135deg, ${props.from}, ${props.to})`,
        overflow: 'hidden',
      }}
    >
      <SkinBox
        part="durationBadge"
        radius={4}
        style={{
          position: 'absolute',
          right: 6,
          bottom: 6,
          paddingHorizontal: 5,
          paddingVertical: 1,
          backgroundColor: draws('durationBadge') ? undefined : '#000000b3',
        }}
      >
        <Words color={tok('duration-foreground') || '#ffffff'} size={12} weight={600} face="font-mono">
          {props.length}
        </Words>
      </SkinBox>
    </View>
  );
}

function Card(props: {video: (typeof VIDEOS)[number]; width: number}) {
  return (
    <SkinBox
      part="card"
      plain="card"
      live
      radius={num('radius-lg')}
      onPress={() => page.set('watch')}
      label={props.video[0]}
      style={{width: props.width, padding: num('card-padding'), gap: 8}}
    >
      <Thumbnail from={props.video[3]} to={props.video[4]} length={props.video[2]} />
      <Words color={tok('card-foreground')} size={14} weight={600} lines={2}>
        {props.video[0]}
      </Words>
      <Words color={tok('muted-foreground')} size={12} lines={1}>
        {`${props.video[1]} · 3 days ago`}
      </Words>
    </SkinBox>
  );
}

function Chip(props: {label: string; chosen: boolean; onPress: () => void}) {
  return (
    <SkinBox
      part={props.chosen ? 'chipSelected' : 'chip'}
      live
      radius={num('radius')}
      onPress={props.onPress}
      label={props.label}
      style={{
        height: 32,
        paddingHorizontal: 12,
        justifyContent: 'center',
        backgroundColor: draws(props.chosen ? 'chipSelected' : 'chip')
          ? undefined
          : tok(props.chosen ? 'chip-selected' : 'chip'),
        borderWidth: draws(props.chosen ? 'chipSelected' : 'chip') ? 0 : 1,
        borderColor: tok(props.chosen ? 'chip-selected-border' : 'chip-border'),
      }}
    >
      <Words
        color={tok(props.chosen ? 'chip-selected-foreground' : 'chip-foreground')}
        size={13}
        weight={props.chosen ? 600 : 400}
      >
        {props.label}
      </Words>
    </SkinBox>
  );
}

const chip = signal(0);

/** A page's title: a pixel face keeps its own weight. */
const displayWeight = () => (tok('skin-pixel') === '1' ? 400 : 700);

function Home(props: {columns: number}) {
  const gap = 16;
  const room = signal(0);
  const width = () =>
    Math.floor((room() - gap * (props.columns - 1)) / props.columns);
  return (
    <View style={{flex: 1, padding: props.columns === 1 ? 12 : 24, gap: 16, overflow: 'hidden'}}>
      <Words color={tok('foreground')} size={24} weight={displayWeight()} face="font-display">
        For you
      </Words>
      <View style={{flexDirection: 'row', gap: 8, overflow: 'hidden'}}>
        <Each of={CHIPS}>
          {(label, index) => (
            <Chip
              label={label()}
              chosen={chip() === index()}
              onPress={() => chip.set(index())}
            />
          )}
        </Each>
      </View>
      <View
        style={{flexDirection: 'row', flexWrap: 'wrap', gap}}
        onLayout={e => room.set(e.bounds.size.width)}
      >
        <If when={room() > 0}>
          <Each of={VIDEOS}>
            {video => <Card video={video()} width={width()} />}
          </Each>
        </If>
      </View>
    </View>
  );
}

function Button(props: {label: string; icon?: IconName; main?: boolean}) {
  const part = () => (props.main ? 'primaryButton' : 'button');
  const ink = () => tok(props.main ? 'primary-button-foreground' : 'button-foreground');
  return (
    <SkinBox
      part={part()}
      live
      radius={num('radius')}
      label={props.label}
      onPress={() => {}}
      style={{
        height: 36,
        paddingHorizontal: 14,
        flexDirection: 'row',
        alignItems: 'center',
        gap: 6,
        backgroundColor: draws(part())
          ? undefined
          : props.main
            ? tok('primary')
            : undefined,
        borderWidth: draws(part()) || props.main ? 0 : 1,
        borderColor: tok('border'),
      }}
    >
      <If when={props.icon}>
        {name => <Icon name={name()} size={18} color={ink()} />}
      </If>
      <Words color={ink()} size={14} weight={600}>
        {props.label}
      </Words>
    </SkinBox>
  );
}

function Watch(props: {narrow: boolean}) {
  const video = VIDEOS[0];
  const player = (
    <View
      style={{
        aspectRatio: 16 / 9,
        borderRadius: props.narrow ? 0 : num('radius-lg'),
        backgroundImage: `linear-gradient(135deg, ${video[3]}, ${video[4]})`,
        overflow: 'hidden',
        justifyContent: 'flex-end',
      }}
    >
      <View style={{padding: 12, gap: 8, backgroundImage: 'linear-gradient(#00000000, #000000b3)'}}>
        <View style={{height: 4, borderRadius: 2, backgroundColor: '#ffffff55'}}>
          <View
            style={{width: '38%', height: 4, borderRadius: 2, backgroundColor: tok('progress')}}
          />
        </View>
        <View style={{flexDirection: 'row', alignItems: 'center', gap: 14}}>
          <Icon name="pauseFill" size={22} color="#ffffff" />
          <Icon name="skipForward" size={20} fill color="#ffffff" />
          <Words color="#ffffff" size={13} face="font-mono" style={{flex: 1}}>
            16:02 / 42:17
          </Words>
          <Icon name="closedCaptioning" size={20} color="#ffffff" />
          <Icon name="gear" size={20} color="#ffffff" />
          <Icon name="cornersOut" size={20} color="#ffffff" />
        </View>
      </View>
    </View>
  );
  const about = (
    <View style={{gap: 10, padding: props.narrow ? 12 : 0}}>
      <Words color={tok('foreground')} size={20} weight={displayWeight()} face="font-display">
        {video[0]}
      </Words>
      <Words color={tok('muted-foreground')} size={13}>
        {`${video[1]} · 128K views · 3 days ago`}
      </Words>
      <View style={{flexDirection: 'row', gap: 8, flexWrap: 'wrap'}}>
        <Button label="Subscribe" main />
        <Button label="Like" icon="thumbsUp" />
        <Button label="Save" icon="bookmarkSimple" />
        <Button label="Download" icon="downloadSimple" />
      </View>
      <SkinBox part="panel" plain="panel" radius={num('radius-lg')} style={{padding: 12, gap: 6}}>
        <Words color={tok('foreground')} size={14} weight={600}>
          About this video
        </Words>
        <Words color={tok('muted-foreground')} size={13}>
          A slow walk along the quay before the town wakes up. No music, no
          talking: gulls, ropes and water.
        </Words>
      </SkinBox>
    </View>
  );
  const next = (
    <View style={{gap: 10, padding: props.narrow ? 12 : 0}}>
      <Each of={VIDEOS.slice(1, props.narrow ? 4 : 6)}>
        {item => (
          <SkinBox
            part="card"
            plain="card"
            live
            radius={num('radius-lg')}
            style={{flexDirection: 'row', gap: 10, padding: num('card-padding')}}
          >
            <View style={{width: 150}}>
              <Thumbnail from={item()[3]} to={item()[4]} length={item()[2]} />
            </View>
            <View style={{flex: 1, gap: 4}}>
              <Words color={tok('card-foreground')} size={13} weight={600} lines={2}>
                {item()[0]}
              </Words>
              <Words color={tok('muted-foreground')} size={12} lines={1}>
                {item()[1]}
              </Words>
            </View>
          </SkinBox>
        )}
      </Each>
    </View>
  );
  return props.narrow ? (
    <View style={{flex: 1, overflow: 'hidden'}}>
      {player}
      {about}
      {next}
    </View>
  ) : (
    <View style={{flex: 1, flexDirection: 'row', gap: 24, padding: 24, overflow: 'hidden'}}>
      <View style={{flex: 1, gap: 16}}>
        {player}
        {about}
      </View>
      <View style={{width: 360}}>{next}</View>
    </View>
  );
}

/** Lumtub's window in the skin, `width` × `height` points. */
export function Window(props: {width: number; height: number}) {
  const phone = () => device() === 'mobile';
  const desktop = () => device() === 'desktop';
  const tabsOnTop = () => tok('tabs-top') === '1';
  const content = () => (
    <If when={page() === 'home'} else={<Watch narrow={phone()} />}>
      <Home columns={phone() ? 1 : 4} />
    </If>
  );
  return (
    <SkinBox
      part="window"
      plain="background"
      style={{width: props.width, height: props.height, backgroundColor: tok('background')}}
    >
      <Ornaments width={props.width} height={props.height} above={false} />
      <If when={desktop() && tok('menubar-top') === '1'}>
        <MenuBar />
      </If>
      <If when={desktop()}>
        <TitleBar />
      </If>
      <If when={desktop() && tok('menubar-top') !== '1'}>
        <MenuBar />
      </If>
      <If
        when={phone()}
        else={
          <View style={{flex: 1, flexDirection: 'row'}}>
            <Rail />
            <View style={{flex: 1}}>
              <TopBar narrow={false} />
              {content()}
            </View>
          </View>
        }
      >
        <View style={{flex: 1}}>
          <If when={tabsOnTop()}>
            <TabBar />
          </If>
          <TopBar narrow />
          {content()}
          <If when={!tabsOnTop()}>
            <TabBar />
          </If>
        </View>
      </If>
      <If when={desktop() && draws('statusBar')}>
        <StatusBar />
      </If>
      <Ornaments width={props.width} height={props.height} above />
    </SkinBox>
  );
}
