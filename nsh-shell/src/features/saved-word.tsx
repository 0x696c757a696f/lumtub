// A saved word's card (lib/ui/learning/review_page.dart `SavedWordCard`,
// `showSavedWord`): the word, the line it was heard in with the word lit up
// in it, and once shown its reading, meaning and translation, the line's
// own sound and the way back to its moment.
import {signal, Text, type TextStyle, View} from 'nsh';
import {type BookCard, ReviewText, WordMedia} from 'lumtub-native';
import {wordFace} from '../app/appearance';
import {clockOf} from '../app/clock';
import {tr} from '../app/l10n';
import {linePlayer} from '../app/line-player';
import {watchMoment} from '../app/learning-study';
import {Button, display, inkOf, Modal, onPage, space, type} from '../ui';
import {LineSound} from './line-sound';

/** The characters of a gap for a word, at least and at most. */
const GAP = {least: 2, most: 6};

/** The line of [card] with its word marked in [color], or with a [gap] in
 * the word's place (`_litAt`). */
export function CardLine(props: {
  card: BookCard;
  color: string;
  gap?: boolean;
  underline?: boolean;
  style: TextStyle;
}) {
  const line = () => props.card.sentence || props.card.word;
  const lit = () => ReviewText.lit(props.card);
  const gap = () =>
    ` ${'＿'.repeat(Math.max(GAP.least, Math.min([...props.card.word].length, GAP.most)))} `;
  return (
    <Text style={props.style}>
      <If when={lit()} else={line()}>
        {line().slice(0, lit()?.start)}
        <Text
          style={{
            color: props.color,
            fontWeight: '700',
            textDecorationLine:
              props.underline && !props.gap ? 'underline' : 'none',
          }}
        >
          {props.gap ? gap() : line().slice(lit()?.start, lit()?.end)}
        </Text>
        {line().slice(lit()?.end)}
      </If>
    </Text>
  );
}

/** The title of the video [card] was heard in and the moment. */
export const momentOf = (card: BookCard) =>
  `${card.title || tr('Watch this moment')} · ${clockOf(card.atMs)}`;

/** The card; its answer only once [shown]. */
export function SavedWordCard(props: {
  card: BookCard;
  shown: boolean;
  /** Its answer has the line's sound drawn, and a way to say it. */
  sound?: boolean;
  onHear: () => void;
}) {
  const card = () => props.card;
  return (
    <View style={{gap: space.md}}>
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <View style={{flex: 1}}>
          <If when={!card().line}>
            <Text
              class="text-foreground select-text"
              style={{
                fontSize: display.sm,
                fontWeight: '700',
                fontFamily: wordFace(card().language),
              }}
            >
              {card().word}
            </Text>
          </If>
        </View>
        <If when={WordMedia.sounded(card().key)}>
          <Button
            label={tr('Play the line again')}
            icon="speakerHigh"
            iconOnly
            active
            variant="ghost"
            onPress={props.onHear}
          />
        </If>
      </View>
      <If when={card().sentence}>
        <CardLine
          card={card()}
          color={inkOf('learning')}
          underline
          style={{
            color: onPage.ink,
            fontFamily: wordFace(card().language),
            fontSize: type.title,
            lineHeight: type.title * 1.6,
          }}
        />
      </If>
      <If when={props.shown}>
        <View
          class="border-t border-border"
          style={{marginVertical: space.xs}}
        />
        <View style={{gap: space.xs, marginTop: space.xs}}>
          <If when={card().reading}>
            <Text class="text-primary" style={{fontSize: type.title}}>
              {card().reading}
            </Text>
          </If>
          <If when={card().meaning}>
            <Text
              class="text-foreground"
              style={{fontSize: type.title, lineHeight: type.title * 1.5}}
            >
              {card().meaning}
            </Text>
          </If>
        </View>
        <If when={card().translation}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, lineHeight: 20}}
          >
            {card().translation}
          </Text>
        </If>
        <If when={props.sound}>
          <LineSound card={card()} ground={onPage} record />
        </If>
        <If when={card().video}>
          <View style={{alignItems: 'flex-start', marginStart: -space.md}}>
            <Button
              label={momentOf(card())}
              icon="playCircle"
              variant="ghost"
              onPress={() =>
                watchMoment(card().video, card().title, card().atMs)
              }
            />
          </View>
        </If>
      </If>
    </View>
  );
}

/** Plays the line of [card] as it was said, when it was kept. */
export function hearCard(card: BookCard) {
  // A video playing, in the mini player too, waits under the line.
  const player = linePlayer();
  if (player?.playing()) player.pause(true);
  return WordMedia.play(card.key, player?.volume() ?? 100);
}

const open = signal<BookCard | undefined>(undefined);

/** Opens the card of a saved word over the page, its line playing. */
export function showSavedWord(card: BookCard): void {
  open.set(card);
  void hearCard(card);
}

/** The card [showSavedWord] opened; the app holds one. */
export function SavedWordDialog() {
  return (
    <Modal
      open={!!open()}
      title={open()?.word ?? ''}
      bare
      width={560}
      onClose={() => open.set(undefined)}
    >
      <If when={open()}>
        {card => (
          <SavedWordCard
            card={card()}
            shown
            onHear={() => void hearCard(card())}
          />
        )}
      </If>
    </Modal>
  );
}
