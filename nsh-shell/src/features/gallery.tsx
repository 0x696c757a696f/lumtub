import {type JSX, Scroll, signal, Text, View} from 'nsh';
import {
  Button,
  ButtonRow,
  EmojiText,
  Notice,
  SearchField,
  SeekBar,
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
  return (
    <Scroll style={{flex: 1}} contentStyle={{padding: space.xl, gap: space.xl}}>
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
