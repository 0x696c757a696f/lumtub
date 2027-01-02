import {computed, resource, Scroll, signal, Text, View, windowSize} from 'nsh';
import {
  Languages,
  type Playable,
  type Subtitle,
  Subtitles,
} from 'lumtub-native';
import {language, systemLanguage, tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {
  secondLanguage,
  subtitleLanguage,
  subtitleOriginal,
} from '../app/preferences';
import {
  smoothWheel,
  Button,
  Chips,
  Icon,
  type IconName,
  Pressable,
  SearchField,
  space,
  Spinner,
  type,
} from '../ui';
import {PlayerPanel} from './panel-parts';
import type {AudioTrack} from './player-panel';
import {SpeechOffer} from './speech-offer';
import {subtitleFaceEntries, subtitleStyleEntries} from './settings';
import {SubtitlePreview} from './subtitle-style';
import {grown, isPhone} from '../app/form';
import {tv, TV} from '../app/tv';
import {felt} from '../app/haptics';

/** [named] with the channel's own name for an uploaded track, after the
 * language in YouTube's ("English - CC1" gives "CC1"). */
export function withTrack(s: Subtitle, named: string): string {
  const at = s.name.indexOf(' - ');
  const track = at < 0 ? '' : s.name.slice(at + 3).trim();
  return s.kind === 'uploaded' && track && named !== s.name
    ? tr('{0} ({1})', named, track)
    : named;
}

/** The names of [subtitles] in the interface language (the core's CLDR
 * names, YouTube's own name where it has none), with their kind unless
 * [bare]. */
export function subtitleNames(subtitles: () => Subtitle[]) {
  const names = resource(
    () =>
      `${language()} ${subtitles()
        .map(s => s.language)
        .join(',')}`,
    async () =>
      Languages.names(
        language(),
        subtitles().map(s => s.language),
      ),
  );
  return (s: Subtitle, i: number, bare = false) => {
    const name = names()?.[i] || s.name || s.language;
    if (bare) return name;
    if (s.kind === 'automatic') return tr('{0} (auto-generated)', name);
    if (s.kind === 'translated') return tr('{0} (auto-translated)', name);
    if (s.kind === 'speech') return tr('{0} (speech recognition)', name);
    return withTrack(s, name);
  };
}

/** More subtitles than this get a search box (`offered.length > 6`). */
const SEARCH_FROM = 6;

type Side = 'first' | 'second';
const SIDES: Side[] = ['first', 'second'];
/** The panel's width, and from which both subtitles are chosen side by
 * side; a narrow window leaves the panel [BESIDE] points less. */
const PANEL_WIDTH = 580;
const TWO_LISTS = 460;
const BESIDE = 160;
/** A panel lower than this is short (`_shortPanel`). */
const SHORT = 340;

const sideName = (which: Side) =>
  which === 'first' ? tr('First subtitle') : tr('Second subtitle (above)');

/** The subtitle panel over the player (lib/ui/subtitle_panel.dart
 * `showSubtitlePanel`): the first subtitle and the one shown above it
 * (双语字幕), chosen from the video's own, YouTube's captions and its
 * translation into any language. A choice applies at once and the panel
 * stays open; a track chosen for the other side is swapped over. */
export function SubtitlePanel(props: {
  subtitles: Subtitle[];
  /** The video they belong to (`Playable.source`). */
  source: number;
  first: number;
  second: number;
  /** The places asked for that are still loading; -1 for none. */
  loading?: {first: number; second: number};
  /** A choice; one [swapped] with the other side is for this video only. */
  onFirst: (index: number, swapped: boolean) => void;
  onSecond: (index: number, swapped: boolean) => void;
  onList: () => void;
  onStyle: () => void;
  onClose: () => void;
  /** The subtitles the file itself holds, listed as loaded. */
  fileTracks?: AudioTrack[];
  onFileTrack?: (id: number) => void;
  /** Offered in place of the list for a video without subtitles. */
  offer?: {id: string; playable: Playable; onDone: (index: number) => void};
}) {
  const label = subtitleNames(() => props.subtitles);
  const query = signal('');
  const side = signal<Side>('first');
  const allLanguages = signal(false);
  const searching = () => query().trim() !== '';
  const matches = (text: string) =>
    !searching() || text.toLowerCase().includes(query().trim().toLowerCase());
  const languages = () => props.subtitles.map(s => s.language);
  const kinds = () => props.subtitles.map(s => s.kind);
  const chosen = (which: Side) =>
    which === 'first' ? props.first : props.second;
  const across = (which: Side): Side =>
    which === 'first' ? 'second' : 'first';
  const set = (which: Side, index: number, swapped: boolean) =>
    which === 'first'
      ? props.onFirst(index, swapped)
      : props.onSecond(index, swapped);
  const choose = (which: Side, index: number) => {
    const mine = chosen(which);
    if (index === mine) return;
    // The same track on both sides is only ever shown on one.
    const swapped = index >= 0 && index === chosen(across(which));
    if (swapped) set(across(which), mine, true);
    set(which, index, swapped);
  };
  /** Both lists side by side where they have the room, else one with tabs
   * (`singleColumn`). */
  const twoLists = () =>
    !isPhone() &&
    !short() &&
    Math.min(PANEL_WIDTH, windowSize().width - BESIDE) >= grown(TWO_LISTS);

  const original = computed(() =>
    Subtitles.second(languages(), kinds(), -1, 'original'),
  );
  /** The rows listed first: the video's own language, then the languages
   * set for the interface, the two subtitles and the system, each once. A
   * translation says who makes it. */
  const near = computed(() => {
    const rows: {index: number; text: string; icon: IconName}[] = [];
    const add = (index: number, text: string, icon: IconName) => {
      if (index >= 0 && !rows.some(r => r.index === index))
        rows.push({index, text, icon});
    };
    const spoken = original();
    if (spoken >= 0)
      add(
        spoken,
        tr('Original: {0}', label(props.subtitles[spoken], spoken)),
        'userSound',
      );
    const pick = (want: string) =>
      Subtitles.pick(
        languages(),
        kinds(),
        want === 'interface' ? language() : want,
      );
    const named = (title: string, want: string) => {
      const index = want === '' || want === 'original' ? -1 : pick(want);
      if (index < 0 || index === spoken) return;
      const subtitle = props.subtitles[index];
      if (subtitle.kind !== 'translated') {
        add(index, tr('{0}: {1}', title, label(subtitle, index)), 'subtitles');
        return;
      }
      const name = label(subtitle, index, true);
      const by = Subtitles.translator(props.source, index);
      add(
        index,
        by
          ? tr('{0}: {1} ({2})', title, name, tr(by))
          : tr('{0}: {1} (YouTube translation)', title, name),
        'translate',
      );
    };
    named(tr('Interface language'), 'interface');
    if (!subtitleOriginal())
      named(tr('First subtitle language'), subtitleLanguage());
    named(tr('Second subtitle language'), secondLanguage());
    named(
      tr('System language'),
      pick(systemLanguage) < 0 ? 'en' : systemLanguage,
    );
    return rows;
  });
  const listed = (index: number) =>
    index === original() || near().some(r => r.index === index);
  /** The rows of one kind, in a group of the list. */
  const group = (kind: string) =>
    props.subtitles
      .map((s, index) => ({index, s}))
      .filter(
        ({index, s}) =>
          s.kind === kind &&
          (searching() || !listed(index)) &&
          matches(`${label(s, index, true)} ${s.language}`),
      );
  const groups = () =>
    [
      {title: tr('From the video'), rows: group('uploaded')},
      {title: tr('Auto-generated'), rows: group('automatic')},
      {title: tr('Speech recognition'), rows: group('speech')},
    ].filter(g => g.rows.length > 0);
  const translated = () => group('translated');
  const translatedHeading = () => {
    const by = Subtitles.translator(props.source, translated()[0].index);
    return by
      ? tr('{0}: {1}', tr('Auto-translated'), tr(by))
      : tr('YouTube auto-translate');
  };
  const loaded = () =>
    (props.fileTracks ?? []).filter(t => matches(`${t.title} ${t.language}`));
  const nothing = () =>
    searching() &&
    loaded().length === 0 &&
    groups().length === 0 &&
    translated().length === 0;

  const row = (which: Side, index: number, text: string, icon?: IconName) => {
    const selected = () => index === chosen(which);
    /** "Off" (-1) is never on its way. */
    const loading = () => index >= 0 && props.loading?.[which] === index;
    const swap = () => index >= 0 && index === chosen(across(which));
    return (
      <Pressable
        look="row"
        selected={selected()}
        accessibilityLabel={
          swap()
            ? `${text} (${sideName(which)} ↔ ${sideName(across(which))})`
            : text
        }
        onPress={felt(() => choose(which, index))}
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.sm,
          minHeight: tv() ? TV.focusMin : 38,
          marginHorizontal: space.sm,
          marginVertical: 2,
          paddingHorizontal: space.md,
          paddingVertical: space.sm,
        }}
      >
        <If when={icon}>
          {name => (
            <Icon
              name={name()}
              size={tv() ? 20 : 16}
              tone={selected() ? 'primary' : 'muted-foreground'}
            />
          )}
        </If>
        <Text
          class={
            swap() && !selected()
              ? 'text-muted-foreground'
              : 'text-popover-foreground'
          }
          style={{
            flex: 1,
            fontSize: tv() ? type.title : type.body,
            fontWeight: selected() ? '600' : '400',
            numberOfLines: 2,
          }}
        >
          {text}
        </Text>
        <If when={selected() && loading()}>
          <Spinner label={tr('Loading…')} />
        </If>
        <If when={selected() && !loading()}>
          <Icon name="check" size={18} tone="primary" />
        </If>
        <If when={!selected() && swap()}>
          <Icon name="arrowsLeftRight" size={15} tone="muted-foreground" />
        </If>
      </Pressable>
    );
  };
  const heading = (text: string) => (
    <Text
      role="header"
      class="text-muted-foreground"
      style={{
        fontSize: type.caption,
        fontWeight: '500',
        paddingHorizontal: space.lg,
        paddingTop: space.md,
        paddingBottom: space.xs,
      }}
    >
      {text}
    </Text>
  );
  /** Too little height for the search box and tabs to stay above the list:
   * a phone held sideways, or with the keyboard up (`_shortPanel`). */
  const short = signal(false);
  const search = () => (
    <If when={props.subtitles.length > SEARCH_FROM}>
      <View style={{paddingHorizontal: space.md, paddingBottom: space.sm}}>
        <SearchField
          value={query()}
          placeholder={tr('Search language, e.g. Chinese, ja')}
          onChange={query.set}
        />
      </View>
    </If>
  );
  const tabs = () => (
    <View style={{paddingHorizontal: space.md, paddingBottom: space.sm}}>
      <Chips
        items={SIDES}
        label={sideName}
        selected={which => which === side()}
        onPick={side.set}
      />
    </View>
  );
  /** The list of one subtitle, under its name where both show. */
  const column = (which: Side, named: boolean) => (
    <View style={{flex: 1}}>
      <If when={named}>
        <Text
          role="header"
          class="text-popover-foreground"
          style={{
            fontSize: type.body,
            fontWeight: '700',
            paddingHorizontal: space.lg,
            paddingTop: space.xs,
            paddingBottom: space.sm,
          }}
        >
          {sideName(which)}
        </Text>
      </If>
      <Scroll
        smoothWheel={smoothWheel()}
        style={{flex: 1}}
        contentStyle={{paddingBottom: space.md}}
      >
        <If when={short() && !twoLists()}>
          {search()}
          {tabs()}
        </If>
        {row(which, -1, tr('Off'), 'prohibit')}
        <If when={!searching()}>
          <Each of={near()}>
            {r => row(which, r().index, r().text, r().icon)}
          </Each>
        </If>
        <If when={which === 'first' && loaded().length > 0}>
          {heading(tr('Loaded'))}
          <Each of={loaded()}>
            {t => (
              <Pressable
                look="row"
                selected={t().selected}
                onPress={felt(() => props.onFileTrack?.(t().id))}
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.sm,
                  minHeight: tv() ? TV.focusMin : 38,
                  marginHorizontal: space.sm,
                  marginVertical: 2,
                  paddingHorizontal: space.md,
                  paddingVertical: space.sm,
                }}
              >
                <Text
                  class="text-popover-foreground"
                  style={{
                    flex: 1,
                    fontSize: tv() ? type.title : type.body,
                    fontWeight: t().selected ? '600' : '400',
                    numberOfLines: 2,
                  }}
                >
                  {t().title || t().language || String(t().id)}
                </Text>
                <If when={t().selected}>
                  <Icon name="check" size={18} tone="primary" />
                </If>
              </Pressable>
            )}
          </Each>
        </If>
        <Each of={groups()}>
          {g => (
            <>
              {heading(g().title)}
              <Each of={g().rows}>
                {r => row(which, r().index, label(r().s, r().index, true))}
              </Each>
            </>
          )}
        </Each>
        <If when={translated().length > 0}>
          <If
            when={searching() || allLanguages()}
            else={
              <View
                style={{
                  alignItems: 'flex-start',
                  paddingHorizontal: space.lg,
                  paddingVertical: space.xs,
                }}
              >
                <Button
                  label={tr('More languages ({0})', translated().length)}
                  icon="caretDown"
                  variant="secondary"
                  onPress={felt(() => allLanguages.set(true))}
                />
              </View>
            }
          >
            {heading(translatedHeading())}
            <Each of={translated()}>
              {r => row(which, r().index, label(r().s, r().index, true))}
            </Each>
          </If>
        </If>
        <If when={nothing()}>
          <Text
            class="text-muted-foreground"
            style={{
              fontSize: type.body,
              textAlign: 'center',
              padding: space.xl,
            }}
          >
            {tr('No matching languages')}
          </Text>
        </If>
      </Scroll>
    </View>
  );

  return (
    <PlayerPanel
      title={tr('Subtitles')}
      width={tv() ? 680 : PANEL_WIDTH}
      actions={[
        {
          icon: 'textAlignLeft',
          label: tr('Subtitle list'),
          onPress: props.onList,
        },
        {
          icon: 'slidersHorizontal',
          label: tr('Subtitle settings'),
          onPress: props.onStyle,
        },
      ]}
      onClose={props.onClose}
    >
      <If
        when={props.offer}
        else={
          <View
            style={{flex: 1}}
            onLayout={e =>
              short.set(
                e.bounds.size.height < Math.min(grown(SHORT), SHORT * 1.5),
              )
            }
          >
            <If when={!short() || twoLists()}>{search()}</If>
            <If
              when={twoLists()}
              else={
                <>
                  <If when={!short()}>{tabs()}</If>
                  <Each of={[side()]} key={which => which}>
                    {which => column(which(), false)}
                  </Each>
                </>
              }
            >
              <View style={{flex: 1, flexDirection: 'row'}}>
                {column('first', true)}
                <View class="bg-border" style={{width: 1}} />
                {column('second', true)}
              </View>
            </If>
          </View>
        }
      >
        {offer => (
          <SpeechOffer
            id={offer().id}
            playable={offer().playable}
            onDone={offer().onDone}
            onSetUp={() => (
              props.onClose(),
              navigate({
                name: 'settings',
                category: 'privacy',
                sub: 'translation',
              })
            )}
          />
        )}
      </If>
    </PlayerPanel>
  );
}

/** The subtitle style over the player (lib/ui/subtitle_style_panel.dart
 * `showSubtitleStylePanel`): the rows of Settings' subtitle style, which
 * apply to the playing video at once, so each change shows as it is made. */
export function SubtitleStylePanel(props: {
  onAll: () => void;
  onClose: () => void;
}) {
  const side = signal<Side>('first');
  return (
    <PlayerPanel
      title={tr('Subtitle style')}
      width={tv() ? 480 : 420}
      actions={[
        {
          icon: 'slidersHorizontal',
          label: tr('All subtitle settings'),
          onPress: props.onAll,
        },
      ]}
      onClose={props.onClose}
    >
      <Scroll smoothWheel={smoothWheel()} style={{flex: 1}}>
        <View
          style={{
            paddingHorizontal: space.md,
            paddingBottom: space.lg,
            gap: space.xs,
          }}
        >
          <If when={!tv()}>
            <SubtitlePreview />
          </If>
          <Chips
            items={SIDES}
            label={which =>
              which === 'first' ? tr('First subtitle') : tr('Second subtitle')
            }
            selected={which => which === side()}
            onPick={side.set}
          />
          <Each of={[side()]} key={which => which}>
            {which => (
              <Each of={subtitleFaceEntries(which() === 'second', true)}>
                {e => e().row()}
              </Each>
            )}
          </Each>
          <Each of={subtitleStyleEntries(true)}>{e => e().row()}</Each>
        </View>
      </Scroll>
    </PlayerPanel>
  );
}
