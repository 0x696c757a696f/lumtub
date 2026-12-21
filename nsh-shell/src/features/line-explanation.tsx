// A subtitle line explained by the AI, in a dialog of its own
// (lib/ui/learning/line_explanation.dart `showLineExplanation`).
import {signal, Text, View} from 'nsh';
import {WordCards} from 'lumtub-native';
import {language, tr, trMessage} from '../app/l10n';
import {
  Button,
  explanationOf,
  Explanation,
  LineExplanation,
  Modal,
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
    problem.set(trMessage(String(error)));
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

export function LineExplanationHost() {
  const close = () => explained.set(undefined);
  return (
    <If when={explained()}>
      {line => (
        <Modal
          open
          title={tr('Explain with AI')}
          width={520}
          onClose={close}
          actions={
            <>
              <Button
                label={tr('Ask again')}
                icon="arrowsClockwise"
                variant="ghost"
                onPress={() => void ask(true)}
              />
              <Button label={tr('Close')} variant="ghost" onPress={close} />
            </>
          }
        >
          <Text
            class="text-foreground select-text"
            style={{fontSize: type.body, fontWeight: '600'}}
          >
            {line().text}
          </Text>
          <If when={answer() === 'busy'}>
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.sm,
              }}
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
        </Modal>
      )}
    </If>
  );
}
