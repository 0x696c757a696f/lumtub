import { type JSX, Scroll, signal, Text, untracked, View } from "nsh";
import { Button as BaseButton, Input, Switch } from "nsh/base";
import { Languages, Skins } from "lumtub-native";
import { font, fontChoices, skin, useFont, useSkin } from "../app/appearance";
import { language, languageChoice, languages, tr, useLanguage } from "../app/l10n";
import {
  defaultQuality,
  defaultSpeed,
  type ProxyMode,
  proxyAddress,
  proxyMode,
  QUALITY_HEIGHTS,
  SPEEDS,
  subtitleLanguage,
  subtitlesOn,
  useDefaultQuality,
  useDefaultSpeed,
  useProxy,
  useSubtitleLanguage,
  useSubtitlesOn,
} from "../app/preferences";
import { Button, Icon, type IconName, Picker, SearchField, space, type } from "../ui";
import { LaterPage } from "./later";

/** The Flutter app's settings groups, in its order (lib/ui/pages/settings_sections.dart
 * `SettingsCategory`): what each is called, what it holds, its icon. */
const CATEGORIES: { id: string; title: string; subtitle: string; icon: IconName }[] = [
  { id: "play", title: "Playback settings", subtitle: "Speed, autoplay, play order, mini player, fullscreen, lights off", icon: "playCircle" },
  { id: "quality", title: "Quality & decoding", subtitle: "Default quality, video formats, hardware decoding, playback test", icon: "highDefinition" },
  { id: "sound", title: "Sound", subtitle: "Audio quality, output device, volume, normalization, skipping silence", icon: "speakerHigh" },
  { id: "picture", title: "Picture", subtitle: "Scaling, debanding, frame interpolation, video sync, mpv options", icon: "image" },
  { id: "subtitles", title: "Subtitles & translation", subtitle: "Subtitle languages and style, translation and AI", icon: "subtitles" },
  { id: "learning", title: "Learning", subtitle: "Learning pack, dictionaries, pausing after each line, blurred translation", icon: "graduationCap" },
  { id: "controls", title: "Controls & shortcuts", subtitle: "Player controls, progress bar, keyboard and mouse", icon: "keyboard" },
  { id: "network", title: "Network", subtitle: "Proxy, encrypted DNS, certificates, playback source, buffering", icon: "globe" },
  { id: "recommend", title: "Home & recommendations", subtitle: "For you, Continue watching, Not interested, focus mode", icon: "compass" },
  { id: "filters", title: "Filters & blocking", subtitle: "Blocked channels, block lists, Shorts, AI videos, keywords, length", icon: "funnel" },
  { id: "subscriptions", title: "Subscription settings", subtitle: "Subscription feed refresh and filtering", icon: "stackSimple" },
  { id: "enhance", title: "YouTube extras", subtitle: "SponsorBlock, dislikes, DeArrow", icon: "puzzlePiece" },
  { id: "privacy", title: "Privacy settings", subtitle: "Incognito mode, watch history, playback progress, connected servers", icon: "shieldWarning" },
  { id: "style", title: "Appearance", subtitle: "Language, theme, skins, fonts, warm light, layout, tray", icon: "cards" },
  { id: "storage", title: "Storage & updates", subtitle: "Components, updates, cache, download and data locations, backup", icon: "hardDrive" },
  { id: "account", title: "YouTube account", subtitle: "Browser sign-in, Google sign-in, syncing subscriptions and playlists", icon: "userCircle" },
  { id: "about", title: "About", subtitle: "Version, logs, diagnostics, open-source licenses", icon: "info" },
];

/** At least this wide, the groups and the chosen group's settings sit
 * side by side (`SettingsPage.wideWidth`). */
const WIDE = 720;

/** One setting: its name, for the search, and its row. */
interface Entry {
  title: string;
  /** Other words it is found by. */
  words?: string;
  row: () => JSX.Element;
}

/** Settings (lib/ui/pages/settings_page.dart): a search box and the groups
 * at the left, the chosen group's settings at the right; in a narrow
 * window the groups alone, a group opening in their place. The settings
 * this build applies have rows; the rest of a group's are still to come. */
export function SettingsPage() {
  const width = signal(0);
  const chosen = signal("style");
  /** In a narrow window, the group opened, or none for the list. */
  const opened = signal<string | null>(null);
  const query = signal("");
  const wide = () => width() >= WIDE;
  const searching = () => query().trim().length > 0;

  const matching = () => {
    const q = query().trim().toLowerCase();
    const rows: Entry[] = [];
    for (const c of CATEGORIES) {
      const whole = tr(c.title).toLowerCase().includes(q);
      for (const e of entries(c.id)) {
        if (whole || e.title.toLowerCase().includes(q) || (e.words ?? "").toLowerCase().includes(q)) rows.push(e);
      }
    }
    return rows;
  };

  const choose = (id: string) => {
    query.set("");
    chosen.set(id);
    if (!wide()) opened.set(id);
  };

  const list = () => (
    <Scroll style={{ flex: 1 }} contentStyle={{ paddingBottom: space.xl }}>
      <View style={{ paddingHorizontal: space.lg, paddingTop: space.sm, paddingBottom: space.md }}>
        <SearchField value={query()} placeholder={tr("Search settings")} onChange={(v) => query.set(v)} onSubmit={() => {}} />
      </View>
      <If when={!searching() || wide()}>
        <View role="tablist" accessibilityLabel={tr("Settings")}>
          <Each of={CATEGORIES}>
            {(c) => (
              <CategoryTile
                title={tr(c().title)}
                subtitle={c().id === "account" || c().id === "about" ? "" : tr(c().subtitle)}
                icon={c().icon}
                selected={wide() && !searching() && chosen() === c().id}
                onPress={() => choose(c().id)}
              />
            )}
          </Each>
        </View>
      </If>
      <If when={searching() && !wide()}>
        <Rows entries={matching()} />
      </If>
    </Scroll>
  );

  const group = (id: string) => {
    const rows = entries(id);
    const category = CATEGORIES.find((c) => c.id === id) ?? CATEGORIES[0];
    return (
      <Scroll style={{ flex: 1 }} contentStyle={{ paddingVertical: space.sm, paddingBottom: space.xl }}>
        <Rows entries={rows} />
        <View style={{ padding: space.lg }}>
          <LaterPage title={tr(category.title)} icon={category.icon} />
        </View>
      </Scroll>
    );
  };

  return (
    <View style={{ flex: 1 }} onLayout={(e) => width.set(e.bounds.size.width)}>
      <If when={wide()}>
        <View style={{ flex: 1, flexDirection: "row" }}>
          <View style={{ flex: 4 }}>{list()}</View>
          <View class="bg-border" style={{ width: 1 }} />
          <View style={{ flex: 6 }}>
            <If when={searching()}>
              <Scroll style={{ flex: 1 }} contentStyle={{ paddingVertical: space.sm, paddingBottom: space.xl }}>
                <Rows entries={matching()} />
              </Scroll>
            </If>
            <If when={!searching()}>{group(chosen())}</If>
          </View>
        </View>
      </If>
      <If when={!wide()}>
        <If when={opened() === null}>{list()}</If>
        <If when={opened() !== null}>
          <View style={{ flex: 1 }}>
            <View style={{ flexDirection: "row", alignItems: "center", gap: space.sm, padding: space.sm }}>
              <Button label={tr("Back")} icon="arrowLeft" iconOnly variant="ghost" onPress={() => opened.set(null)} />
              <Text role="header" class="text-foreground" style={{ fontSize: type.title, fontWeight: "600" }}>
                {tr(CATEGORIES.find((c) => c.id === opened())?.title ?? "")}
              </Text>
            </View>
            {group(opened() ?? "style")}
          </View>
        </If>
      </If>
    </View>
  );
}

/** A group in the list: its icon, name and what it holds (a `ListTile`). */
function CategoryTile(props: { title: string; subtitle: string; icon: IconName; selected: boolean; onPress: () => void }) {
  return (
    <BaseButton
      role="tab"
      selected={props.selected}
      accessibilityLabel={props.title}
      onPress={props.onPress}
      class={`focus-visible:ring-2 focus-visible:ring-ring ${props.selected ? "bg-accent" : "hover:bg-accent"}`}
      style={{ flexDirection: "row", alignItems: "center", gap: space.lg, paddingHorizontal: space.lg, paddingVertical: space.sm, minHeight: 56 }}
    >
      <Icon name={props.icon} size={24} tone="foreground" />
      <View style={{ flex: 1, gap: 2 }}>
        <Text class="text-foreground" style={{ fontSize: type.title, fontWeight: "500" }}>
          {props.title}
        </Text>
        <If when={props.subtitle.length > 0}>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>
            {props.subtitle}
          </Text>
        </If>
      </View>
    </BaseButton>
  );
}

function Rows(props: { entries: Entry[] }) {
  return (
    <View>
      <If when={props.entries.length === 0}>
        <View style={{ padding: space.xl, alignItems: "center" }}>
          <Text class="text-muted-foreground" style={{ fontSize: type.body }}>
            {tr("No matching settings")}
          </Text>
        </View>
      </If>
      <Each of={props.entries}>{(e) => e().row()}</Each>
    </View>
  );
}

/** A setting's row (lib/widgets/settings_tiles.dart `NormalItem`): its
 * icon, name and current value or help, and its control at the right. */
function SettingRow(props: { icon: IconName; title: string; subtitle?: string; children?: JSX.Element }) {
  return (
    <View style={{ flexDirection: "row", alignItems: "center", gap: space.lg, paddingHorizontal: space.lg, paddingVertical: space.sm, minHeight: 56 }}>
      <Icon name={props.icon} size={24} tone="foreground" />
      <View style={{ flex: 1, gap: 2 }}>
        <Text class="text-foreground" style={{ fontSize: type.body, fontWeight: "500" }}>
          {props.title}
        </Text>
        <If when={(props.subtitle ?? "").length > 0}>
          <Text class="text-muted-foreground select-text" style={{ fontSize: type.caption }}>
            {props.subtitle}
          </Text>
        </If>
      </View>
      {props.children}
    </View>
  );
}

function SwitchRow(props: { icon: IconName; title: string; subtitle?: string; checked: boolean; onChange: (on: boolean) => void }) {
  return (
    <SettingRow icon={props.icon} title={props.title} subtitle={props.subtitle}>
      <Switch
        checked={props.checked}
        accessibilityLabel={props.title}
        onChange={(e) => props.onChange(e.checked)}
        trackClass="w-10 h-6 rounded-full bg-input checked:bg-primary justify-center px-[2px] transition-colors motion-reduce:transition-none"
        thumbClass="w-5 h-5 rounded-full bg-background checked:translate-x-4 transition-transform motion-reduce:transition-none"
      />
    </SettingRow>
  );
}

const speedLabel = (s: number) => `${Number(s.toFixed(2))}x`;
const qualityLabel = (h: number) => (h === 0 ? tr("Auto (up to screen resolution)") : `${h}P`);

/** The proxy choices (lib/network_proxy.dart `ProxyMode`). */
const proxyModes = (): { value: ProxyMode; title: string }[] => [
  { value: "system", title: tr("Follow system (recommended)") },
  { value: "none", title: tr("No proxy") },
  { value: "manual", title: tr("Enter manually") },
];

/** The rows of group [id] this build has. */
function entries(id: string): Entry[] {
  switch (id) {
    case "play":
      return [
        {
          title: tr("Default speed"),
          words: tr("Playback speed"),
          row: () => (
            <SettingRow icon="gauge" title={tr("Default speed")} subtitle={tr("Current: {0}", speedLabel(defaultSpeed()))}>
              <Picker label={tr("Default speed")} searchLabel={tr("Search")} icon="gauge" items={SPEEDS.map((s) => ({ value: String(s), title: speedLabel(s) }))} value={String(defaultSpeed())} onChange={(v) => useDefaultSpeed(Number(v))} />
            </SettingRow>
          ),
        },
      ];
    case "quality":
      return [
        {
          title: tr("Default quality"),
          words: tr("Quality resolution"),
          row: () => (
            <SettingRow icon="sealCheck" title={tr("Default quality")} subtitle={tr("Current: {0}", qualityLabel(defaultQuality()))}>
              <Picker label={tr("Default quality")} searchLabel={tr("Search")} icon="sealCheck" items={QUALITY_HEIGHTS.map((h) => ({ value: String(h), title: qualityLabel(h) }))} value={String(defaultQuality())} onChange={(v) => useDefaultQuality(Number(v))} />
            </SettingRow>
          ),
        },
      ];
    case "subtitles":
      return [
        {
          title: tr("Turn on subtitles automatically"),
          row: () => <SwitchRow icon="closedCaptioning" title={tr("Turn on subtitles automatically")} checked={subtitlesOn()} onChange={useSubtitlesOn} />,
        },
        {
          title: tr("First subtitle language"),
          words: tr("Subtitle language"),
          row: () => <SubtitleLanguageRow />,
        },
      ];
    case "network":
      return [
        {
          title: tr("Network proxy"),
          words: tr("proxy Clash v2rayN system proxy http-proxy"),
          row: () => <ProxyRow />,
        },
      ];
    case "style":
      return [
        {
          title: tr("Skins"),
          row: () => (
            <SettingRow icon="palette" title={tr("Skins")}>
              <Picker label={tr("Skins")} searchLabel={tr("Search")} icon="palette" items={Skins.list().map((s) => ({ value: s.id, title: s.name }))} value={skin()} onChange={useSkin} />
            </SettingRow>
          ),
        },
        {
          title: tr("Interface language"),
          row: () => (
            <SettingRow icon="globe" title={tr("Interface language")}>
              <Picker
                label={tr("Interface language")}
                searchLabel={tr("Search")}
                icon="globe"
                items={[{ value: "system", title: tr("Follow system") }, ...languages().map((l) => ({ value: l.tag, title: l.name }))]}
                value={languageChoice()}
                onChange={(tag) => void useLanguage(tag)}
              />
            </SettingRow>
          ),
        },
        {
          title: tr("Font"),
          row: () => (
            <SettingRow icon="textAa" title={tr("Font")}>
              <Picker label={tr("Font")} searchLabel={tr("Search")} icon="textAa" items={fontChoices()} value={font()} onChange={useFont} />
            </SettingRow>
          ),
        },
      ];
    default:
      return [];
  }
}

/** The language subtitles turn on in: the interface language's, or one
 * of the languages the interface has, named in the interface language. */
function SubtitleLanguageRow() {
  const items = () => {
    const tags = languages().map((l) => l.tag);
    const names = Languages.names(language(), tags);
    const own = names[tags.indexOf(language())] || language();
    return [
      { value: "interface", title: tr("Interface language ({0})", own) },
      ...tags.map((tag, i) => ({ value: tag, title: names[i] || tag })),
    ];
  };
  const shown = () => items().find((i) => i.value === subtitleLanguage())?.title ?? subtitleLanguage();
  return (
    <SettingRow icon="subtitles" title={tr("First subtitle language")} subtitle={tr("Current: {0}", shown())}>
      <Picker label={tr("First subtitle language")} searchLabel={tr("Search")} icon="subtitles" items={items()} value={subtitleLanguage()} onChange={useSubtitleLanguage} />
    </SettingRow>
  );
}

/** The proxy: follow the system, none, or an address typed in, checked
 * by the Rust side before it is used (lib/network_proxy.dart). */
function ProxyRow() {
  // Read once: a later change of the setting must not make the row anew.
  const typed = signal(untracked(proxyAddress));
  const editing = signal(untracked(() => proxyMode() === "manual"));
  const refused = signal(false);
  const choose = (mode: string) => {
    if (mode === "manual") {
      editing.set(true);
      return;
    }
    editing.set(false);
    refused.set(false);
    useProxy(mode as ProxyMode);
  };
  const save = () => refused.set(!useProxy("manual", typed()));
  const now = () => (proxyMode() === "manual" ? proxyAddress() : proxyModes().find((m) => m.value === proxyMode())?.title ?? "");
  return (
    <View>
      <SettingRow icon="lockKey" title={tr("Network proxy")} subtitle={tr("Current: {0}", now())}>
        <Picker label={tr("Network proxy")} searchLabel={tr("Search")} icon="lockKey" items={proxyModes()} value={editing() ? "manual" : proxyMode()} onChange={choose} />
      </SettingRow>
      <If when={editing()}>
        <View style={{ flexDirection: "row", alignItems: "center", gap: space.sm, paddingLeft: 64, paddingRight: space.lg, paddingBottom: space.sm }}>
          <Input
            value={typed()}
            placeholder={tr("e.g. 127.0.0.1:7890 or socks5://127.0.0.1:7891")}
            accessibilityLabel={tr("Proxy address")}
            maxLength={300}
            onChange={(e) => typed.set(e.value)}
            onSubmit={save}
            class="bg-card border border-input rounded-(--radius) text-foreground placeholder:text-muted-foreground focus:border-ring"
            style={{ flex: 1, height: 32, paddingHorizontal: space.sm, fontSize: type.body }}
          />
          <Button label={tr("Save")} onPress={save} />
        </View>
        <If when={refused()}>
          <Text role="alert" class="text-destructive" style={{ fontSize: type.caption, paddingLeft: 64, paddingBottom: space.sm }}>
            {tr("Enter host:port, optionally prefixed with http:// or socks5://")}
          </Text>
        </If>
      </If>
    </View>
  );
}
