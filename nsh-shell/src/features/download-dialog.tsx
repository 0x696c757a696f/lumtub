import { computed, type JSX, Scroll, signal, Text, untracked, View } from "nsh";
import { DownloadFormats, Downloads, type ContainerChoice, type DownloadChoices, type VideoSummary } from "lumtub-native";
import { tr, trMessage } from "../app/l10n";
import { say } from "../app/say";
import { MenuItem } from "nsh/base";
import { Button, Chips, Icon, MENU_ITEM, Modal, Spinner, space, type } from "../ui";
import { download, formatBytes, QUALITIES, recordLive } from "./downloads";

/** The codecs' names (`VideoCodec.label`). */
const CODEC_LABELS: Record<string, string> = { av1: "AV1", vp9: "VP9", h264: "H.264", vp8: "VP8" };
/** The containers' names (`DownloadContainer`). */
const CONTAINER_LABELS: Record<string, string> = { auto: "Auto (recommended)", mkv: "MKV", mp4: "MP4", webm: "WebM" };
/** Why a container cannot hold the streams (`download_selection.dart` `_problem`). */
const PROBLEMS: Record<string, string> = {
  mp4Vp8: "MP4 cannot hold VP8",
  mp4Audio: "No audio track fits MP4",
  webmH264: "WebM cannot hold H.264",
  webmAudio: "No audio track fits WebM",
};

const containerLabel = (name: string) => tr(CONTAINER_LABELS[name] ?? name);
const problemLabel = (code: string) => tr(PROBLEMS[code] ?? code);

/** The video the download dialog is open for. */
const asked = signal<VideoSummary | null>(null);

/** Asks what to download [video] as (`showDownloadChoice`). */
export function askDownload(video: VideoSummary): void {
  asked.set(video);
}

/** The video menu's Downloads item, which asks what to download, or for
 * a live, Record the live stream. */
export function DownloadItems(props: { video: VideoSummary }) {
  return (
    <MenuItem class={MENU_ITEM} onSelect={() => (props.video.live ? recordLive(props.video) : askDownload(props.video))}>
      <Icon name={props.video.live ? "radioButton" : "downloadSimple"} size={16} />
      <Text style={{ fontSize: type.body }}>{props.video.live ? tr("Record the live stream") : tr("Downloads")}</Text>
    </MenuItem>
  );
}

/** The download dialog, while one is asked for; the app holds one. */
export function DownloadDialogHost() {
  return <If when={asked()}>{(video) => <DownloadDialog video={video()} onClose={() => asked.set(null)} />}</If>;
}

/**
 * Lets the user pick the codec, height and container of a download from
 * the streams the video really has (lib/ui/download_dialog.dart); when they
 * cannot be read, the simple qualities instead. The choices are remembered
 * for next time.
 */
function DownloadDialog(props: { video: VideoSummary; onClose: () => void }) {
  const remembered = Downloads.defaults();
  const read = signal(false);
  const failure = signal("");
  /** `auto`, `audio` or a codec; [codecChosen] is false while a
   * remembered codec the video lacks is not replaced yet. */
  const codec = signal(remembered.codec);
  const codecChosen = signal(true);
  const missing = signal("");
  const wantedHeight = signal<number | null>(remembered.height ?? null);
  const container = signal(remembered.container);
  const note = signal("");
  const id = props.video.id;

  void DownloadFormats.read(id).then(
    () => {
      const first = DownloadFormats.choose(id, "auto", null, "auto");
      if (!first) return;
      if (codec() === "audio" && !first.hasAudio) codec.set("auto");
      if (codec() !== "auto" && codec() !== "audio" && !first.codecs.includes(codec())) {
        missing.set(codec());
        codecChosen.set(false);
      }
      read.set(true);
      checkContainer();
    },
    (e: unknown) => failure.set(trMessage(e)),
  );

  const choices = computed<DownloadChoices | undefined>(() =>
    read() && codecChosen() ? (DownloadFormats.choose(id, codec(), wantedHeight(), container()) ?? undefined) : undefined,
  );
  const ofCodec = computed<DownloadChoices | undefined>(() => (read() ? (DownloadFormats.choose(id, "auto", null, "auto") ?? undefined) : undefined));

  /** Back to automatic when the container cannot hold the picked streams. */
  function checkContainer() {
    const now = untracked(choices);
    if (!now?.problem || untracked(container) === "auto") return;
    note.set(tr("{0}: {1}; switched to automatic container", containerLabel(untracked(container)), problemLabel(now.problem)));
    container.set("auto");
  }
  function pickCodec(value: string) {
    codec.set(value);
    codecChosen.set(true);
    note.set("");
    checkContainer();
  }
  function start() {
    const c = untracked(choices);
    if (!c?.ready) return;
    const added = Downloads.addChosen(id, props.video.title, props.video.channel, codec(), wantedHeight(), container());
    say(added ? tr("Added to downloads") : tr("Already in the download list"));
    props.onClose();
  }
  /** `当前选择: VP9 · 1080p · 自动封装（WebM） · 约 850 MB`. */
  const summary = () => {
    const c = choices();
    if (!c?.ready) return "";
    const parts = c.codec
      ? [CODEC_LABELS[c.codec] ?? c.codec, c.label ?? "", container() === "auto" ? tr("Automatic container ({0})", containerLabel(c.container ?? "mkv")) : containerLabel(c.container ?? "mkv")]
      : [tr("Audio only")];
    if (c.size != null) parts.push(tr("about {0}", formatBytes(c.size)));
    return tr("Current selection: {0}", parts.join(" · "));
  };
  const codecs = () => [
    ...(ofCodec()?.hasVideo ? ["auto"] : []),
    ...(ofCodec()?.codecs ?? []),
    ...(ofCodec()?.hasAudio ? ["audio"] : []),
  ];

  return (
    <Modal
      open
      width={500}
      title={tr("Download video")}
      onClose={props.onClose}
      actions={
        <>
          <Button label={tr("Cancel")} variant="ghost" onPress={props.onClose} />
          <If when={read()}>
            <Button label={tr("Start download")} variant="primary" disabled={!choices()?.ready} onPress={start} />
          </If>
        </>
      }
    >
      <Scroll style={{ flexShrink: 1 }}>
        <View style={{ gap: space.md }}>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption, numberOfLines: 2 }}>
            {props.video.title}
          </Text>
          <If when={failure()}>
            <Text role="alert" class="text-destructive" style={{ fontSize: type.body, numberOfLines: 4 }}>
              {tr("Could not read video formats: {0}", failure())}
            </Text>
            <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
              {tr("You can download with the simple options instead.")}
            </Text>
            <Each of={[...QUALITIES]} key={(q: (typeof QUALITIES)[number]) => q.value}>
              {(q) => <Button label={tr(q().label)} variant="ghost" onPress={() => (download(props.video, q().value), props.onClose())} />}
            </Each>
          </If>
          <If when={!read() && !failure()}>
            <View style={{ flexDirection: "row", alignItems: "center", gap: space.md, paddingVertical: space.lg }}>
              <Spinner size={20} />
              <Text class="text-foreground" style={{ fontSize: type.body }}>
                {tr("Reading video formats…")}
              </Text>
            </View>
          </If>
          <If when={read()}>
            <Section title={tr("Video codec")}>
              <Chips
                items={codecs()}
                label={(c) => (c === "auto" ? tr("Auto (best available format)") : c === "audio" ? tr("Audio only") : (CODEC_LABELS[c] ?? c))}
                selected={(c) => codecChosen() && codec() === c}
                onPick={pickCodec}
              />
              <If when={!codecChosen()}>
                <Text class="text-destructive" style={{ fontSize: type.caption }}>
                  {tr("This video has no {0} format; choose another codec", CODEC_LABELS[missing()] ?? missing())}
                </Text>
              </If>
            </Section>
            <If when={(choices()?.heights.length ?? 0) > 0}>
              <Section title={tr("Video quality")}>
                <Chips
                  items={choices()?.heights ?? []}
                  label={(h) => h.label}
                  selected={(h) => h.height === choices()?.height}
                  onPick={(h) => (wantedHeight.set(h.height), note.set(""), checkContainer())}
                />
              </Section>
            </If>
            <If when={(choices()?.containers.length ?? 0) > 0}>
              <Section title={tr("Container")}>
                <Chips
                  items={choices()?.containers ?? []}
                  label={(c) => containerLabel(c.name)}
                  selected={(c) => c.name === container()}
                  disabled={(c) => c.problem != null}
                  onPick={(c) => (container.set(c.name), note.set(""))}
                />
                <Each of={(choices()?.containers ?? []).filter((c) => c.problem != null)} key={(c: ContainerChoice) => c.name}>
                  {(c) => (
                    <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
                      {tr("{0}: {1}", containerLabel(c().name), problemLabel(c().problem ?? ""))}
                    </Text>
                  )}
                </Each>
                <If when={note()}>
                  <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
                    {note()}
                  </Text>
                </If>
              </Section>
            </If>
            <If when={summary()}>
              <Text role="status" class="text-foreground" style={{ fontSize: type.body, fontWeight: "600" }}>
                {summary()}
              </Text>
            </If>
          </If>
        </View>
      </Scroll>
    </Modal>
  );
}

/** A titled row of choices in the dialog. */
function Section(props: { title: string; children?: JSX.Element }) {
  return (
    <View style={{ gap: space.xs }}>
      <Text class="text-foreground" style={{ fontSize: type.body, fontWeight: "600" }}>
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}
