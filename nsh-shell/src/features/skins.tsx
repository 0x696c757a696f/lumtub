// Settings › Appearance › Skins (lib/ui/pages/skins_page.dart).
import {
  cleanup,
  colorScheme,
  computed,
  effect,
  Image,
  type ImageAsset,
  openUrl,
  Picker as FilePicker,
  platform,
  Scroll,
  signal,
  token,
  View,
} from 'nsh';
import {type SkinName, Skins} from 'lumtub-native';
import {
  ACCENT_STYLES,
  accent,
  accentLabel,
  accentSeed,
  LEGACY_SKIN,
  reloadSkins,
  skin,
  skinsPageOpen,
  useSkin,
} from '../app/appearance';
import {glassOn, glassState} from '../app/glass';
import {language, tr, trMessage} from '../app/l10n';
import {useSkinBackground, useSkinGlass} from '../app/looks';
import {navigate} from '../app/nav';
import {say} from '../app/say';
import {
  smoothWheel,
  drawing,
  forgetDrawing,
  Icon,
  LookCard,
  PageBar,
  SKIN_GLASS_MIN,
  skinBackdrop,
  skinGlass,
  skinRevision,
  space,
  Swatch,
} from '../ui';
import {PresetCards} from './accent';
import {glassEntries, themeModeEntries} from './look-settings';
import {
  type Entry,
  headerEntry,
  RowsPane,
  Rows,
  tipEntry,
} from './setting-section';
import {PlainRow, SettingRow, SlideRow, SwitchRow} from './setting-tiles';

const GUIDE =
  'https://github.com/0x696c757a696f/lumtub/blob/main/skins/README.md';
/** The biggest skin file Settings takes, in bytes. */
const SKIN_FILE_MAX = 32 << 20;
/** A card's width and its picture's height (`SkinCard`). */
const CARD_WIDTH = 168;
const PREVIEW_HEIGHT = 104;

/** Skin [id]'s side drawn as a tiny window; empty until it is drawn. */
function Preview(props: {id: string; dark: boolean; width: number}) {
  const picture = signal<ImageAsset | null>(null);
  effect(() => {
    skinRevision();
    let shown = true;
    let made: ImageAsset | null = null;
    cleanup(() => {
      shown = false;
      forgetDrawing(made);
    });
    const {id, dark, width} = props;
    void Skins.preview(id, dark, width, PREVIEW_HEIGHT).then(svg => {
      if (!shown) return;
      made = drawing(svg);
      picture.set(made);
    });
  });
  return (
    <Image
      src={picture() ?? ''}
      accessible={false}
      style={{width: props.width, height: PREVIEW_HEIGHT}}
    />
  );
}

/** A skin as a tiny window: its background, title bar, a card and a button;
 * both sides of a skin that follows the theme mode. */
function SkinCard(props: {skin: SkinName}) {
  const halves = () =>
    props.skin.sides === 'both' ? [false, true] : [props.skin.sides === 'dark'];
  const width = () => CARD_WIDTH / halves().length;
  return (
    <LookCard
      lifts
      name={props.skin.name}
      width={CARD_WIDTH}
      height={PREVIEW_HEIGHT}
      selected={skin() === props.skin.id}
      sides={
        props.skin.id === LEGACY_SKIN
          ? undefined
          : props.skin.sides === 'both'
            ? tr('Light and dark')
            : props.skin.sides === 'dark'
              ? tr('Dark only')
              : tr('Light only')
      }
      note={props.skin.description}
      onPress={() => useSkin(props.skin.id)}
    >
      <View style={{flexDirection: 'row'}}>
        <Each of={halves()}>
          {dark => <Preview id={props.skin.id} dark={dark()} width={width()} />}
        </Each>
      </View>
    </LookCard>
  );
}

/** The Legacy look's card (`SkinCard` with no skin): Lumtub's earlier
 * look, drawn as one light window. */
const legacyCard = (): SkinName => ({
  id: LEGACY_SKIN,
  name: tr('Legacy'),
  description: tr("Lumtub's earlier look"),
  sides: 'light',
  scheme: false,
  own: false,
});

function Grid(props: {skins: SkinName[]}) {
  return (
    <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}>
      <Each of={props.skins} key={s => s.id}>
        {s => <SkinCard skin={s()} />}
      </Each>
    </View>
  );
}

/** Makes a skin from the template and shows its folder. */
function newSkin(): void {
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
}

/** Takes in a skin the user picks, on a device with no skins folder to
 * drop it into (`_importSkin`). */
async function addSkin(): Promise<void> {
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
}

/** Every skin there is, the built-in ones named in the interface's
 * language. */
function allSkins(): SkinName[] {
  skinRevision();
  return Skins.list(language()).map(s =>
    s.own ? s : {...s, name: tr(s.name), description: tr(s.description)},
  );
}

const hasGlass = () => token('skin-glass') === 1;
const hasBackground = () =>
  Skins.hasBackground(skin(), colorScheme() === 'dark');
/** Seeing the desktop, the window is glass in the skin's colours and its
 * pictures are not drawn. */
const desktopShown = () => glassOn() && glassState().shown;

/** What the skin in use lets change: how solid its glass is, and whether
 * its pictures are drawn. */
function ownEntries(): Entry[] {
  return [
    ...(hasGlass()
      ? [
          {
            title: tr('Glass'),
            row: () => (
              <SlideRow
                icon="drop"
                title={tr('Glass')}
                slide={{
                  value: Math.round(skinGlass() * 100),
                  min: SKIN_GLASS_MIN * 100,
                  max: 100,
                  step: 1,
                  suffix: '%',
                  onChange: v => useSkinGlass(v / 100),
                  onPreview: v => useSkinGlass(v / 100, true),
                }}
              />
            ),
          },
        ]
      : []),
    ...(hasBackground()
      ? [
          {
            title: tr('Skin background'),
            row: () => (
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
            ),
          },
        ]
      : []),
  ];
}

/** The tools for making a skin. A phone, a tablet or a TV has no folder to
 * open or editor to write one in. */
function makingEntries(): Entry[] {
  const desktop = platform.os !== 'android' && platform.os !== 'ios';
  return [
    headerEntry(tr('Make your own')),
    ...(desktop
      ? [
          {
            title: tr('New skin'),
            row: () => (
              <SettingRow
                icon="plus"
                title={tr('New skin')}
                subtitle={tr(
                  'Copies the commented template into your skins folder and opens it',
                )}
                onPress={newSkin}
              />
            ),
          },
          {
            title: tr('Open skins folder'),
            row: () => (
              <SettingRow
                icon="folderOpen"
                title={tr('Open skins folder')}
                subtitle={Skins.folder()}
                onPress={() => Skins.reveal(null)}
              />
            ),
          },
        ]
      : [
          {
            title: tr('Add a skin from a file'),
            row: () => (
              <SettingRow
                icon="plus"
                title={tr('Add a skin from a file')}
                subtitle={tr("A skin.jsonc, or a zip of a skin's folder")}
                onPress={() => void addSkin()}
              />
            ),
          },
        ]),
    {
      title: tr('Reload skins'),
      row: () => (
        <SettingRow
          icon="arrowClockwise"
          title={tr('Reload skins')}
          subtitle={tr(
            'Saved changes show by themselves; this is for folders that cannot be watched',
          )}
          onPress={reloadSkins}
        />
      ),
    },
    {
      title: tr('How to make a skin'),
      row: () => (
        <SettingRow
          icon="question"
          title={tr('How to make a skin')}
          subtitle={tr('The guide, the format and the pitfalls to avoid')}
          onPress={() => void openUrl(GUIDE)}
        />
      ),
    },
  ];
}

/** The theme mode, what the skin in use and the window let change, the
 * built-in skins, the user's own, and the tools for making one. The user's
 * skins are looked at for saved changes while it is open. */
export function SkinsPage() {
  skinsPageOpen.set(true);
  cleanup(() => skinsPageOpen.set(false));
  const skins = computed(allSkins);
  const problems = computed(() => {
    skinRevision();
    return Skins.problems();
  });
  /** The colour scheme in use, none once an accent was chosen over it. */
  const schemeName = () =>
    accent().on
      ? undefined
      : skins().find(s => s.scheme && s.id === skin())?.name;
  const grid = (id: string, shown: (s: SkinName) => boolean): Entry => ({
    title: '',
    id,
    kind: 'wide',
    row: () => (
      <Grid
        skins={[
          ...(id === 'schemes' ? [legacyCard()] : []),
          ...skins().filter(shown),
        ]}
      />
    ),
  });
  const entries = (): Entry[] => [
    ...themeModeEntries(),
    ...ownEntries(),
    ...glassEntries(),
    headerEntry(tr('Color schemes')),
    grid('schemes', s => s.scheme),
    {title: '', id: 'presets', kind: 'wide', row: () => <PresetCards />},
    {
      title: tr('Custom color'),
      row: () => (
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
          onPress={() =>
            navigate({name: 'settings', category: 'style', sub: 'color'})
          }
        >
          <Swatch rgb={accentSeed()} label={accentLabel()} size={24} />
        </SettingRow>
      ),
    },
    tipEntry(() =>
      tr(
        "These follow light and dark mode and keep Lumtub's own shapes; the colors change, and the title bar and menu bar take the same colors.",
      ),
    ),
    headerEntry(tr('Built-in skins')),
    grid('built-in', s => !s.scheme && !s.own),
    tipEntry(() =>
      tr(
        'A skin changes the colors, shapes, window frame and decorations. Warm light and Low resource mode still work: warm light tints skins too, and Low resource mode leaves out their decorations.',
      ),
    ),
    ...(skins().some(s => s.own)
      ? [headerEntry(tr('Your skins')), grid('own', s => s.own)]
      : []),
    ...makingEntries(),
    ...(problems().length > 0
      ? [
          headerEntry(tr('Problems found')),
          ...problems().map(problem => ({
            title: problem.name,
            id: `${problem.name} ${problem.text}`,
            row: () => (
              <PlainRow
                faint
                selectable
                leading={<Icon name="warning" size={24} tone="destructive" />}
                title={problem.name}
                subtitle={problem.text}
              />
            ),
          })),
        ]
      : []),
  ];
  return (
    <View style={{flex: 1}}>
      <PageBar title={tr('Skins')} />
      <RowsPane>
        <Scroll
          smoothWheel={smoothWheel()}
          style={{flex: 1}}
          contentStyle={{paddingTop: space.md, paddingBottom: space.xxl}}
        >
          <Rows own="sub" start entries={entries()} />
        </Scroll>
      </RowsPane>
    </View>
  );
}
