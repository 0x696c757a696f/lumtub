import {
  cleanup,
  colorScheme,
  Image,
  openUrl,
  Picker as FilePicker,
  platform,
  Scroll,
  signal,
  Text,
  token,
  View,
} from 'nsh';
import {type SkinName, Skins} from 'lumtub-native';
import {
  ACCENT_STYLES,
  accent,
  accentLabel,
  accentSeed,
  darkChoice,
  LEGACY_SKIN,
  PRESETS,
  presetApplied,
  reloadSkins,
  skin,
  skinsPageOpen,
  sunLabel,
  THEME_MODES,
  type ThemeMode,
  useDark,
  usePreset,
  useSkin,
} from '../app/appearance';
import {glassOn, glassState} from '../app/glass';
import {language, tr, trMessage} from '../app/l10n';
import {useSkinBackground, useSkinGlass} from '../app/looks';
import {back} from '../app/nav';
import {say} from '../app/say';
import {
  Button,
  Icon,
  type IconName,
  moving,
  Picker,
  Pressable,
  SKIN_GLASS_MIN,
  skinBackdrop,
  skinGlass,
  skinRevision,
  space,
  Swatch,
  tint,
  type,
} from '../ui';
import {ColorSelect, shown} from './accent';
import {GlassRows, hoursLabel, SettingRow, SwitchRow} from './settings';

const GUIDE =
  'https://github.com/0x696c757a696f/lumtub/blob/main/skins/README.md';
/** A card's width and its preview's height (`SkinCard`). */
/** The biggest skin file Settings takes, in bytes. */
const SKIN_FILE_MAX = 32 << 20;
const CARD_WIDTH = 168;
const PREVIEW_HEIGHT = 104;
/** The glass's steps offered, from the clearest to solid. */
const GLASS_STEPS = Array.from({length: 8}, (_, i) => 30 + i * 10);
const HOURS = Array.from({length: 24}, (_, h) => ({
  value: String(h),
  title: `${h}:00`,
}));

/** The theme modes' names (`themeModes` and the two schedules). */
const themeModeNames = (): Record<ThemeMode, string> => ({
  system: tr('Follow system'),
  light: tr('Light'),
  dark: tr('Dark'),
  sun: tr('Dark from sunset to sunrise'),
  hours: tr('Dark during set hours'),
});

/** The theme mode now, as the row says it (`_darkLabel`). */
function darkLabel(): string {
  const choice = darkChoice();
  if (choice.mode === 'sun')
    return tr('Dark from sunset to sunrise ({0})', sunLabel());
  if (choice.mode === 'hours')
    return tr('Dark from {0}', hoursLabel(choice.darkStart, choice.darkEnd));
  return themeModeNames()[choice.mode];
}

/** Light, dark or following the system, the sun or set hours, and the
 * hours when they are set (`themeModeTiles`). */
function ThemeModeRows() {
  return (
    <View>
      <SettingRow
        icon="sunHorizon"
        title={tr('Theme mode')}
        subtitle={darkLabel()}
        pick={{
          items: THEME_MODES.map(m => ({value: m, title: themeModeNames()[m]})),
          value: darkChoice().mode,
          onChange: v => useDark({mode: v as ThemeMode}),
        }}
      />
      <If when={darkChoice().mode === 'hours'}>
        <SettingRow
          icon="clock"
          title={tr('Dark hours')}
          subtitle={hoursLabel(darkChoice().darkStart, darkChoice().darkEnd)}
        >
          <View style={{flexDirection: 'row', gap: space.sm}}>
            <Picker
              label={`${tr('Dark hours')} · ${tr('From')}`}
              searchLabel={tr('Search')}
              icon="clock"
              items={HOURS}
              value={String(darkChoice().darkStart)}
              onChange={v => useDark({darkStart: Number(v)})}
            />
            <Picker
              label={`${tr('Dark hours')} · ${tr('to')}`}
              searchLabel={tr('Search')}
              icon="clock"
              items={HOURS}
              value={String(darkChoice().darkEnd)}
              onChange={v => useDark({darkEnd: Number(v)})}
            />
          </View>
        </SettingRow>
      </If>
    </View>
  );
}

function Header(props: {text: string}) {
  return (
    <Text
      role="header"
      class="text-primary"
      style={{
        fontSize: type.body,
        fontWeight: '600',
        paddingHorizontal: space.lg,
        paddingTop: space.lg,
        paddingBottom: space.sm,
      }}
    >
      {props.text}
    </Text>
  );
}

function Tip(props: {text: string}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        gap: space.sm,
        paddingHorizontal: space.lg,
        paddingTop: space.md,
        paddingBottom: space.xs,
      }}
    >
      <Icon name="info" size={16} tone="muted-foreground" />
      <Text
        class="text-muted-foreground"
        style={{flex: 1, fontSize: type.caption, lineHeight: 18}}
      >
        {props.text}
      </Text>
    </View>
  );
}

/** A row that does one thing when pressed (`NormalItem` with `onTap`). */
function ActionRow(props: {
  icon: IconName;
  title: string;
  subtitle: string;
  onPress: () => void;
}) {
  return (
    <SettingRow
      icon={props.icon}
      title={props.title}
      subtitle={props.subtitle}
      onPress={props.onPress}
    />
  );
}

/** Skin [id]'s side drawn as a tiny window, as a picture's address. */
function previewOf(id: string, dark: boolean, width: number): string {
  skinRevision();
  const svg = Skins.preview(id, dark, width, PREVIEW_HEIGHT);
  return svg ? `data:image/svg+xml;utf8,${encodeURIComponent(svg)}` : '';
}

/** A skin drawn as a tiny window: its background, title bar, a card and
 * a button, with its name under it (`SkinCard`); both sides of a skin
 * that follows the theme mode. */
function SkinCard(props: {skin: SkinName}) {
  const hovered = signal(false);
  const selected = () => skin() === props.skin.id;
  const halves = () =>
    props.skin.sides === 'both' ? [false, true] : [props.skin.sides === 'dark'];
  return (
    <Pressable
      look="card"
      role="button"
      selected={selected()}
      accessibilityLabel={props.skin.name}
      tooltip={props.skin.description || undefined}
      onPress={() => useSkin(props.skin.id)}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
      style={{width: CARD_WIDTH, alignItems: 'center', gap: 2}}
    >
      <View
        class={`${selected() ? 'border-primary' : hovered() ? 'border-muted-foreground' : 'border-border'} ${moving('transition-transform')}`}
        style={{
          width: CARD_WIDTH,
          height: PREVIEW_HEIGHT,
          flexDirection: 'row',
          borderRadius: 8,
          borderWidth: selected() ? 2.5 : hovered() ? 1.5 : 1,
          overflow: 'hidden',
          transform: [{scale: hovered() ? 1.03 : 1}],
          boxShadow: hovered()
            ? `0 4px 12px ${tint('shadow', 0.18)}`
            : undefined,
        }}
      >
        <Each of={halves()}>
          {dark => (
            <View style={{flex: 1, overflow: 'hidden'}}>
              <Image
                src={previewOf(
                  props.skin.id,
                  dark(),
                  CARD_WIDTH / halves().length,
                )}
                accessible={false}
                style={{
                  width: CARD_WIDTH / halves().length,
                  height: PREVIEW_HEIGHT,
                }}
              />
            </View>
          )}
        </Each>
      </View>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.xs,
          paddingTop: space.xs,
          maxWidth: CARD_WIDTH,
        }}
      >
        <If when={selected()}>
          <Icon name="checkCircle" fill size={14} tone="primary" />
        </If>
        <Text
          class={selected() ? 'text-primary' : 'text-muted-foreground'}
          style={{
            fontSize: type.caption,
            fontWeight: selected() ? '600' : '400',
            numberOfLines: 1,
          }}
        >
          {props.skin.name}
        </Text>
      </View>
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.small, fontWeight: '600'}}
      >
        {props.skin.sides === 'both'
          ? tr('Light and dark')
          : props.skin.sides === 'dark'
            ? tr('Dark only')
            : tr('Light only')}
      </Text>
      <If when={props.skin.description}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.small, textAlign: 'center', numberOfLines: 2}}
        >
          {props.skin.description}
        </Text>
      </If>
    </Pressable>
  );
}

/** The Legacy look's card (`SkinCard` with no skin): Lumtub's earlier
 * look, in nsh-m3's Material 3 colours. */
const legacyCard = (): SkinName => ({
  id: LEGACY_SKIN,
  name: tr('Legacy'),
  description: tr("Lumtub's earlier look"),
  sides: 'both',
  scheme: false,
  own: false,
});

function Grid(props: {skins: SkinName[]; legacy?: boolean}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        gap: space.md,
        paddingHorizontal: space.md,
      }}
    >
      <Each
        of={props.legacy ? [legacyCard(), ...props.skins] : props.skins}
        key={s => s.id}
      >
        {s => <SkinCard skin={s()} />}
      </Each>
    </View>
  );
}

/** Settings › Appearance › Skins (lib/ui/pages/skins_page.dart): the theme
 * mode, the glass and background of the skin in use, the window's
 * transparency, the built-in skins, the user's own, and the tools for
 * making one. The user's skins are looked at for saved changes while it
 * is open. */
export function SkinsPage() {
  skinsPageOpen.set(true);
  cleanup(() => skinsPageOpen.set(false));
  const skins = () => {
    skinRevision();
    // The built-in skins' names are the interface's own words.
    return Skins.list(language()).map(s =>
      s.own ? s : {...s, name: tr(s.name), description: tr(s.description)},
    );
  };
  const problems = () => {
    skinRevision();
    return Skins.problems();
  };
  const dark = () => colorScheme() === 'dark';
  const choosing = signal(false);
  /** The colour scheme in use, none once an accent was chosen over it. */
  const schemeName = () =>
    accent().on
      ? undefined
      : skins().find(s => s.scheme && s.id === skin())?.name;
  const desktopShown = () => glassOn() && glassState().shown;
  const newSkin = () => {
    try {
      const folder = Skins.newSkin();
      reloadSkins();
      Skins.reveal(folder);
      say(
        tr(
          'Made {0}. Edit skin.jsonc in it; Lumtub shows each change when you save',
          folder,
        ),
      );
    } catch (error) {
      say(tr('Could not make the skin: {0}', trMessage(error)));
    }
  };
  // A phone has no skins folder to drop a skin into (`_importSkin`).
  const addSkin = async () => {
    let picked;
    try {
      picked = await FilePicker.pickFiles({
        filters: [{name: tr('Skin'), extensions: ['zip', 'jsonc', 'json']}],
        maxSize: SKIN_FILE_MAX,
      });
    } catch {
      say(tr('Could not open the file'));
      return;
    }
    const file = picked[0]?.file;
    if (!file) return;
    try {
      const id = await Skins.import(
        new Uint8Array(await file.arrayBuffer()),
        file.name,
      );
      reloadSkins();
      say(tr('Added {0}', Skins.name(id, language())));
    } catch (error) {
      say(tr('This is not a skin: {0}', trMessage(error)));
    }
  };
  return (
    <View style={{flex: 1}}>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.sm,
          padding: space.sm,
        }}
      >
        <Button
          label={tr('Back')}
          icon="arrowLeft"
          iconOnly
          variant="ghost"
          onPress={() => back()}
        />
        <Text
          role="header"
          class="text-foreground"
          style={{fontSize: type.title, fontWeight: '600'}}
        >
          {tr('Skins')}
        </Text>
      </View>
      <Scroll style={{flex: 1}} contentStyle={{paddingBottom: 40}}>
        <ThemeModeRows />
        <If when={token('skin-glass') === 1}>
          <SettingRow
            icon="drop"
            title={tr('Glass')}
            subtitle={tr('{0}% solid', Math.round(skinGlass() * 100))}
            pick={{
              items: GLASS_STEPS.map(p => ({
                value: String(p),
                title: tr('{0}% solid', p),
              })),
              value: String(
                Math.max(
                  SKIN_GLASS_MIN * 100,
                  Math.round(skinGlass() * 10) * 10,
                ),
              ),
              onChange: v => useSkinGlass(Number(v) / 100),
            }}
          />
        </If>
        <If when={Skins.hasBackground(skin(), dark())}>
          <SwitchRow
            icon="image"
            title={tr('Skin background')}
            subtitle={
              desktopShown()
                ? tr('Not shown while the window shows the desktop')
                : tr(
                    "The skin's pictures and landscape behind the pages; off leaves a plain color",
                  )
            }
            checked={skinBackdrop()}
            disabled={desktopShown()}
            onChange={useSkinBackground}
          />
        </If>
        <Header text={tr('Window transparency')} />
        <GlassRows />
        <If when={glassOn()}>
          <Tip
            text={tr(
              'Words stay readable: they glow on the frame, and the glass gets no clearer than text can be read over anything behind it, so with the whole window see-through some skins stay fairly solid. Video is always solid.',
            )}
          />
        </If>
        <Header text={tr('Color schemes')} />
        <Grid legacy skins={skins().filter(s => s.scheme)} />
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            gap: space.md,
            paddingHorizontal: space.md,
            paddingTop: space.md,
          }}
        >
          <Each of={PRESETS}>
            {(preset, i) => (
              <Swatch
                rgb={shown(preset().seed, preset().style)}
                label={tr(preset().name)}
                selected={presetApplied(i())}
                onPress={() => usePreset(i())}
              />
            )}
          </Each>
        </View>
        <SettingRow
          icon="eyedropper"
          title={tr('Custom color')}
          subtitle={
            schemeName()
              ? tr('Set by the {0} color scheme', schemeName() ?? '')
              : tr(
                  'Current: {0} · {1}',
                  accentLabel(),
                  tr(
                    ACCENT_STYLES.find(s => s.id === accent().variant)?.name ??
                      '',
                  ),
                )
          }
          onPress={() => choosing.set(true)}
        >
          <Swatch rgb={accentSeed()} label={accentLabel()} size={24} />
        </SettingRow>
        <If when={choosing()}>
          <ColorSelect onClose={() => choosing.set(false)} />
        </If>
        <Tip
          text={tr(
            "These follow light and dark mode and keep Lumtub's own shapes; the colors change, and the title bar and menu bar take the same colors.",
          )}
        />
        <Header text={tr('Built-in skins')} />
        <Grid skins={skins().filter(s => !s.scheme && !s.own)} />
        <Tip
          text={tr(
            'A skin changes the colors, shapes, window frame and decorations. Warm light and Low resource mode still work: warm light tints skins too, and Low resource mode leaves out their decorations.',
          )}
        />
        <If when={skins().some(s => s.own)}>
          <Header text={tr('Your skins')} />
          <Grid skins={skins().filter(s => s.own)} />
        </If>
        <Header text={tr('Make your own')} />
        <ActionRow
          icon="plus"
          title={tr('New skin')}
          subtitle={tr(
            'Copies the commented template into your skins folder and opens it',
          )}
          onPress={newSkin}
        />
        <If
          when={platform.os === 'android' || platform.os === 'ios'}
          else={
            <ActionRow
              icon="folderOpen"
              title={tr('Open skins folder')}
              subtitle={Skins.folder()}
              onPress={() => Skins.reveal(null)}
            />
          }
        >
          <ActionRow
            icon="plus"
            title={tr('Add a skin from a file')}
            subtitle={tr("A skin.jsonc, or a zip of a skin's folder")}
            onPress={() => void addSkin()}
          />
        </If>
        <ActionRow
          icon="arrowClockwise"
          title={tr('Reload skins')}
          subtitle={tr(
            'Saved changes show by themselves; this is for folders that cannot be watched',
          )}
          onPress={reloadSkins}
        />
        <ActionRow
          icon="question"
          title={tr('How to make a skin')}
          subtitle={tr('The guide, the format and the pitfalls to avoid')}
          onPress={() => void openUrl(GUIDE)}
        />
        <If when={problems().length > 0}>
          <Header text={tr('Problems found')} />
          <Each of={problems()}>
            {p => (
              <View
                style={{
                  flexDirection: 'row',
                  gap: space.lg,
                  paddingHorizontal: space.lg,
                  paddingVertical: space.sm,
                }}
              >
                <Icon name="warning" size={24} tone="destructive" />
                <View style={{flex: 1, gap: 2}}>
                  <Text
                    class="text-foreground"
                    style={{fontSize: type.body, fontWeight: '500'}}
                  >
                    {p().name}
                  </Text>
                  <Text
                    class="text-muted-foreground select-text"
                    style={{fontSize: type.caption}}
                  >
                    {p().text}
                  </Text>
                </View>
              </View>
            )}
          </Each>
        </If>
      </Scroll>
    </View>
  );
}
