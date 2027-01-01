import {cleanup, type JSX, signal, Text, View} from 'nsh';
import {
  LevelPicks,
  LevelTest,
  LevelVideos,
  type VideoSummary,
} from 'lumtub-native';
import {language as interfaceLanguage, tr} from '../app/l10n';
import {downloadPack, learningState} from '../app/learning';
import {showLocked} from '../app/learning-buy';
import {keep, kept, levelIn, studyLanguage} from '../app/learning-study';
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
import {exploreRegion} from '../app/explore-filters';
import {navigate} from '../app/nav';
import {notInterested} from '../app/not-interested';
import {EASE_OUT_CUBIC_POINTS, EXPAND} from '../app/motion';
import {learningMode, useSwitch} from '../app/preferences';
import {grown, isPhone} from '../app/form';
import {tv} from '../app/tv';
import {
  Button,
  Chips,
  FittingSegments,
  Choice,
  expanding,
  Icon,
  type IconName,
  Notice,
  PageBar,
  Panel,
  space,
  tint,
  type,
  VideoGrid,
  ProgressBar,
} from '../ui';
import {PagedList} from './feed';
import {ownLevel, packName} from './learning-settings';
import {felt, tick} from '../app/haptics';

/** How many videos one page of the list holds. */
const PAGE = 20;

/** The height of the filters where they are pills: a phone's, a TV's and
 * those of the native videos' levels (`_LearningFilterPill`). */
const PILL = 36;
/** The widest the lines that explain a choice get. */
const EXPLAIN = 760;
/** What to do stands under a message on a card narrower than this. */
const STACKED_BELOW = 540;

/** A card of the page with [text] and what to do about it, beside the text
 * or under it where the card is narrow (`_ResponsiveNoticeBanner`). */
function Message(props: {
  mark: JSX.Element;
  /** Filled in the chosen colour: worth a look before the videos. */
  strong?: boolean;
  action: JSX.Element;
  children: JSX.Element;
}) {
  const width = signal(0);
  const stacked = () => width() < grown(STACKED_BELOW);
  return (
    <View
      class={`rounded-(--radius-lg) ${props.strong ? 'bg-selected' : 'bg-low border border-border'}`}
      onLayout={e => width.set(e.bounds.size.width)}
      style={{
        flexDirection: stacked() ? 'column' : 'row',
        alignItems: stacked() ? 'flex-start' : 'center',
        gap: stacked() ? space.sm : space.md,
        paddingHorizontal: space.lg,
        paddingVertical: space.md,
      }}
    >
      <View
        style={{
          flex: stacked() ? undefined : 1,
          width: stacked() ? '100%' : undefined,
          flexDirection: 'row',
          alignItems: 'flex-start',
          gap: space.md,
        }}
      >
        {props.mark}
        <View style={{flex: 1, gap: space.xs}}>{props.children}</View>
      </View>
      {props.action}
    </View>
  );
}

/** An inline message of one sentence. */
function Banner(props: {
  icon: IconName;
  strong?: boolean;
  message: string;
  action: JSX.Element;
}) {
  return (
    <Message
      strong={props.strong}
      action={props.action}
      mark={
        <Icon
          name={props.icon}
          size={20}
          tone={props.strong ? 'selected-foreground' : 'muted-foreground'}
        />
      }
    >
      <Text
        class={
          props.strong ? 'text-selected-foreground' : 'text-muted-foreground'
        }
        style={{fontSize: type.body}}
      >
        {props.message}
      </Text>
    </Message>
  );
}

/** Videos by level (lib/ui/learning/level_videos_page.dart): videos of the
 * learning language of three kinds: graded listening, native videos by how
 * much of them the learner would understand, and lessons in a language they
 * read. */
export function LevelVideosPage(props: {
  onOpen: (video: VideoSummary) => void;
}) {
  const language = () => kept().language ?? studyLanguage();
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
  cleanup(() => LevelVideos.stop());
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
  /** The filters are pills, as on the learning home. */
  const pills = () => tv() || isPhone();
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

  /** The videos asked for so far: a part of them may still be on its way. */
  let wanted = PAGE;
  const load = async (limit: number, resume = false) => {
    wanted = limit;
    loading.set(true);
    const asked = key();
    try {
      LevelVideos.fromRegion(exploreRegion());
      const page = await findVideos(
        language(),
        kind(),
        band(),
        rounds(),
        limit,
        resume,
      );
      // A search since left behind says nothing of the new one.
      if (asked === key()) found.set(page);
      const hidden = new Set(notInterested().videos);
      return {
        videos: page.videos.map(v => v.video).filter(v => !hidden.has(v.id)),
        continuation: page.more ? 'more' : null,
        partial: page.partial,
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
  const pickKind = (k: Kind) => {
    expanding(EXPAND.review, EASE_OUT_CUBIC_POINTS);
    set(() => kind.set(k));
  };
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
      <Panel pad={tv() ? space.xl : space.lg}>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            gap: tv() ? space.md : space.sm,
          }}
        >
          <Choice
            sheet
            label={tr('Learning language')}
            lead="translate"
            changed={false}
            height={pills() ? PILL : undefined}
            items={LevelTest.languages().map(l => ({
              value: l,
              title: tr('Learning {0}', packName(l)),
            }))}
            value={language()}
            onChange={l => set(() => keep({language: l}))}
          />
          <Button
            label={
              ownLevel(language())
                ? tr('Level: {0}', ownLevel(language()))
                : tr('Find your level')
            }
            icon="chartBar"
            iconTone="muted-foreground"
            variant="chip"
            height={pills() ? PILL : undefined}
            onPress={() => navigate({name: 'levelTest', language: language()})}
          />
          <If when={kind() === 'lessons'}>
            <Choice
              sheet
              label={tr('Explanation language')}
              lead="chatCenteredText"
              height={pills() ? PILL : undefined}
              items={EXPLAINED.map(l => ({
                value: l,
                title: tr('Explained in {0}', tr(LevelVideos.explainedName(l))),
              }))}
              value={explainedIn()}
              changed={
                explainedIn() !==
                LevelVideos.explainedIn(null, interfaceLanguage())
              }
              onChange={l =>
                set(() => (LevelVideos.choose(null, l), refreshPicks()))
              }
            />
          </If>
        </View>
        <View style={{gap: space.sm}}>
          <If
            when={tv()}
            else={
              <FittingSegments
                label={tr('Videos at your level')}
                items={[...KINDS]}
                name={kindName}
                value={kind()}
                onPick={pickKind}
              />
            }
          >
            <Chips
              items={[...KINDS]}
              label={kindName}
              selected={k => kind() === k}
              onPick={pickKind}
            />
          </If>
          <Text
            class="text-muted-foreground"
            style={{
              maxWidth: EXPLAIN,
              fontSize: tv() ? type.title : type.caption,
            }}
          >
            {describe()}
          </Text>
        </View>
        <If when={kind() === 'native'}>
          <View style={{gap: space.sm}}>
            <View
              style={{
                flexDirection: 'row',
                flexWrap: 'wrap',
                gap: tv() ? space.md : space.sm,
              }}
            >
              <Each of={[1, 0, 2, 3, 4]}>
                {level => (
                  <Button
                    label={bandName(level())}
                    variant={band() === level() ? 'picked' : 'chip'}
                    active={band() === level()}
                    height={PILL}
                    onPress={() => {
                      tick();
                      set(() => band.set(level()));
                    }}
                  />
                )}
              </Each>
            </View>
            <Text
              class="text-muted-foreground"
              style={{
                maxWidth: EXPLAIN,
                fontSize: tv() ? type.body : type.caption,
              }}
            >
              {bandHint(band())}
            </Text>
          </View>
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
          strong
          icon="info"
          message={tr(
            'Without your level, only the words in your vocabulary book count as known, and most videos look too hard. The test takes 2 minutes.',
          )}
          action={
            <Button
              label={tr('Take the test')}
              variant="ghost"
              onPress={() =>
                navigate({name: 'levelTest', language: language()})
              }
            />
          }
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
          action={
            <Button
              label={block() === 'learningOff' ? tr('Turn on') : tr('Download')}
              variant="ghost"
              onPress={() =>
                block() === 'learningOff'
                  ? useSwitch(learningMode, true)
                  : learningState().unlocked
                    ? void downloadPack(language())
                    : showLocked()
              }
            />
          }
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
      action={
        <Button
          label={refused() ? tr('Retry') : tr('Keep looking')}
          icon={refused() ? 'arrowClockwise' : 'magnifyingGlass'}
          variant="primary"
          onPress={keepLooking}
        />
      }
    />
  );

  /** Under the native videos measured for a learner without the pack: how
   * many new ones today still allows. */
  const freeEnd = (): JSX.Element => (
    <Message
      mark={
        <View
          accessible={false}
          style={{
            width: 40,
            height: 40,
            borderRadius: 20,
            alignItems: 'center',
            justifyContent: 'center',
            backgroundColor: tint('foreground', 0.06),
          }}
        >
          <Icon name="lockOpen" size={20} tone="muted-foreground" />
        </View>
      }
      action={
        <Button
          label={tr('Unlock')}
          variant="primary"
          onPress={() => showLocked()}
        />
      }
    >
      <Text
        class="text-foreground"
        style={{fontSize: type.body, fontWeight: '600'}}
      >
        {picks().freeLeft > 0
          ? tr(
              'Free: {0} new videos at your level left today',
              picks().freeLeft,
            )
          : tr("Today's free videos at your level are used up")}
      </Text>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr(
          'The learning pack finds all of them, and sorts them again as you learn words. Graded listening and lessons stay free.',
        )}
      </Text>
    </Message>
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
          extra={<If when={kind() === 'native' && beginner()}>{toGraded()}</If>}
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
    const progress = () =>
      learningState().packs.find(p => p.language === language())?.progress ??
      -1;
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
                    onPress: () =>
                      learningState().unlocked
                        ? void downloadPack(language())
                        : showLocked(),
                  }
            }
          />
        </If>
        <If when={block() === 'dictionary' && busy()}>
          <ProgressBar
            value={Math.max(0, progress())}
            indeterminate={progress() < 0}
            label={tr('Loading…')}
          />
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
            next={() => {
              if (found()?.partial) return load(wanted, true);
              // Only Keep looking goes past the budget of new videos.
              const spent =
                kind() !== 'graded' && (check()?.budgetSpent || refused());
              return found()?.more && !spent ? load(wanted + PAGE) : null;
            }}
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
