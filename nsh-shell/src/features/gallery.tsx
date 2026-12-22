import {type JSX, type ScrollRef, Scroll, signal, Text, View} from 'nsh';
import {
  Button,
  ButtonRow,
  Chips,
  Choice,
  FittingTabs,
  MenuItem,
  OnOff,
  Picker,
  ChipMenu,
  Tick,
  ValueSlider,
  EmojiText,
  Notice,
  SearchField,
  SeekBar,
  SkeletonGrid,
  Spinner,
  VideoRow,
  space,
  type,
} from '../ui';

const sample = {
  id: 'aqz-KE-bpKQ',
  kind: 'video',
  members: false,
  title:
    'A sample video with a title long enough to wrap onto a second line in a narrow window',
  channel: 'Sample channel',
  channelId: '',
  seconds: 634,
  views: 1_234_567,
  live: false,
  length: '10:34',
  count: '1.2M',
  thumbnail: 'https://i.ytimg.com/vi/aqz-KE-bpKQ/mqdefault.jpg',
};

/** Every ui component in each variant and state, for review in each skin
 * (ctrl+shift+g). */
export function GalleryPage() {
  const query = signal('');
  const position = signal(120);
  const on = signal(true);
  const level = signal(40);
  const pick = signal('b');
  const tab = signal('a');
  let scroll: ScrollRef | undefined;
  const items = ['a', 'b', 'c'].map(value => ({value, title: `Item ${value}`}));
  return (
    <Scroll
      ref={r => (scroll = r)}
      style={{flex: 1}}
      contentStyle={{padding: space.xl, gap: space.xl}}
    >
      <Section title="Controls">
        <ButtonRow>
          <Button
            label="Jump to the end"
            onPress={() => scroll?.scrollToEnd()}
          />
          <Tick label="Checked" checked={on()} onChange={v => on.set(v)} />
          <Tick label="Unchecked" checked={false} onChange={() => {}} />
          <Tick label="Disabled" checked disabled onChange={() => {}} />
        </ButtonRow>
        <ButtonRow>
          <OnOff label="On" checked={on()} onChange={v => on.set(v)} />
          <OnOff label="Off" checked={false} onChange={() => {}} />
          <OnOff label="Disabled" checked disabled onChange={() => {}} />
        </ButtonRow>
        <ValueSlider
          label="Level"
          value={level()}
          min={0}
          max={100}
          step={1}
          onChange={v => level.set(v)}
          onChangeEnd={v => level.set(v)}
        />
        <ValueSlider
          label="Disabled level"
          value={30}
          min={0}
          max={100}
          step={1}
          disabled
          onChangeEnd={() => {}}
        />
        <Chips
          items={items}
          label={i => i.title}
          selected={i => i.value === pick()}
          disabled={i => i.value === 'c'}
          onPick={i => pick.set(i.value)}
        />
        <Chips
          segmented
          items={items}
          label={i => i.title}
          selected={i => i.value === pick()}
          onPick={i => pick.set(i.value)}
        />
        <FittingTabs
          label="Tabs"
          tabs={items.map(i => ({id: i.value, label: i.title}))}
          value={tab()}
          onChange={id => tab.set(id)}
        />
        <ButtonRow>
          <Choice
            label="Choice"
            items={items}
            value={pick()}
            onChange={v => pick.set(v)}
          />
          <Picker
            label="Picker"
            searchLabel="Search"
            icon="clock"
            items={items}
            value={pick()}
            onChange={v => pick.set(v)}
          />
          <ChipMenu label="Menu" icon="plus">
            <MenuItem>
              <Text style={{fontSize: type.body}}>Item a</Text>
            </MenuItem>
            <MenuItem disabled>
              <Text style={{fontSize: type.body}}>Disabled item</Text>
            </MenuItem>
          </ChipMenu>
        </ButtonRow>
      </Section>
      <Section title="Buttons">
        <ButtonRow>
          <Button label="Primary" variant="primary" />
          <Button label="Secondary" />
          <Button label="Ghost" variant="ghost" />
          <Button label="Disabled" disabled />
          <Button label="Busy" variant="primary" busy />
        </ButtonRow>
        <ButtonRow>
          <Button label="Search" icon="magnifyingGlass" size="sm" />
          <Button label="Play" icon="playFill" iconOnly variant="primary" />
          <Button label="Pause" icon="pauseFill" iconOnly />
          <Button label="Close" icon="x" iconOnly variant="ghost" size="sm" />
        </ButtonRow>
      </Section>
      <Section title="Search field">
        <SearchField
          value={query()}
          placeholder="Search the gallery"
          onChange={v => query.set(v)}
          onSubmit={() => {}}
        />
      </Section>
      <Section title="Seek bar">
        <SeekBar
          position={position()}
          length={634}
          onSeek={s => position.set(s)}
        />
      </Section>
      <Section title="Spinner">
        <Spinner label="Loading" />
      </Section>
      <Section title="Skeleton">
        <SkeletonGrid rows={1} flush />
      </Section>
      <Section title="Video row">
        <VideoRow video={sample} onOpen={() => {}} />
        <VideoRow
          video={{
            ...sample,
            id: 'live0000000',
            live: true,
            length: '',
            count: '532',
          }}
          onOpen={() => {}}
        />
      </Section>
      <Section title="Emoji text">
        <Text class="text-foreground" style={{fontSize: type.body}}>
          <EmojiText
            parts={[
              {text: 'So good ', picture: ''},
              {text: ':face-blue-smiling:', picture: sample.thumbnail},
              {text: ' thanks', picture: ''},
            ]}
          />
        </Text>
      </Section>
      <Section title="Notice">
        <View
          class="bg-card border border-border rounded-(--radius-lg)"
          style={{height: 260}}
        >
          <Notice
            icon="warningCircle"
            title="Something went wrong"
            detail="A sentence that says what to do."
            action={{
              label: 'Try again',
              icon: 'arrowClockwise',
              onPress: () => {},
            }}
          />
        </View>
      </Section>
    </Scroll>
  );
}

function Section(props: {title: string; children?: JSX.Element}) {
  return (
    <View style={{gap: space.md}}>
      <Text
        role="header"
        class="text-foreground"
        style={{fontSize: type.heading, fontWeight: '700'}}
      >
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}
