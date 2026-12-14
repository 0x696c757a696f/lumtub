import { keymap, nativeComponent, type NativeComponentRef, platform, resource, signal, Text, View } from "nsh";
import { YouTube, type Playable, type VideoSummary } from "lumtub-native";
import { Button, Notice, SeekBar, Spinner, space, type } from "../ui";
import { message } from "./search";

/** The player's states (REQUIREMENTS.md section 2). */
type PlayerState = "idle" | "loading" | "buffering" | "playing" | "paused" | "seeking" | "ended" | "error";

/** libmpv in a window of its own (`ext/lumtub-native/src/player.rs`):
 * Windows only for now. */
const Player = nativeComponent<
  { source: number | null },
  {
    state: { state: PlayerState; message?: string };
    progress: { position: number; duration: number; time: string };
    press: null;
  }
>("lumtub.player", { props: ["source"], events: ["state", "progress", "press"] });

/** What the watch page plays: a video to resolve, or one resolved already
 * (the measured run's local file). */
export type WatchTarget = { video: VideoSummary } | { playable: Playable };

/** How far the arrow keys seek, in seconds. */
const STEP = 5;

/** The watch page: the picture, then its controls and title. */
export function WatchPage(props: { target: WatchTarget }) {
  const playable = resource(
    () => props.target,
    async (target): Promise<Playable> => ("playable" in target ? target.playable : YouTube.resolve(target.video.id)),
  );
  const title = () => ("video" in props.target ? props.target.video.title : (playable()?.title ?? ""));

  return (
    <View style={{ flex: 1 }}>
      <If when={platform.os === "windows"} else={<Notice icon="circle-alert" title="No player here yet" detail="This test build plays videos on Windows only." />}>
        <If
          when={!playable.error()}
          else={
            <Notice
              icon="circle-alert"
              title="This video did not start"
              detail={message(playable.error())}
              action={{ label: "Try again", icon: "rotate-cw", onPress: () => playable.refetch() }}
            />
          }
        >
          <If when={playable()} else={<View style={{ flex: 1, alignItems: "center", justifyContent: "center" }}><Spinner label="Opening the video" /></View>}>
            {(ready) => <Playing playable={ready()} title={title()} />}
          </If>
        </If>
      </If>
    </View>
  );
}

function Playing(props: { playable: Playable; title: string }) {
  let player: NativeComponentRef | undefined;
  const state = signal<PlayerState>("loading");
  const failure = signal("");
  const position = signal(0);
  const length = signal(props.playable.seconds ?? 0);
  const time = signal("");

  const toggle = () => player?.command("toggle");
  const seek = (seconds: number) => player?.command("seek", { seconds: Math.max(0, seconds) });

  keymap.bind(
    {
      space: toggle,
      k: toggle,
      left: () => seek(position() - STEP),
      right: () => seek(position() + STEP),
    },
    { when: "notEditing", overFocused: "pointer" },
  );

  return (
    <View style={{ flex: 1 }}>
      <View style={{ flex: 1, backgroundColor: "#000000" }}>
        <Player
          ref={(node) => (player = node)}
          source={props.playable.source}
          accessibilityLabel={`Video: ${props.title}`}
          onState={(e) => {
            state.set(e.state);
            failure.set(e.message ?? "");
          }}
          onProgress={(e) => {
            position.set(e.position);
            if (e.duration > 0) length.set(e.duration);
            time.set(e.time);
          }}
          onPress={toggle}
          style={{ flex: 1 }}
        />
      </View>
      <View class="bg-card border-t border-border" style={{ padding: space.md, gap: space.sm }}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: space.md }}>
          <Button
            label={state() === "playing" || state() === "buffering" ? "Pause" : "Play"}
            icon={state() === "playing" || state() === "buffering" ? "pause" : "play"}
            iconOnly
            variant="primary"
            busy={state() === "loading"}
            onPress={toggle}
          />
          <SeekBar position={position()} length={length()} onSeek={seek} />
          <Text class="text-muted-foreground" style={{ fontSize: type.caption, fontVariant: ["tabular-nums"], minWidth: 96, textAlign: "right" }}>
            {time()}
          </Text>
        </View>
        <Text class="text-foreground" style={{ fontSize: type.title, fontWeight: "600", numberOfLines: 2 }}>
          {props.title}
        </Text>
        <If when={state() === "error"}>
          <Text role="alert" class="text-destructive" style={{ fontSize: type.body }}>
            {failure()}
          </Text>
        </If>
      </View>
    </View>
  );
}
