import {type JSX, signal, Text, View} from 'nsh';
import {
  LevelPicks,
  LevelTest,
  LevelVideos,
  type VideoSummary,
} from 'lumtub-native';
import {language as interfaceLanguage, tr} from '../app/l10n';
import {downloadPack, learningState} from '../app/learning';
import {showLocked} from '../app/learning-buy';
import {
  keep,
  kept,
  levelIn,
  levelName,
  studyLanguage,
} from '../app/learning-study';
import {
  bandHint,
  bandName,
  blockOf,
  EXPLAINED,
  explainedIn,
  findVideos,
  type Kind,
  KINDS,
  picks,
  reasons,
  refreshPicks,
} from '../app/level-videos';
import {navigate} from '../app/nav';
import {learningMode, useSwitch} from '../app/preferences';
import {
  Button,
  Chips,
  Choice,
  Icon,
  type IconName,
  Notice,
  PageBar,
  Panel,
  space,
  type,
  VideoGrid,
  ProgressBar,
} from '../ui';
import {PagedList} from './feed';
import {packName} from './learning-settings';
import {felt} from '../app/haptics';

/** How many videos one page of the list holds. */
const PAGE = 20;

/** An inline message with what to do about it (`_ResponsiveNoticeBanner`). */
function Banner(props: {
  icon: IconName;
  message: string;
  action: {label: string; icon?: IconName; onPress: () => void};
}) {
  return (
    <Panel>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: space.md,
        }}
      >
        <Icon name={props.icon} size={20} tone="muted-foreground" />
        <Text
          class="text-foreground"
          style={{flex: 1, minWidth: 240, fontSize: type.body}}
        >
          {props.message}
        </Text>
        <Button
          label={props.action.label}
          icon={props.action.icon}
          variant="secondary"
          onPress={props.action.onPress}
        />
      </View>
    </Panel>
  );
}

/** Videos by level (lib/ui/learning/level_videos_page.dart): videos of the
 * learning language of three kinds: graded listening, native videos by how
 * much of them the learner would understand, and lessons in a language they
 * read. */
export function LevelVideosPage(props: {
  onOpen: (video: VideoSummary) => void;
}) {
  const chinese = () => interfaceLanguage().startsWith('zh');
  const language = () => kept().language ?? studyLanguage(chinese());
  const kind = signal<Kind>(
    LevelPicks.tierOf(language(), levelIn(language())) === 0 ||
      blockOf(language()) !== ''
      ? 'graded'
      : 'native',
  );
  const band = signal(1);
  /** How many times the learner asked to keep looking past the budget. */
  const rounds = signal(1);
  const found = signal<Awaited<ReturnType<typeof findVideos>> | undefined>(
    undefined,
  );
  const loading = signal(false);
  const block = () => blockOf(language());
  const measured = () => kind() !== 'lessons' && block() === '';
  const free = () =>
    kind() === 'native' && measured() && !learningState().unlocked;
  const usedUp = () => free() && picks().freeLeft <= 0;
  const check = () => found()?.check;
  const refused = () => check()?.refused ?? false;
  const stopped = () =>
    kind() === 'native' &&
    !loading() &&
    (check()?.budgetSpent || refused()) &&
    !usedUp();
  const beginner = () =>
    LevelPicks.tierOf(language(), levelIn(language())) === 0;
  const key = () =>
    [
      language(),
      kind(),
      band(),
      explainedIn(),
      levelIn(language()),
      block(),
      rounds(),
    ].join('|');

  const load = async (limit: number) => {
    loading.set(true);
    try {
      const page = await findVideos(
        language(),
        kind(),
        band(),
        rounds(),
        limit,
      );
      found.set(page);
      return {
        videos: page.videos.map(v => v.video),
        continuation: page.more ? 'more' : null,
      };
    } finally {
      loading.set(false);
    }
  };
  /** Changes what is asked for, from the start. */
  const set = (change: () => void) => {
    change();
    rounds.set(1);
    found.set(undefined);
  };
  const keepLooking = () => rounds.set(rounds() + 1);
  const kindName = (k: Kind) =>
    tr(
      {graded: 'Graded listening', native: 'Native videos', lessons: 'Lessons'}[
        k
      ],
    );
  const describe = () =>
    ({
      graded: tr(
        'Made for learners: spoken in {0}, slowly, with pictures and gestures. Good from the first day.',
        packName(language()),
      ),
      native: tr(
        'What speakers of {0} watch themselves, by how much of it you would understand.',
        packName(language()),
      ),
      lessons: tr(
        'Videos that teach {0} in a language you read, those for your level first.',
        packName(language()),
      ),
    })[kind()];

  const header = (): JSX.Element => (
    <View
      style={{gap: space.md, paddingTop: space.sm, paddingBottom: space.lg}}
    >
      <Panel>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            gap: space.sm,
          }}
        >
          <Choice
            label={tr('Learning language')}
            items={LevelTest.languages().map(l => ({
              value: l,
              title: tr('Learning {0}', packName(l)),
            }))}
            value={language()}
            onChange={l => set(() => keep({language: l}))}
          />
          <Button
            label={
              levelName(language())
                ? tr('Level: {0}', levelName(language()))
                : tr('Find your level')
            }
            icon="chartBar"
            variant="secondary"
            size="sm"
            onPress={() => navigate({name: 'levelTest', language: language()})}
          />
          <If when={kind() === 'lessons'}>
            <Choice
              label={tr('Explanation language')}
              items={EXPLAINED.map(l => ({
                value: l,
                title: tr('Explained in {0}', packName(l)),
              }))}
              value={explainedIn()}
              onChange={l =>
                set(() => (LevelVideos.choose(null, l), refreshPicks()))
              }
            />
          </If>
        </View>
        <Chips
          items={[...KINDS]}
          label={kindName}
          selected={k => kind() === k}
          onPick={k => set(() => kind.set(k))}
        />
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {describe()}
        </Text>
        <If when={kind() === 'native'}>
          <Chips
            items={[1, 0, 2, 3, 4]}
            label={bandName}
            selected={b => band() === b}
            onPick={b => set(() => band.set(b))}
          />
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {bandHint(band())}
          </Text>
        </If>
        <If when={kind() !== 'lessons' && (check()?.asked ?? 0) > 0}>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr(
              'Checked {0} videos in {1}, read the subtitles of {2}',
              check()?.asked ?? 0,
              packName(language()),
              check()?.measured ?? 0,
            )}
          </Text>
        </If>
      </Panel>
      <If when={kind() !== 'lessons' && measured() && levelIn(language()) < 0}>
        <Banner
          icon="info"
          message={tr(
            'Without your level, only the words in your vocabulary book count as known, and most videos look too hard. The test takes 2 minutes.',
          )}
          action={{
            label: tr('Take the test'),
            onPress: () => navigate({name: 'levelTest', language: language()}),
          }}
        />
      </If>
      <If when={kind() === 'graded' && !measured()}>
        <Banner
          icon="info"
          message={
            block() === 'learningOff'
              ? tr(
                  'Turn on the learning features to sort these by how much of each you would understand.',
                )
              : tr(
                  'Download the {0} dictionary to sort these by how much of each you would understand.',
                  packName(language()),
                )
          }
          action={{
            label: block() === 'learningOff' ? tr('Turn on') : tr('Download'),
            onPress: () =>
              block() === 'learningOff'
                ? useSwitch(learningMode, true)
                : void downloadPack(language()),
          }}
        />
      </If>
    </View>
  );

  /** Where a search stopped before the end: at the budget of new videos,
   * with a button to look further, or as YouTube stopped answering. */
  const stoppedBanner = (): JSX.Element => (
    <Banner
      icon={refused() ? 'warningCircle' : 'info'}
      message={
        refused()
          ? tr('YouTube stopped answering for now. Try again in a few minutes.')
          : tr(
              'Checked {0} new videos this time, to keep data use low.',
              picks().budget * rounds(),
            )
      }
      action={{
        label: refused() ? tr('Retry') : tr('Keep looking'),
        icon: refused() ? 'arrowClockwise' : 'magnifyingGlass',
        onPress: keepLooking,
      }}
    />
  );

  /** Under the native videos measured for a learner without the pack: how
   * many new ones today still allows. */
  const freeEnd = (): JSX.Element => (
    <Panel
      title={
        picks().freeLeft > 0
          ? tr(
              'Free: {0} new videos at your level left today',
              picks().freeLeft,
            )
          : tr("Today's free videos at your level are used up")
      }
    >
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr(
          'The learning pack finds all of them, and sorts them again as you learn words. Graded listening and lessons stay free.',
        )}
      </Text>
      <View style={{flexDirection: 'row'}}>
        <Button
          label={tr('Unlock')}
          icon="lockOpen"
          variant="primary"
          onPress={() => showLocked()}
        />
      </View>
    </Panel>
  );

  const toGraded = () => (
    <Button
      label={tr('See graded listening instead')}
      variant="ghost"
      onPress={felt(() => set(() => kind.set('graded')))}
    />
  );
  const empty = (): JSX.Element => (
    <If
      when={!usedUp()}
      else={<View style={{padding: space.xl}}>{freeEnd()}</View>}
    >
      <If
        when={!stopped()}
        else={
          <Notice
            icon="filmReel"
            title={tr('No videos at this level found yet')}
            detail={
              refused()
                ? tr(
                    'YouTube stopped answering for now. Try again in a few minutes.',
                  )
                : tr(
                    'Checked {0} new videos this time, to keep data use low.',
                    picks().budget * rounds(),
                  )
            }
            action={{
              label: refused() ? tr('Retry') : tr('Keep looking'),
              icon: refused() ? 'arrowClockwise' : 'magnifyingGlass',
              onPress: keepLooking,
            }}
          />
        }
      >
        <Notice
          icon={
            kind() === 'lessons'
              ? 'bookOpenText'
              : kind() === 'graded'
                ? 'ear'
                : 'filmReel'
          }
          title={
            kind() === 'lessons'
              ? tr('No lessons found')
              : kind() === 'graded'
                ? tr('No graded listening found yet')
                : tr('No videos at this level found yet')
          }
          detail={
            kind() === 'lessons'
              ? tr('Try explaining in another language.')
              : kind() === 'graded'
                ? tr('Keep looking, or try the lessons.')
                : beginner() && band() < 3
                  ? tr(
                      'Few native videos are spoken simply enough at the start. Graded listening is made for this.',
                    )
                  : tr('Keep looking, or try another level.')
          }
          action={
            found()?.more
              ? {
                  label: tr('Keep looking'),
                  icon: 'magnifyingGlass',
                  onPress: keepLooking,
                }
              : undefined
          }
        />
      </If>
    </If>
  );

  /** What stands in the list's place when native videos cannot be measured. */
  const blocked = (): JSX.Element => {
    const busy = () =>
      ['downloading', 'loading'].includes(
        learningState().packs.find(p => p.language === language())?.state ?? '',
      );
    return (
      <View style={{flex: 1, alignItems: 'center'}}>
        <If
          when={block() === 'dictionary'}
          else={
            <Notice
              icon="graduationCap"
              title={tr('Language learning is off')}
              detail={tr(
                'Turn on the learning features to see how much of each video you would understand. Graded listening and lessons work without them.',
              )}
              action={{
                label: tr('Turn on'),
                onPress: () => useSwitch(learningMode, true),
              }}
            />
          }
        >
          <Notice
            icon="downloadSimple"
            title={tr(
              'Download the {0} dictionary first',
              packName(language()),
            )}
            detail={tr(
              "Lumtub counts the words of each video's subtitles with it, on this device.",
            )}
            action={
              busy()
                ? undefined
                : {
                    label: tr('Download'),
                    icon: 'downloadSimple',
                    onPress: () => void downloadPack(language()),
                  }
            }
          />
        </If>
        <If when={block() === 'dictionary' && busy()}>
          <ProgressBar value={0} indeterminate label={tr('Loading…')} />
        </If>
        {toGraded()}
      </View>
    );
  };

  return (
    <View style={{flex: 1}}>
      <PageBar title={tr('Videos at your level')} />
      <If
        when={kind() === 'native' && block() !== ''}
        else={
          <PagedList
            skeletonRows={2}
            key={key()}
            first={() => load(PAGE)}
            next={page => (found()?.more ? load(PAGE * (page + 1)) : null)}
            items={(page: {videos: VideoSummary[]}) => page.videos}
            empty={empty()}
            header={() => header()}
            list={(videos, onEnd, top, bottom) => (
              <VideoGrid
                videos={videos()}
                onOpen={props.onOpen}
                onEnd={onEnd}
                header={top}
                reasons={reasons(found())}
                footer={
                  <View style={{gap: space.md}}>
                    {bottom}
                    <If when={stopped()}>{stoppedBanner()}</If>
                    <If when={free() && !loading()}>{freeEnd()}</If>
                  </View>
                }
              />
            )}
          />
        }
      >
        <View style={{flex: 1}}>
          {header()}
          {blocked()}
        </View>
      </If>
    </View>
  );
}
