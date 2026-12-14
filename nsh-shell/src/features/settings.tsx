import { type JSX, Text, View } from "nsh";
import { Skins } from "lumtub-native";
import { font, fontChoices, skin, useFont, useSkin } from "../app/appearance";
import { languageChoice, languages, tr, useLanguage } from "../app/l10n";
import { Picker, space, type } from "../ui";
import { LaterPage } from "./later";

/** Settings: for now the appearance choices that change the whole
 * window (skin, interface language, font), as the Flutter app's
 * Appearance page (lib/ui/pages/settings_subpages.dart). */
export function SettingsPage() {
  const skins = Skins.list();
  const languageItems = () => [
    { value: "system", title: tr("Follow system") },
    ...languages().map((l) => ({ value: l.tag, title: l.name })),
  ];
  return (
    <View style={{ flex: 1, padding: space.xl, gap: space.lg }}>
      <Text role="header" class="text-foreground font-display" style={{ fontSize: type.heading, fontWeight: "700" }}>
        {tr("Appearance")}
      </Text>
      <Row label={tr("Skins")}>
        <Picker label={tr("Skins")} searchLabel={tr("Search")} icon="palette" items={skins.map((s) => ({ value: s.id, title: s.name }))} value={skin()} onChange={useSkin} />
      </Row>
      <Row label={tr("Interface language")}>
        <Picker label={tr("Interface language")} searchLabel={tr("Search")} icon="globe" items={languageItems()} value={languageChoice()} onChange={(tag) => void useLanguage(tag)} />
      </Row>
      <Row label={tr("Font")}>
        <Picker label={tr("Font")} searchLabel={tr("Search")} icon="textAa" items={fontChoices()} value={font()} onChange={useFont} />
      </Row>
      <LaterPage title={tr("Settings")} icon="gear" />
    </View>
  );
}

function Row(props: { label: string; children?: JSX.Element }) {
  return (
    <View style={{ flexDirection: "row", alignItems: "center", gap: space.lg, maxWidth: 720 }}>
      <Text class="text-foreground" style={{ width: 200, fontSize: type.body }}>
        {props.label}
      </Text>
      <View style={{ flex: 1 }}>{props.children}</View>
    </View>
  );
}
