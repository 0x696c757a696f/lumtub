// A subtitle line explained by the AI, in a dialog of its own or pinned
// beside the video (lib/ui/learning/line_explanation.dart
// `showLineExplanation`, `ExplanationDock`).
import {effect, Scroll, signal, Text, untracked, View, windowSize} from 'nsh';
import {WordCards} from 'lumtub-native';
import {isPhone} from '../app/form';
import {language, tr, trMessage} from '../app/l10n';
import {playing, type WatchTarget} from '../app/nav';
import {tv} from '../app/tv';
import {
  Button,
  explanationOf,
  Explanation,
  LineExplanation,
  Modal,
  Panel,
  Spinner,
  space,
  type,
} from '../ui';

/** The line asked about, with the lines on either side and the video's
 * title; none while the dialog is closed. */
export const explained = signal<
  {text: string; title: string; around: string[]} | undefined
>(undefined);

const answer = signal<Explanation | 'busy' | undefined>(undefined);
const problem = signal('');
/** The panel stands beside the video, which plays on; asking about another
 * line explains it here. */
const pinned = signal(false);

const videoOf = (target: WatchTarget | undefined) =>
  target && ('video' in target ? target.video.id : target.playable);

async function ask(fresh: boolean): Promise<void> {
  const line = explained();
  if (!line) return;
  answer.set('busy');
  problem.set('');
  try {
    const found = explanationOf(
      await WordCards.explain(
        line.text,
        language(),
        line.title,
        [],
        line.around,
        fresh,
      ),
    );
    if (explained() === line) answer.set(found);
  } catch (error) {
    if (explained() !== line) return;
    answer.set(undefined);
    problem.set(trMessage(error));
  }
}

/** Explains [line], read with the lines [around] it, in the dialog. */
export function explainLine(line: {
  text: string;
  title: string;
  around: string[];
}): void {
  explained.set(line);
  void ask(false);
}

function Answer(props: {text: string}) {
  return (
    <>
      <Text
        class="text-foreground select-text"
        style={{fontSize: type.body, fontWeight: '600'}}
      >
        {props.text}
      </Text>
      <If when={answer() === 'busy'}>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Spinner size={16} />
          <Text class="text-muted-foreground" style={{fontSize: type.body}}>
            {tr('Asking AI…')}
          </Text>
        </View>
      </If>
      <If when={problem()}>
        <Text
          role="alert"
          class="text-destructive select-text"
          style={{fontSize: type.caption}}
        >
          {problem()}
        </Text>
      </If>
      <If when={answer() !== 'busy' && answer()}>
        {found => <LineExplanation explanation={found() as Explanation} />}
      </If>
    </>
  );
}

export function LineExplanationHost() {
  const close = () => (pinned.set(false), explained.set(undefined));
  let pinnedFor: ReturnType<typeof videoOf>;
  // The pinned panel closes by itself when another video plays.
  effect(() => {
    const video = videoOf(playing());
    untracked(() => {
      if (pinned() && video !== pinnedFor) close();
    });
  });
  const pin = () => {
    pinnedFor = videoOf(untracked(playing));
    pinned.set(!pinned());
  };
  const actions = () => (
    <>
      <If when={!isPhone() && !tv()}>
        <Button
          label={pinned() ? tr('Unpin') : tr('Pin beside the video')}
          icon="pushPin"
          iconOnly
          fill={pinned()}
          variant="ghost"
          active={pinned()}
          onPress={pin}
        />
      </If>
      <Button
        label={tr('Ask again')}
        icon="arrowsClockwise"
        variant="ghost"
        onPress={() => void ask(true)}
      />
      <Button label={tr('Close')} variant="ghost" onPress={close} />
    </>
  );
  return (
    <If when={explained()}>
      {line => (
        <If
          when={pinned()}
          else={
            <Modal
              open
              title={tr('Explain with AI')}
              width={520}
              onClose={close}
              actions={actions()}
            >
              <Answer text={line().text} />
            </Modal>
          }
        >
          <View
            style={{
              position: 'absolute',
              right: space.md,
              top: space.md,
              bottom: space.md,
              width: 420,
              maxWidth: '92%',
              justifyContent: 'center',
              pointerEvents: 'box-none',
            }}
          >
            <Panel>
              <View
                accessibilityLabel={tr('Explain with AI')}
                style={{gap: space.md}}
              >
                <Scroll
                  style={{
                    maxHeight: Math.max(160, windowSize().height - 240),
                  }}
                >
                  <View style={{gap: space.md}}>
                    <Answer text={line().text} />
                  </View>
                </Scroll>
                <View
                  style={{
                    flexDirection: 'row',
                    justifyContent: 'flex-end',
                    gap: space.sm,
                  }}
                >
                  {actions()}
                </View>
              </View>
            </Panel>
          </View>
        </If>
      )}
    </If>
  );
}
