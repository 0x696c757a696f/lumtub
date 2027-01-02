// 本句原声 of a saved word (lib/ui/learning/line_sound.dart): the line it was
// heard in, drawn as the video said it, and a way to say it yourself and
// hear the two one after the other. The take is judged in words, never a
// number.
import {cleanup, effect, resource, signal, Text, untracked, View} from 'nsh';
import {type BookCard, Shadow, WordMedia} from 'lumtub-native';
import {tr} from '../app/l10n';
import {linePlayer} from '../app/line-player';
import {say} from '../app/say';
import {
  Button,
  type Ground,
  Icon,
  ShadowShapes,
  ShadowVerdict,
  space,
  type,
} from '../ui';
import {LONGEST, sayNotRecording} from './study';

/** Where the take of a saved word is kept: apart from those of a video's
 * lines, which start at 0 or later. */
const TAKE = -1;
/** What is waited after a sound before the next, in ms. */
const PAUSE = 300;

const wait = (ms: number) => new Promise(done => setTimeout(done, ms));

/** The strip; nothing while the card has no sound of its line. [record]
 * offers the microphone too. */
export function LineSound(props: {
  card: BookCard;
  ground: Ground;
  record?: boolean;
}) {
  const stage = signal<'idle' | 'recording' | 'comparing'>('idle');
  const takes = signal(0);
  const microphone = signal(true);
  let limit: ReturnType<typeof setTimeout> | undefined;
  let serial = 0;
  /** Goes up as the card or the strip goes: what was awaited since before
   * is dropped. */
  let visit = 0;
  const shape = resource(
    () => [props.card.key, props.card.language, takes()] as const,
    ([key, language]) => Shadow.card(key, TAKE, language),
  );
  const forget = () => {
    clearTimeout(limit);
    serial += 1;
    visit += 1;
    void Shadow.dropTake(TAKE);
  };
  // Another card starts without a take.
  effect(() => {
    void props.card.key;
    untracked(() => {
      forget();
      stage.set('idle');
      takes.set(0);
    });
  });
  cleanup(forget);

  /** Plays the line, then the take. */
  const compare = async () => {
    const mine = (serial += 1);
    const current = () => mine === serial;
    stage.set('comparing');
    const volume = linePlayer()?.volume() ?? 100;
    const line = await WordMedia.play(props.card.key, volume);
    await wait(line * 1000 + PAUSE);
    if (!current()) return;
    Shadow.hear(TAKE, volume);
    await wait(Shadow.lengthOf(TAKE) * 1000 + PAUSE);
    if (current()) stage.set('idle');
  };
  const stopComparing = () => {
    serial += 1;
    Shadow.quiet();
    stage.set('idle');
  };
  const stopRecording = async () => {
    clearTimeout(limit);
    const of = visit;
    const seconds = await Shadow.stop();
    if (of !== visit) return;
    stage.set('idle');
    if (seconds === null)
      return say(tr('Nothing was recorded. Check the microphone.'));
    takes.set(takes() + 1);
    await compare();
  };
  const record = async () => {
    if (stage() === 'comparing') return stopComparing();
    if (stage() === 'recording') return stopRecording();
    const of = visit;
    const failed = await Shadow.start(TAKE);
    // The microphone may have opened after the card let it go.
    if (of !== visit) return void Shadow.dropTake(TAKE);
    if (failed) {
      microphone.set(failed === 'denied');
      return sayNotRecording(failed);
    }
    stage.set('recording');
    limit = setTimeout(() => void stopRecording(), LONGEST);
  };
  const recording = () => stage() === 'recording';
  return (
    <If when={shape()}>
      {drawn => (
        <View
          class="rounded-(--radius-lg)"
          style={{
            gap: space.sm,
            padding: space.md,
            borderWidth: 1,
            borderColor: props.ground.wash(0.12),
            backgroundColor: props.ground.wash(0.04),
          }}
        >
          <View
            style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
          >
            <Icon name="waveform" size={16} color={props.ground.quiet} />
            <Text
              style={{
                flex: 1,
                color: props.ground.ink,
                fontSize: type.body,
                fontWeight: '500',
              }}
            >
              {tr('This line as said')}
            </Text>
            <If when={drawn().take.length > 0}>
              <ShadowVerdict shape={drawn()} ground={props.ground} />
            </If>
          </View>
          <ShadowShapes shape={drawn()} ground={props.ground} />
          <If when={props.record && microphone()}>
            <View
              style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}
            >
              <Button
                label={
                  recording() ? tr('Stop recording') : tr('Record yourself')
                }
                icon={recording() ? 'stop' : 'microphoneStage'}
                variant={recording() ? 'stop' : props.ground.other}
                iconSize={16}
                onPress={() => void record()}
              />
              <If when={takes() > 0 && !recording()}>
                <Button
                  label={tr('Compare')}
                  icon={stage() === 'comparing' ? 'stop' : 'playFill'}
                  variant={props.ground.other}
                  iconSize={16}
                  onPress={() =>
                    stage() === 'comparing' ? stopComparing() : void compare()
                  }
                />
              </If>
            </View>
          </If>
        </View>
      )}
    </If>
  );
}
