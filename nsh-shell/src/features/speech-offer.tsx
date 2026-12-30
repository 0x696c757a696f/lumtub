import {signal, Text, View} from 'nsh';
import {type Playable, Speech} from 'lumtub-native';
import {tr, trMessage} from '../app/l10n';
import {recognizeSpeech, speechJob} from '../app/speech';
import {Button, ProgressBar, space, type} from '../ui';

/** What is said while the audio is fetched or recognized, with the parts
 * done when there are several (lib/ui/subtitle_panel.dart `SpeechOffer`). */
export function speechStage(job: {
  stage: number;
  done: number;
  total: number;
}): string {
  const stage =
    job.stage === 1 ? tr('Downloading audio…') : tr('Recognizing speech…');
  return job.total > 1 ? `${stage} ${job.done} / ${job.total}` : stage;
}

/** 这个视频没有字幕, with 语音识别 to make some: progress while it runs, and
 * the way to its settings when it is not set up. [onDone] gets the place of
 * the new subtitle. */
export function SpeechOffer(props: {
  id: string;
  playable: Playable;
  onDone: (index: number) => void;
  onSetUp: () => void;
}) {
  const error = signal('');
  const run = async () => {
    error.set('');
    // The offer is gone once the subtitle is listed.
    const done = props.onDone;
    try {
      done(await recognizeSpeech(props.id, props.playable));
    } catch (e) {
      error.set(trMessage(String(e)));
    }
  };
  const mine = () => {
    const job = speechJob();
    return job && job.id === props.id ? job : null;
  };
  return (
    <View style={{alignItems: 'center', gap: space.md, padding: space.xl}}>
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.body, textAlign: 'center'}}
      >
        {tr('This video has no subtitles')}
      </Text>
      <If
        when={mine()}
        else={
          <If
            when={Speech.can()}
            else={
              <>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption, textAlign: 'center'}}
                >
                  {tr(
                    "Speech recognition sends this video's audio to the service you set up under Translation & AI (such as Groq or OpenAI) and makes timed subtitles.",
                  )}
                </Text>
                <Button
                  label={tr('Set up speech recognition')}
                  icon="gear"
                  variant="ghost"
                  onPress={props.onSetUp}
                />
              </>
            }
          >
            <Button
              label={tr('Make subtitles with speech recognition')}
              icon="waveform"
              variant="secondary"
              disabled={speechJob() !== null}
              onPress={() => void run()}
            />
          </If>
        }
      >
        {job => (
          <View
            style={{
              alignSelf: 'stretch',
              alignItems: 'center',
              gap: space.sm,
            }}
          >
            <View style={{width: '100%', maxWidth: 240}}>
              <ProgressBar
                value={job().total ? (job().done * 100) / job().total : 0}
                indeterminate={job().total === 0}
                label={speechStage(job())}
              />
            </View>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {speechStage(job())}
            </Text>
          </View>
        )}
      </If>
      <If when={error() && !mine()}>
        <Text
          role="alert"
          class="text-destructive select-text"
          style={{fontSize: type.body, textAlign: 'center'}}
        >
          {error()}
        </Text>
        <If when={Speech.can()}>
          <Button
            label={tr('Retry')}
            icon="arrowClockwise"
            variant="secondary"
            size="sm"
            onPress={() => void run()}
          />
        </If>
      </If>
    </View>
  );
}
