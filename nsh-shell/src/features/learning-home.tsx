import { resource, Scroll, signal, Text, View } from "nsh";
import { Learning, LearningLog, LevelPicks, LevelTest, type LogEntry, type VideoSummary, YouTube } from "lumtub-native";
import { formatAgo } from "../app/ago";
import { language as interfaceLanguage, tr } from "../app/l10n";
import { learningState, refreshLearning } from "../app/learning";
import { intervalLabel, keep, kept, levelIn, levelName, refreshReview, reviewToday, studyLanguage, watchMoment } from "../app/learning-study";
import { askLearning, showLocked } from "../app/learning-buy";
import { navigate } from "../app/nav";
import { Button, Choice, Chips, Icon, type IconName, inkOf, Meter, Panel, space, Spinner, Tap, type, VideoCard } from "../ui";
import { PackCard } from "./learning-buy";
import { packName, stopped } from "./learning-settings";

/** Between the home's sections. */
const GAP = space.xl;

/** The kinds of video the picks come in; what suits a beginner is made
 * for learners, what suits others is what the language's speakers watch. */
const KINDS = [
  { id: "", label: "Suits me" },
  { id: "graded", label: "Graded listening" },
  { id: "native", label: "Native videos" },
  { id: "lessons", label: "Lessons" },
] as const;

/** How long a video runs, as the picks are filtered. */
const LENGTHS = [
  { value: "any", title: "Any length", fits: () => true },
  { value: "short", title: "Under 5 min", fits: (s: number | null | undefined) => s != null && s < 300 },
  { value: "medium", title: "5–20 min", fits: (s: number | null | undefined) => s != null && s >= 300 && s <= 1200 },
  { value: "long", title: "Over 20 min", fits: (s: number | null | undefined) => s != null && s > 1200 },
];

/** When something happened, as the continue card says it (`_whenLabel`). */
function whenLabel(at: number): string {
  const date = new Date(at);
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  const clock = `${two(date.getHours())}:${two(date.getMinutes())}`;
  const days = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() - new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()) / 86400000);
  return days === 0 ? tr("Today {0}", clock) : days === 1 ? tr("Yesterday {0}", clock) : `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** The video studied last, how far it got across its four steps, and a
 * button back into it (`_ContinueStudyCard`); nothing until one was. */
function ContinueCard(props: { onOpen: (video: VideoSummary) => void }) {
  const steps = ["Listen blind", "With subtitles", "Shadow", "Listen again"];
  return (
    <If when={LearningLog.study()}>
      {(study) => (
        <Panel>
          <View style={{ flexDirection: "row", alignItems: "center", gap: space.xl }}>
            <View style={{ flex: 1, gap: space.xs }}>
              <View style={{ flexDirection: "row", alignItems: "center", gap: space.xs }}>
                <Icon name="graduationCap" size={15} tone="primary" />
                <Text class="text-primary" style={{ fontSize: type.caption, fontWeight: "600" }}>{tr("Continue where you left off")}</Text>
              </View>
              <Text role="header" class="text-foreground" style={{ fontSize: type.title, fontWeight: "700", numberOfLines: 2 }}>{study().title}</Text>
              <View style={{ gap: space.xs, paddingTop: space.sm }}>
                <View style={{ flexDirection: "row", justifyContent: "space-between" }}>
                  <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{tr("Step {0} of 4 · {1}", study().step + 1, tr(steps[study().step] ?? steps[0]))}</Text>
                  <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{`${Math.round((study().step * 100) / 4)}%`}</Text>
                </View>
                <Meter value={study().step / 4} />
              </View>
              <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{tr("Last studied {0}", whenLabel(study().at))}</Text>
            </View>
            <Button
              label={tr("Continue studying")}
              icon="playCircle"
              variant="primary"
              onPress={() => props.onOpen({ id: study().video, kind: "video", title: study().title, channel: "", channelId: "", live: false, members: false, length: "", count: "", thumbnail: `https://i.ytimg.com/vi/${study().video}/mqdefault.jpg` })}
            />
          </View>
        </Panel>
      )}
    </If>
  );
}

/** The invitation to find the learner's level, before the picks
 * (`_LevelStart`): the test, a quick choice of level, or neither. */
function LevelStart(props: { language: string }) {
  const asked = () => keep({ asked: [...kept().asked.filter((l) => l !== props.language), props.language] });
  const tiers = ["Just starting", "Beginner", "Intermediate", "Advanced"];
  return (
    <Panel>
      <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: space.lg }}>
        <View style={{ flex: 1, minWidth: 260, gap: space.xs }}>
          <Text role="header" class="text-foreground" style={{ fontSize: type.heading, fontWeight: "700" }}>{tr("Find videos that suit you")}</Text>
          <Text class="text-muted-foreground" style={{ fontSize: type.body }}>{tr("Two minutes on your vocabulary make the picks fit better.")}</Text>
        </View>
        <View style={{ flexDirection: "row", flexWrap: "wrap", alignItems: "center", gap: space.sm }}>
          <Button label={tr("Start the test · 2 min")} variant="primary" onPress={() => (asked(), navigate({ name: "levelTest", language: props.language }))} />
          <Choice
            label={tr("Choose my level")}
            items={tiers.map((name, i) => ({ value: String(i), title: tr(name) }))}
            value=""
            onChange={(tier) => {
              asked();
              Learning.setLevel(props.language, LevelPicks.levelForTier(props.language, Number(tier)) ?? 0);
              refreshLearning();
            }}
          />
          <Button label={tr("Skip for now")} variant="ghost" onPress={asked} />
        </View>
      </View>
    </Panel>
  );
}

/** What to hear today (`_LevelPicks`): videos found for the language and
 * the learner's step, by kind and length, in cards that fill the row. */
function Picks(props: { language: string; columns: number; width: number; onOpen: (video: VideoSummary) => void }) {
  const kind = signal(0);
  const length = signal("any");
  const tier = () => LevelPicks.tierOf(props.language, levelIn(props.language));
  const found = resource(
    () => [props.language, kind(), tier()] as const,
    async ([language, k, t]) => {
      const queries = LevelPicks.queries(language, t, KINDS[k].id || (t === 0 ? "graded" : "native"), interfaceLanguage().startsWith("zh"));
      return (await YouTube.explore(queries.slice(0, 4), "popular", "", null, interfaceLanguage())).videos;
    },
  );
  const shown = () => {
    const fits = LENGTHS.find((l) => l.value === length())?.fits ?? (() => true);
    const all = (found() ?? []).filter((v) => v.kind === "video" && fits(v.seconds));
    const easy = (v: VideoSummary) => v.seconds == null || (v.seconds >= 180 && v.seconds <= 900);
    return [...all.filter(easy), ...all.filter((v) => !easy(v))].slice(0, props.columns * 3);
  };
  const card = () => (props.width - GAP * (props.columns - 1)) / props.columns;
  const rows = () => {
    const out: VideoSummary[][] = [];
    for (let i = 0; i < shown().length; i += props.columns) out.push(shown().slice(i, i + props.columns));
    return out;
  };
  return (
    <View style={{ gap: space.md }}>
      <Text role="header" class="text-foreground" style={{ fontSize: type.heading, fontWeight: "700" }}>{tr("What do you want to hear today?")}</Text>
      <Chips
        items={KINDS.map((_, i) => i)}
        label={(i) => tr(KINDS[i].label)}
        selected={(i) => kind() === i}
        onPick={(i) => kind.set(i)}
        trailing={<Choice label={tr("Length")} items={LENGTHS.map((l) => ({ value: l.value, title: tr(l.title) }))} value={length()} onChange={(v) => length.set(v)} />}
      />
      <If when={!found.loading()} else={<Spinner label={tr("Loading…")} />}>
        <If
          when={shown().length > 0}
          else={
            <Panel>
              <Text class="text-muted-foreground" style={{ textAlign: "center", padding: space.xl }}>
                {found.error() ? tr("Couldn't load: {0}", String(found.error())) : tr("No videos found at this difficulty yet. Try another, or see more.")}
              </Text>
            </Panel>
          }
        >
          <Each of={rows()}>
            {(row) => (
              <View style={{ flexDirection: "row", gap: GAP, paddingBottom: space.md }}>
                <Each of={row()} key={(v: VideoSummary) => v.id}>{(video) => <VideoCard video={video()} width={card()} onOpen={props.onOpen} />}</Each>
              </View>
            )}
          </Each>
        </If>
      </If>
    </View>
  );
}

/** Today's review as a dashboard card (`_ReviewHomeCard`): what is to be
 * reviewed, what is due soon or overdue, the day's progress and the
 * button. */
function ReviewCard() {
  const today = reviewToday;
  const due = () => today().queue.length;
  const total = () => today().reviewed + due();
  const summary = () =>
    due() > 0
      ? tr("{0} words · about {1} min", due(), today().minutes)
      : today().nextIn < 0
        ? tr("Nothing due right now")
        : tr("All done · the next words come back in {0}", intervalLabel(today().nextIn));
  return (
    <Panel title={tr("Today’s review")}>
      <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{summary()}</Text>
      <View style={{ flexDirection: "row", alignItems: "flex-end", gap: space.sm }}>
        <Text class="text-foreground" style={{ fontSize: 32, fontWeight: "700" }}>{String(due())}</Text>
        <Text class="text-muted-foreground" style={{ fontSize: type.body, paddingBottom: space.xs }}>{tr("To review")}</Text>
      </View>
      <If when={today().soon > 0 || today().overdue > 0}>
        <View style={{ flexDirection: "row", flexWrap: "wrap", gap: space.md }}>
          <If when={today().soon > 0}>
            <Text style={{ fontSize: type.caption, color: inkOf("hard") }}>{tr("{0} due soon", today().soon)}</Text>
          </If>
          <If when={today().overdue > 0}>
            <Text style={{ fontSize: type.caption, color: inkOf("forgot") }}>{tr("{0} overdue", today().overdue)}</Text>
          </If>
        </View>
      </If>
      <View style={{ gap: space.xs }}>
        <View style={{ flexDirection: "row", justifyContent: "space-between" }}>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{tr("Reviewed today")}</Text>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{`${today().reviewed} / ${total()}`}</Text>
        </View>
        <Meter value={total() === 0 ? 0 : today().reviewed / total()} height={8} />
      </View>
      <Button label={due() > 0 ? tr("Start review") : tr("Open")} icon={learningState().unlocked ? "playCircle" : "lock"} variant="primary" onPress={() => navigate({ name: "review" })} />
      <If when={today().streak > 0}>
        <Text class="text-muted-foreground" style={{ fontSize: type.caption, textAlign: "center" }}>{tr("{0} days in a row", today().streak)}</Text>
      </If>
    </Panel>
  );
}

/** One row of a card of tools: an icon, a title and a line under it. */
function ToolRow(props: { icon: IconName; title: string; detail: string; onPress: () => void }) {
  return (
    <Tap label={props.title} onPress={props.onPress}>
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.md }}>
        <Icon name={props.icon} size={20} tone="primary" />
        <View style={{ flex: 1 }}>
          <Text class="text-foreground" style={{ fontSize: type.body, fontWeight: "600", numberOfLines: 1 }}>{props.title}</Text>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption, numberOfLines: 2 }}>{props.detail}</Text>
        </View>
        <Icon name="caretRight" size={14} tone="muted-foreground" />
      </View>
    </Tap>
  );
}

/** My learning (`_ToolsCard`): the vocabulary book and the dictionaries. */
function ToolsCard() {
  const ready = () => learningState().packs.filter((p) => p.state === "ready" || p.state === "downloaded" || p.state === "loading");
  return (
    <Panel title={tr("My learning")}>
      <ToolRow
        icon="bookOpenText"
        title={tr("Vocabulary book")}
        detail={learningState().wordsSaved === 0 ? tr("Tap a word in a video's subtitles to save it.") : tr("{0} words", learningState().wordsSaved)}
        onPress={() => navigate({ name: "vocabulary" })}
      />
      <ToolRow icon="fileArrowUp" title={tr("Import known words")} detail={tr("Anki, a word list or an exam level")} onPress={() => (learningState().unlocked ? askLearning({ name: "known" }) : showLocked())} />
      <ToolRow
        icon="translate"
        title={tr("Offline dictionaries")}
        detail={ready().length === 0 ? tr("None downloaded yet.") : `${ready().slice(0, 3).map((p) => packName(p.language)).join(" · ")} · ${tr("Installed")}`}
        onPress={() => navigate({ name: "settings", category: "learning" })}
      />
    </Panel>
  );
}

/** Where the data comes from and what activation keeps (`_AboutCard`). */
function AboutCard() {
  return (
    <Panel>
      <ToolRow icon="sealCheck" title={tr("Orders and refunds")} detail={tr("Getting your code again, devices, refunds, and whom to write to")} onPress={() => askLearning({ name: "orders" })} />
      <ToolRow icon="info" title={tr("Data sources and licenses")} detail={tr("The dictionaries are open data: who made them and under which license")} onPress={() => askLearning({ name: "sources" })} />
      <ToolRow icon="shieldWarning" title={tr("Activation and privacy")} detail={tr("What the license server keeps, for how long, and how to have it deleted")} onPress={() => askLearning({ name: "privacy" })} />
    </Panel>
  );
}

/** The last imports and exports (`_RecentLogCard`). */
function RecentLog(props: { entries: LogEntry[] }) {
  const what = (kind: string): [IconName, string] =>
    kind === "knownWords" ? ["fileArrowUp", "Import known words"] : kind === "levelList" ? ["fileArrowUp", "Imported an exam word list"] : kind === "ankiFile" ? ["cards", "Exported an Anki file"] : kind === "csv" ? ["fileText", "Exported a CSV file"] : ["paperPlaneRight", "Sent to Anki"];
  return (
    <Panel title={tr("Recent imports and exports")}>
      <Each of={props.entries.slice(0, 5)}>
        {(entry) => (
          <View style={{ flexDirection: "row", alignItems: "center", gap: space.md }}>
            <Icon name={what(entry().kind)[0]} size={18} tone="muted-foreground" />
            <View style={{ flex: 1 }}>
              <Text class="text-foreground" style={{ fontSize: type.body, fontWeight: "600", numberOfLines: 2 }}>{tr(what(entry().kind)[1])}</Text>
              <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{`${tr("{0} words", entry().count)} · ${formatAgo(entry().at)}`}</Text>
            </View>
          </View>
        )}
      </Each>
    </Panel>
  );
}

/** The first steps (`_GettingStarted`): a dictionary, a word looked up, a
 * word saved; closed for good once done or dismissed. */
function FirstSteps() {
  const s = () => learningState();
  const steps = () => [
    [s().packs.some((p) => p.state === "ready" || p.state === "downloaded" || p.state === "loading"), tr("Install a dictionary")],
    [s().lookedUp, tr("Tap a word in the subtitles")],
    [s().wordsSaved > 0, tr("Save a word")],
  ] as const;
  const next = () => steps().findIndex((step) => !step[0]);
  const done = () => steps().filter((step) => step[0]).length;
  return (
    <If when={!s().guideClosed && done() < 3}>
      <Panel
        title={tr("First steps")}
        trailing={
          <View style={{ flexDirection: "row", alignItems: "center", gap: space.xs }}>
            <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{`${done()}/3`}</Text>
            <Button label={tr("Close")} icon="x" iconOnly variant="ghost" size="sm" onPress={() => (Learning.closeGuide(), refreshLearning())} />
          </View>
        }
      >
        <Meter value={done() / 3} height={4} color={inkOf("learning")} />
        <If when={next() >= 0}>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{tr("Next: {0}", steps()[next()][1])}</Text>
        </If>
      </Panel>
    </If>
  );
}

/** 学习, the rail's page (lib/ui/learning/learning_home.dart): the
 * videos and a level invitation first, today's review and the learner's
 * tools at the side. */
export function LearningHome(props: { onOpen: (video: VideoSummary) => void }) {
  const width = signal(0);
  refreshReview();
  const chinese = () => interfaceLanguage().startsWith("zh");
  const language = () => kept().language ?? studyLanguage(chinese());
  const s = () => learningState();
  const askLevel = () => levelIn(language()) < 0 && !kept().asked.includes(language());
  const inner = () => Math.max(240, Math.min(1200, width() - space.xl * 2));
  const bench = () => (width() >= 920 + space.xl * 2 ? Math.min(320, Math.max(284, inner() * 0.28)) : 0);
  const videos = () => inner() - (bench() > 0 ? bench() + GAP : 0);
  const columns = () => (width() >= 1600 ? 4 : width() >= 1280 ? 3 : width() >= 1024 ? 2 : 1);
  const label = (l: string) => (levelName(l) ? `${packName(l)} · ${levelName(l)}` : packName(l));
  const languages = () => LevelTest.languages();
  const test = "\u0000test";
  const workbench = () => (
    <View style={{ gap: space.lg }}>
      <If when={s().wordsSaved > 0 || reviewToday().queue.length > 0 || reviewToday().reviewed > 0}>
        <ReviewCard />
      </If>
      <ToolsCard />
      <If when={LearningLog.entries().length > 0}>
        <RecentLog entries={LearningLog.entries()} />
      </If>
      <FirstSteps />
    </View>
  );
  return (
    <Scroll style={{ flex: 1 }} contentStyle={{ alignItems: "center", paddingBottom: 40 }}>
      <View onLayout={(e) => width.set(e.bounds.size.width)} style={{ width: "100%", alignItems: "center" }}>
        <View style={{ width: inner(), gap: GAP, paddingTop: space.lg }}>
          <View style={{ flexDirection: "row", alignItems: "center", gap: space.md }}>
            <View style={{ flex: 1 }}>
              <Text role="header" class="text-foreground font-display" style={{ fontSize: 24, fontWeight: "700" }}>{tr("Learning")}</Text>
              <Text class="text-muted-foreground" style={{ fontSize: type.body }}>
                {s().licensed ? tr("{0} words in your vocabulary book", s().wordsSaved) : tr("Watch videos, learn languages")}
              </Text>
            </View>
            <Choice
              label={tr("Learning language")}
              items={[
                ...languages().map((l) => ({ value: l, title: label(l) })),
                { value: test, title: levelIn(language()) < 0 ? tr("Start the test") : tr("Test again") },
              ]}
              value={language()}
              onChange={(l) => (l === test ? navigate({ name: "levelTest", language: language() }) : keep({ language: l }))}
            />
            <Button label={tr("Learning settings")} icon="gear" iconOnly variant="ghost" onPress={() => navigate({ name: "settings", category: "learning" })} />
          </View>
          <View style={{ flexDirection: "row", alignItems: "flex-start", gap: GAP }}>
            <View style={{ flex: 1, gap: GAP }}>
              <If when={s().licenseStopped}>
                <Panel title={tr("The learning pack is stopped on this device")}>
                  <Text class="text-muted-foreground" style={{ fontSize: type.body }}>{stopped(s().stopReason)}</Text>
                </Panel>
              </If>
              <ContinueCard onOpen={props.onOpen} />
              <If when={askLevel()}>
                <LevelStart language={language()} />
              </If>
              <Picks language={language()} columns={columns()} width={videos()} onOpen={props.onOpen} />
              <If when={bench() === 0}>{workbench()}</If>
              <PackCard width={inner()} />
              <AboutCard />
            </View>
            <If when={bench() > 0}>
              <View style={{ width: bench() }}>{workbench()}</View>
            </If>
          </View>
        </View>
      </View>
    </Scroll>
  );
}
