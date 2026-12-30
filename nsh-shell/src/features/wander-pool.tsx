// Pool and rules (lib/ui/wander/wander_collections_page.dart `_PoolPage`):
// what the pool holds and the exact chance of each group at the next pick,
// all worked out on this device.
import {type JSX, resource, Text, View} from 'nsh';
import {
  Languages,
  Wander,
  type WanderCollections,
  type WanderPool,
} from 'lumtub-native';
import {grown} from '../app/form';
import {language, tr, trMessage} from '../app/l10n';
import type {WanderChoices} from '../app/nav';
import {say} from '../app/say';
import {Meter, space, Spinner, type} from '../ui';
import {Card, today, topicLabel} from './wander-cards';
import {Heading, Small, WanderPage} from './wander-page';
import {modeLabel, modeText} from './wander-rule';

/** The least width of a figure's card, and the most side by side. */
const FIGURE = {least: 168, most: 4};
/** The narrowest cards with a fact's name and a group's bar in one line. */
const FACTS_WIDE = 480;
const SHARES_WIDE = 520;
/** The widths of a fact's name, a group's name and its numbers there. */
const COLUMN = {fact: 200, group: 176, numbers: 136};

type Group = WanderPool['groups'][number];

/** The titles of the groups listed, by dimension. */
const GROUP_TITLES: Record<string, string> = {
  languages: 'Language',
  topics: 'Topic',
  regions: 'Region',
  decades: 'Decade',
  sources: 'Collection',
  heats: 'Popularity',
};

/** What a kind by its views is called (`wanderHeatLabel`). */
const HEATS: Record<string, string> = {
  hot: 'Popular of all time',
  cold: 'Little known',
};

/** What the groups of [group]'s dimension are called, by key. */
function namesOf(
  group: Group,
  collections: WanderCollections,
): (key: string) => string {
  switch (group.kind) {
    case 'languages': {
      const keys = group.shares.map(s => s.key);
      const names = Languages.names(language(), keys);
      const known = new Map(keys.map((key, i) => [key, names[i]]));
      return key => (key === 'und' ? tr('Not known') : known.get(key) || key);
    }
    case 'topics':
      return topicLabel;
    case 'regions':
      return key => (key === 'ZZ' ? tr('Not known') : key);
    case 'decades':
      return key => (key === 'unknown' ? tr('Not known') : key);
    case 'sources': {
      const all = [...collections.builtIn, ...collections.sources];
      const titles = new Map(all.map(c => [c.id, c.title]));
      titles.set('found', tr('YouTube'));
      return key => titles.get(key) ?? key;
    }
    default:
      return key => tr(HEATS[key] ?? 'Everything else');
  }
}

/** The figures of the pool, as many side by side as fit (`_FigureGrid`). */
function Figures(props: {pool: WanderPool; width: number}) {
  const figures = (): [number, string][] => [
    [props.pool.videos, tr('Videos')],
    [props.pool.languages, tr('Languages')],
    [props.pool.channels, tr('Channels')],
    [props.pool.collections, tr('Collections')],
  ];
  const across = () =>
    Math.min(
      FIGURE.most,
      Math.max(1, Math.floor(props.width / grown(FIGURE.least))),
    );
  const each = () => (props.width - space.md * (across() - 1)) / across();
  return (
    <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}>
      <Each of={figures()}>
        {figure => (
          <Card style={{width: each(), padding: space.lg, gap: space.xs}}>
            <Text
              class="text-foreground"
              style={{
                fontSize: type.heading,
                lineHeight: 32,
                fontWeight: '700',
                fontVariant: ['tabular-nums'],
              }}
            >
              {String(figure()[0])}
            </Text>
            <Small text={figure()[1]} />
          </Card>
        )}
      </Each>
    </View>
  );
}

/** How Wander picks, in a few facts (`_FactsCard`). */
function Facts(props: {mode: string; width: number}) {
  const facts = (): [string, string][] => [
    [tr('Behaviour profile'), tr('None')],
    [tr('Paid placement'), tr('None')],
    [
      tr('Where picks are made'),
      tr('On this device, with the system’s secure random numbers'),
    ],
    [tr('Rule in use'), `${modeLabel(props.mode)}: ${modeText(props.mode)}`],
  ];
  const wide = () => props.width - 2 * space.lg >= grown(FACTS_WIDE);
  const line = {fontSize: type.body, lineHeight: 20};
  return (
    <Card style={{padding: space.lg}}>
      <Each of={facts()}>
        {(fact, i) => (
          <View
            class={i() > 0 ? 'border-t border-border' : ''}
            style={{
              flexDirection: wide() ? 'row' : 'column',
              columnGap: space.lg,
              rowGap: space.xs,
              paddingTop: i() > 0 ? space.sm : 0,
              marginTop: i() > 0 ? space.sm : 0,
            }}
          >
            <Text
              class="text-foreground"
              style={{
                ...line,
                width: wide() ? COLUMN.fact : undefined,
                fontWeight: '600',
              }}
            >
              {fact()[0]}
            </Text>
            <Text
              class="text-muted-foreground"
              style={{...line, flex: wide() ? 1 : undefined}}
            >
              {fact()[1]}
            </Text>
          </View>
        )}
      </Each>
    </Card>
  );
}

/** The chance of each group of a dimension, the likeliest first
 * (`_SharesCard`). */
function Shares(props: {
  group: Group;
  collections: WanderCollections;
  width: number;
  /** The room over it. */
  top: number;
}) {
  const wide = () => props.width - 2 * space.lg >= grown(SHARES_WIDE);
  const name = (text: string, style: {width?: number; flex?: number}) => (
    <Text
      class="text-foreground"
      style={{...style, fontSize: type.body, lineHeight: 20, numberOfLines: 1}}
    >
      {text}
    </Text>
  );
  const numbers = (text: string, width?: number) => (
    <Text
      class="text-muted-foreground"
      style={{
        width,
        fontSize: type.caption,
        lineHeight: 16,
        textAlign: 'right',
        fontVariant: ['tabular-nums'],
      }}
    >
      {text}
    </Text>
  );
  const row = (label: string, chance: number, stat: string): JSX.Element =>
    wide() ? (
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.md,
          paddingVertical: space.xs,
        }}
      >
        {name(label, {width: COLUMN.group})}
        <View style={{flex: 1}}>
          <Meter value={chance} label={label} />
        </View>
        {numbers(stat, COLUMN.numbers)}
      </View>
    ) : (
      <View style={{gap: space.xs, paddingBottom: space.md}}>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          {name(label, {flex: 1})}
          {numbers(stat)}
        </View>
        <Meter value={chance} label={label} />
      </View>
    );
  const rows = () => {
    const called = namesOf(props.group, props.collections);
    return props.group.shares.map(share => ({
      label: called(share.key),
      chance: share.chance,
      stat: tr(
        '{0}% · {1} videos',
        (share.chance * 100).toFixed(1),
        share.count,
      ),
    }));
  };
  return (
    <Card style={{marginTop: props.top, padding: space.lg}}>
      <Text
        role="header"
        class="text-foreground"
        style={{
          fontSize: type.body,
          lineHeight: 20,
          fontWeight: '700',
          paddingBottom: space.md,
        }}
      >
        {tr(GROUP_TITLES[props.group.kind] ?? props.group.kind)}
      </Text>
      <Each of={rows()}>
        {share => row(share().label, share().chance, share().stat)}
      </Each>
    </Card>
  );
}

/** The page: the figures, the facts and the chances under [choices]. */
export function PoolPage(props: {choices: WanderChoices}) {
  const data = resource(
    () => 'pool',
    async () => {
      const {way, topic, language, source} = props.choices;
      try {
        const [pool, collections] = await Promise.all([
          Wander.pool(way, topic, language, source, today()),
          Wander.collections(),
        ]);
        return {pool, collections};
      } catch (error) {
        say(trMessage(error));
        return undefined;
      }
    },
  );
  return (
    <WanderPage title={tr('Pool and rules')}>
      {width => (
        <If
          when={data()}
          else={
            <View style={{alignItems: 'center', paddingTop: space.xxl}}>
              <Spinner />
            </View>
          }
        >
          {now => (
            <>
              <Figures pool={now().pool} width={width()} />
              <View style={{paddingTop: space.xl}}>
                <Facts mode={now().collections.mode} width={width()} />
              </View>
              <Heading
                title={tr('Chance that the next video is in each group')}
                subtitle={tr(
                  'Worked out exactly from the rule and the pool as filtered now.',
                )}
              />
              <Each
                of={now().pool.groups.filter(g => g.shares.length > 0)}
                key={group => group.kind}
              >
                {(group, i) => (
                  <Shares
                    top={i() > 0 ? space.lg : space.xs}
                    group={group()}
                    collections={now().collections}
                    width={width()}
                  />
                )}
              </Each>
            </>
          )}
        </If>
      )}
    </WanderPage>
  );
}
