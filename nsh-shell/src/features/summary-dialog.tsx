import {
  cleanup,
  Clipboard,
  effect,
  type JSX,
  resource,
  signal,
  Text,
  View,
} from 'nsh';
import {
  Speech,
  Summary,
  type Overview,
  type Playable,
  type VideoSummary,
  type WatchDetails,
} from 'lumtub-native';
import {chaptersByAi, overviewText, summarize} from '../app/summary';
import {clockAt} from '../app/clock';
import {tr, trMessage} from '../app/l10n';
import {navigate, page} from '../app/nav';
import {say} from '../app/say';
import {recognizeSpeech, speechJob, speechShown} from '../app/speech';
import {
  dismiss,
  Button,
  LinkedText,
  Modal,
  Pressable,
  space,
  Spinner,
  type,
} from '../ui';
import {speechStage} from './speech-offer';
import {VideoNotesList} from './video-notes';

/** How often the progress through the parts of a long video is read, in
 * milliseconds. */
const PROGRESS_EVERY = 500;
/** The line height of the summary, 1.6 times its text. */
const LINE = type.body * 1.6;

/** The video whose summary opens again once the AI service is set up. */
const summaryAfterSetup = signal('');

/** Opens the summary of video [id] again on the way back from Settings. */
export function reopenSummary(id: () => string, open: () => void): void {
  effect(() => {
    if (page().name !== 'watch' || summaryAfterSetup() !== id()) return;
    summaryAfterSetup.set('');
    open();
  });
}

/** A part of the overview that seeks: its time, then what is said there
 * (lib/ui/summary_dialog.dart `_OverviewView` `row`). */
function Moment(props: {
  at: number;
  onSeek: (seconds: number) => void;
  children: JSX.Element;
}) {
  return (
    <Pressable
      look="row"
      accessibilityLabel={clockAt(props.at)}
      onPress={() => props.onSeek(props.at)}
      style={{flexDirection: 'row', gap: space.sm, paddingVertical: space.xs}}
    >
      <Text
        class="text-primary font-mono"
        style={{width: 64, fontSize: type.body, fontVariant: ['tabular-nums']}}
      >
        {clockAt(props.at)}
      </Text>
      <View style={{flex: 1}}>{props.children}</View>
    </Pressable>
  );
}

/** The overview: what the video is about, its chapters and key quotes. */
function OverviewView(props: {
  overview: Overview;
  byAi: boolean;
  onSeek: (seconds: number) => void;
}) {
  return (
    <View style={{gap: space.md}}>
      <If when={props.overview.about}>
        <View style={{gap: space.xs}}>
          <Text
            class="text-foreground"
            style={{fontSize: type.body, fontWeight: '600'}}
          >
            {tr('Summary by AI')}
          </Text>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr(
              'Written by AI and may be wrong. The quotes below are what was said.',
            )}
          </Text>
          <Text
            class="text-foreground select-text"
            style={{fontSize: type.body}}
          >
            {props.overview.about}
          </Text>
        </View>
      </If>
      <If when={props.overview.chapters.length > 0}>
        <View style={{gap: space.xs}}>
          <Text
            class="text-foreground"
            style={{fontSize: type.body, fontWeight: '600'}}
          >
            {tr('Chapters')}
          </Text>
          <If when={props.byAi}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {tr(
                'The video has no chapters of its own, so these are shown on the progress bar.',
              )}
            </Text>
          </If>
          <Each of={props.overview.chapters}>
            {chapter => (
              <Moment at={chapter().start} onSeek={props.onSeek}>
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: type.body,
                    fontWeight: chapter().summary ? '600' : '400',
                  }}
                >
                  {chapter().title}
                </Text>
                <If when={chapter().summary}>
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.body}}
                  >
                    {chapter().summary}
                  </Text>
                </If>
              </Moment>
            )}
          </Each>
        </View>
      </If>
      <If when={props.overview.quotes.length > 0}>
        <View style={{gap: space.xs}}>
          <Text
            class="text-foreground"
            style={{fontSize: type.body, fontWeight: '600'}}
          >
            {tr('Key quotes')}
          </Text>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr('Word for word from the subtitles; a tap plays the moment.')}
          </Text>
          <Each of={props.overview.quotes}>
            {quote => (
              <Moment at={quote().at} onSeek={props.onSeek}>
                <Text
                  class="text-foreground"
                  style={{fontSize: type.body, fontStyle: 'italic'}}
                >{`“${quote().text}”`}</Text>
                <If when={quote().translation}>
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.body}}
                  >
                    {quote().translation}
                  </Text>
                </If>
                <If when={!quote().found}>
                  <Text
                    class="text-destructive"
                    style={{fontSize: type.caption}}
                  >
                    {tr(
                      'Not found in the subtitles as quoted: AI may have reworded it.',
                    )}
                  </Text>
                </If>
              </Moment>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

/** What the dialog says while the summary is made: the parts of a long
 * video going through, then the putting together. */
function progressText(progress: number[]): string {
  const [done, total] = progress;
  if (!done) return tr('Reading the subtitles and summarizing…');
  return done < total - 1
    ? tr('Long video, going through it in parts: {0} / {1}', done, total - 1)
    : tr('Putting it together…');
}

/** AI summary of the video playing, as an AI overview, with the times in it seeking
 * the video (lib/ui/summary_dialog.dart). */
export function SummaryDialog(props: {
  video: VideoSummary;
  playable?: Playable;
  details?: WatchDetails;
  onSeek: (seconds: number) => void;
  onClose: () => void;
}) {
  const progress = signal<number[]>([0, 0]);
  // The summary is made when the dialog opens, and again by Retry.
  const summary = resource(
    () => (Summary.can() && props.playable ? props.video.id : ''),
    async id =>
      id && props.playable
        ? summarize(props.video, props.playable, props.details)
        : null,
  );
  effect(() => {
    if (!summary.loading()) return;
    const timer = setInterval(
      () => progress.set(Summary.progress()),
      PROGRESS_EVERY,
    );
    cleanup(() => clearInterval(timer));
  });
  const speechError = signal('');
  /** The video's audio recognized first, then the summary made again from
   * what was said (`_fromSpeech`). */
  const fromSpeech = async () => {
    speechError.set('');
    // The dialog may be closed by the time it is done.
    const id = props.video.id;
    try {
      const index = await recognizeSpeech(id, props.playable!);
      speechShown.set({id, index});
    } catch (e) {
      speechError.set(trMessage(String(e)));
      return;
    }
    summary.refetch();
  };
  const recognizing = () => {
    const job = speechJob();
    return job && job.id === props.video.id ? job : null;
  };
  const overview = () => {
    const body = summary();
    return body ? Summary.overview(body) : null;
  };
  /** Out of the way so the moment shows; the summary is kept and opens at once. */
  const seek = (seconds: number) => (props.onClose(), props.onSeek(seconds));
  const copy = () => {
    const body = summary();
    if (body)
      void Clipboard.writeText(
        overview() ? overviewText(overview()!) : body,
      ).then(() => say(tr('Summary copied')));
  };
  return (
    <Modal
      as="panel"
      open
      title={tr('AI summary')}
      icon="sparkle"
      badge={tr('Experimental')}
      width={608}
      onClose={props.onClose}
      actions={
        <>
          <If when={!Summary.can()}>
            <Button
              label={tr('Set up AI service')}
              variant="ghost"
              onPress={() => {
                const id = props.video.id;
                props.onClose();
                navigate({
                  name: 'settings',
                  category: 'subtitles',
                  sub: 'translation',
                });
                summaryAfterSetup.set(id);
              }}
            />
          </If>
          {/* Without subtitles the summary came from the description only. */}
          <If
            when={
              Summary.can() &&
              Speech.can() &&
              props.playable &&
              props.playable.subtitles.length === 0 &&
              !speechJob() &&
              (summary() || summary.error())
            }
          >
            <Button
              label={tr('Summarize again with speech recognition')}
              icon="waveform"
              variant="ghost"
              onPress={() => void fromSpeech()}
            />
          </If>
          <If when={summary()}>
            <Button label={tr('Copy')} variant="ghost" onPress={copy} />
          </If>
          <Button
            label={tr('Close')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
        </>
      }
    >
      <View>
        <If when={speechError()}>
          <Text
            role="alert"
            class="text-destructive select-text"
            style={{fontSize: type.body}}
          >
            {speechError()}
          </Text>
        </If>
        <If
          when={summary() ? null : recognizing()}
          else={
            <If
              when={Summary.can()}
              else={
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.body}}
                >
                  {tr(
                    'AI summary uses the AI interface under Settings › Translation & AI (OpenAI, DeepSeek, Ollama and others). Set up the interface and key, then try again. Only the video title and subtitle text are sent.',
                  )}
                </Text>
              }
            >
              <If
                when={summary()}
                else={
                  <If
                    when={summary.error()}
                    else={
                      <View
                        style={{
                          flexDirection: 'row',
                          alignItems: 'center',
                          gap: space.md,
                        }}
                      >
                        <Spinner />
                        <Text
                          class="text-muted-foreground"
                          style={{fontSize: type.body}}
                        >
                          {progressText(progress())}
                        </Text>
                      </View>
                    }
                  >
                    {error => (
                      <View style={{gap: space.sm, alignItems: 'flex-start'}}>
                        <Text
                          role="alert"
                          class="text-destructive select-text"
                          style={{fontSize: type.body}}
                        >
                          {trMessage(error())}
                        </Text>
                        <Button
                          label={tr('Retry')}
                          icon="arrowClockwise"
                          variant="secondary"
                          size="sm"
                          onPress={() => summary.refetch()}
                        />
                      </View>
                    )}
                  </If>
                }
              >
                {body => (
                  <If
                    when={overview()}
                    else={
                      <Text
                        class="text-foreground select-text"
                        style={{fontSize: type.body, lineHeight: LINE}}
                      >
                        <LinkedText text={body()} onSeek={seek} />
                      </Text>
                    }
                  >
                    {parsed => (
                      <OverviewView
                        overview={parsed()}
                        byAi={chaptersByAi(
                          props.video.id,
                          props.details?.chapters ?? [],
                        )}
                        onSeek={seek}
                      />
                    )}
                  </If>
                )}
              </If>
            </If>
          }
        >
          {job => (
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.md,
              }}
            >
              <Spinner />
              <Text class="text-muted-foreground" style={{fontSize: type.body}}>
                {speechStage(job())}
              </Text>
            </View>
          )}
        </If>
        <View class="bg-border" style={{height: 1, marginVertical: space.lg}} />
        <VideoNotesList
          video={props.video.id}
          title={props.details?.title || props.video.title}
          onSeek={seek}
        />
      </View>
    </Modal>
  );
}
