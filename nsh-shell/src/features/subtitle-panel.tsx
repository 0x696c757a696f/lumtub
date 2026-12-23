import {computed, resource, Scroll, signal, Text, View} from 'nsh';
import {
  Languages,
  type Playable,
  type Subtitle,
  Subtitles,
} from 'lumtub-native';
import {language, tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {
  secondLanguage,
  subtitleLanguage,
  subtitleOriginal,
} from '../app/preferences';
import {
  Button,
  Chips,
  Icon,
  type IconName,
  Pressable,
  SearchField,
  space,
  type,
} from '../ui';
import {Heading, Link, PlayerPanel} from './player-panel';
import {SpeechOffer} from './speech-offer';
import {subtitleFaceEntries, subtitleStyleEntries} from './settings';
import {SubtitlePreview} from './subtitle-style';
import {tv} from '../app/tv';
import {felt} from '../app/haptics';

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
    return name;
  };
}

/** More subtitles than this get a search box (`offered.length > 6`). */
const SEARCH_FROM = 6;

/** The subtitle panel over the player (lib/ui/subtitle_panel.dart
 * `showSubtitlePanel`): the first subtitle and the one shown above it
 * (双语字幕), chosen from the video's own, YouTube's captions and its
 * translation into any language. A choice applies at once and the panel
 * stays open; a track chosen for the other side is swapped over. */
export function SubtitlePanel(props: {
  subtitles: Subtitle[];
  first: number;
  second: number;
  onFirst: (index: number) => void;
  onSecond: (index: number) => void;
  onList: () => void;
  onStyle: () => void;
  onClose: () => void;
  /** Offered in place of the list for a video without subtitles. */
  offer?: {id: string; playable: Playable; onDone: (index: number) => void};
}) {
  const label = subtitleNames(() => props.subtitles);
  const query = signal('');
  const side = signal<'first' | 'second'>('first');
  const allLanguages = signal(false);
  const searching = () => query().trim() !== '';
  const matches = (text: string) =>
    !searching() || text.toLowerCase().includes(query().trim().toLowerCase());
  const languages = () => props.subtitles.map(s => s.language);
  const kinds = () => props.subtitles.map(s => s.kind);
  const mine = () => (side() === 'first' ? props.first : props.second);
  const other = () => (side() === 'first' ? props.second : props.first);
  const set = (which: 'first' | 'second', index: number) =>
    which === 'first' ? props.onFirst(index) : props.onSecond(index);
  const choose = (index: number) => {
    if (index === mine()) return;
    // The same track on both sides is only ever shown on one.
    if (index >= 0 && index === other())
      set(side() === 'first' ? 'second' : 'first', mine());
    set(side(), index);
  };

  const original = computed(() =>
    Subtitles.second(languages(), kinds(), -1, 'original'),
  );
  /** The rows listed first: the video's own language, then the languages
   * set for the interface and the two subtitles, each once. */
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
        tr('Original: {0}', label(props.subtitles[spoken], spoken, true)),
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
      if (index >= 0 && index !== spoken)
        add(
          index,
          tr('{0}: {1}', title, label(props.subtitles[index], index, true)),
          props.subtitles[index].kind === 'translated'
            ? 'translate'
            : 'subtitles',
        );
    };
    named(tr('Interface language'), 'interface');
    if (!subtitleOriginal())
      named(tr('First subtitle language'), subtitleLanguage());
    named(tr('Second subtitle language'), secondLanguage());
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
  const nothing = () =>
    searching() && groups().length === 0 && translated().length === 0;

  const row = (index: number, text: string, icon?: IconName) => {
    const selected = () => index === mine();
    const swap = () => index >= 0 && index === other();
    return (
      <Pressable
        look="row"
        selected={selected()}
        accessibilityLabel={text}
        onPress={felt(() => choose(index))}
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.sm,
          minHeight: 38,
          paddingHorizontal: space.md,
          paddingVertical: space.sm,
        }}
      >
        <If when={icon}>
          {name => (
            <Icon
              name={name()}
              size={16}
              tone={selected() ? 'primary' : 'muted-foreground'}
            />
          )}
        </If>
        <Text
          class="text-popover-foreground"
          style={{
            flex: 1,
            fontSize: type.body,
            fontWeight: selected() ? '600' : '400',
            numberOfLines: 2,
          }}
        >
          {text}
        </Text>
        <If when={selected()}>
          <Icon name="check" size={18} tone="primary" />
        </If>
        <If when={!selected() && swap()}>
          <Icon name="arrowsLeftRight" size={15} tone="muted-foreground" />
        </If>
      </Pressable>
    );
  };

  return (
    <PlayerPanel title={tr('Subtitles')} width={420} onClose={props.onClose}>
      <If when={props.offer}>
        {offer => (
          <SpeechOffer
            id={offer().id}
            playable={offer().playable}
            onDone={offer().onDone}
            onSetUp={() => (
              props.onClose(),
              navigate({name: 'settings', category: 'subtitles'})
            )}
          />
        )}
      </If>
      <View
        style={{
          paddingHorizontal: space.md,
          gap: space.sm,
          paddingBottom: space.sm,
        }}
      >
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <Button
            label={tr('Subtitle list')}
            icon="textAlignLeft"
            size="sm"
            variant="secondary"
            onPress={props.onList}
          />
          <Button
            label={tr('Subtitle settings')}
            icon="slidersHorizontal"
            size="sm"
            variant="secondary"
            onPress={props.onStyle}
          />
        </View>
        <If when={props.subtitles.length > SEARCH_FROM}>
          <SearchField
            value={query()}
            placeholder={tr('Search language, e.g. Chinese, ja')}
            onChange={query.set}
          />
        </If>
        <Chips
          items={['first', 'second'] as const}
          label={which =>
            which === 'first'
              ? tr('First subtitle')
              : tr('Second subtitle (above)')
          }
          selected={which => which === side()}
          onPick={side.set}
        />
      </View>
      <Scroll style={{flex: 1}}>
        <View style={{paddingHorizontal: space.xs, paddingBottom: space.lg}}>
          <If when={!searching()}>
            {row(-1, tr('Subtitles off'), 'prohibit')}
            <Each of={near()}>{r => row(r().index, r().text, r().icon)}</Each>
          </If>
          <Each of={groups()}>
            {g => (
              <>
                <Heading text={g().title} />
                <Each of={g().rows}>
                  {r => row(r().index, label(r().s, r().index, true))}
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
                    paddingHorizontal: space.md,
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
              <Heading text={tr('YouTube auto-translate')} />
              <Each of={translated()}>
                {r => row(r().index, label(r().s, r().index, true))}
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
        </View>
      </Scroll>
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
  const side = signal<'first' | 'second'>('first');
  return (
    <PlayerPanel
      title={tr('Subtitle style')}
      width={420}
      onClose={props.onClose}
    >
      <Scroll style={{flex: 1}}>
        <View
          style={{
            paddingHorizontal: space.md,
            paddingBottom: space.lg,
            gap: space.xs,
          }}
        >
          <Link
            icon="slidersHorizontal"
            label={tr('All subtitle settings')}
            onPress={props.onAll}
          />
          <If when={!tv()}>
            <SubtitlePreview />
          </If>
          <Chips
            items={['first', 'second'] as const}
            label={which =>
              which === 'first' ? tr('First subtitle') : tr('Second subtitle')
            }
            selected={which => which === side()}
            onPick={side.set}
          />
          <Each of={[side()]} key={which => which}>
            {which => (
              <Each of={subtitleFaceEntries(which() === 'second')}>
                {e => e().row()}
              </Each>
            )}
          </Each>
          <Each of={subtitleStyleEntries()}>{e => e().row()}</Each>
        </View>
      </Scroll>
    </PlayerPanel>
  );
}
