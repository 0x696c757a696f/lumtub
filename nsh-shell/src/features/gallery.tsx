import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button, ButtonRow, Notice, SearchField, SeekBar, Spinner, VideoRow, space, type } from "../ui";

const sample = {
  id: "aqz-KE-bpKQ",
  title: "A sample video with a title long enough to wrap onto a second line in a narrow window",
  channel: "Sample channel",
  seconds: 634,
  views: 1_234_567,
  live: false,
  details: "10:34 · 1.2M views",
  thumbnail: "https://i.ytimg.com/vi/aqz-KE-bpKQ/mqdefault.jpg",
};

/** Every ui component in each variant and state, for review in each skin
 * (ctrl+shift+g). */
export function GalleryPage() {
  const query = signal("");
  const position = signal(120);
  return (
    <Scroll style={{ flex: 1 }} contentStyle={{ padding: space.xl, gap: space.xl }}>
      <Section title="Buttons">
        <ButtonRow>
          <Button label="Primary" variant="primary" />
          <Button label="Secondary" />
          <Button label="Ghost" variant="ghost" />
          <Button label="Disabled" disabled />
          <Button label="Busy" variant="primary" busy />
        </ButtonRow>
        <ButtonRow>
          <Button label="Search" icon="search" size="sm" />
          <Button label="Play" icon="play" iconOnly variant="primary" />
          <Button label="Pause" icon="pause" iconOnly />
          <Button label="Close" icon="x" iconOnly variant="ghost" size="sm" />
        </ButtonRow>
      </Section>
      <Section title="Search field">
        <SearchField value={query()} placeholder="Search YouTube" onChange={(v) => query.set(v)} onSubmit={() => {}} />
      </Section>
      <Section title="Seek bar">
        <SeekBar position={position()} length={634} onSeek={(s) => position.set(s)} />
      </Section>
      <Section title="Spinner">
        <Spinner label="Loading" />
      </Section>
      <Section title="Video row">
        <VideoRow video={sample} onOpen={() => {}} />
        <VideoRow video={{ ...sample, id: "live0000000", live: true, details: "Live · 532 watching" }} onOpen={() => {}} />
      </Section>
      <Section title="Notice">
        <View class="bg-card border border-border rounded-(--radius-lg)" style={{ height: 260 }}>
          <Notice icon="circle-alert" title="Something went wrong" detail="A sentence that says what to do." action={{ label: "Try again", icon: "rotate-cw", onPress: () => {} }} />
        </View>
      </Section>
    </Scroll>
  );
}

function Section(props: { title: string; children?: JSX.Element }) {
  return (
    <View style={{ gap: space.md }}>
      <Text role="header" class="text-foreground" style={{ fontSize: type.heading, fontWeight: "700" }}>
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}
