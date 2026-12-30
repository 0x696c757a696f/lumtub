// When subtitles turn on by themselves (lib/ui/pages/settings_subpages.dart
// `openSubtitleSettings`): the four-way mode, and under "On for languages I
// don't understand" the languages the user understands
// (`_KnownLanguagesDialog`). Which subtitle that picks is the Rust side's
// (`Subtitles.auto`).
import {List, signal, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {
  knownLanguages,
  type SubtitleMode,
  SUBTITLE_MODES,
  subtitleMode,
  useKnownLanguages,
  useSubtitleMode,
} from '../app/preferences';
import {
  languageLabel,
  languageLabels,
  TRANSLATION_LANGUAGES,
} from '../app/translation';
import {smoothWheel, dismiss, Button, Modal, Tick, type} from '../ui';
import {SettingRow} from './setting-tiles';

/** The Flutter app's `SubtitleMode.label`s. */
export function modeTitle(mode: SubtitleMode): string {
  switch (mode) {
    case 'off':
      return tr("Don't turn on automatically");
    case 'manual':
      return tr('On when human-made subtitles exist');
    case 'always':
      return tr('Always on (including auto-generated)');
    case 'foreign':
      return tr("On for languages I don't understand");
  }
}

/** "Turn on subtitles automatically". */
export function SubtitleModeRow() {
  return (
    <SettingRow
      icon="subtitles"
      title={tr('Turn on subtitles automatically')}
      pick={{
        items: SUBTITLE_MODES.map(value => ({value, title: modeTitle(value)})),
        value: subtitleMode(),
        onChange: v => useSubtitleMode(v as SubtitleMode),
      }}
    />
  );
}

/** The languages the user understands, listed while the mode is "On for
 * languages I don't understand": ticked ones first. Empty means the
 * interface's language and the first subtitle's. */
export function KnownLanguagesRow() {
  const open = signal(false);
  const ticked = signal<string[]>([]);
  const items = () => {
    const names = languageLabels();
    const all = TRANSLATION_LANGUAGES.map((l, i) => ({
      code: l.code,
      name: names[i],
    }));
    return [
      ...all.filter(l => ticked().includes(l.code)),
      ...all.filter(l => !ticked().includes(l.code)),
    ];
  };
  const close = () => open.set(false);
  return (
    <>
      <SettingRow
        icon="globe"
        title={tr('Languages I understand')}
        subtitle={
          knownLanguages().length > 0
            ? knownLanguages().map(languageLabel).join(', ')
            : ''
        }
        onPress={() => (ticked.set(knownLanguages()), open.set(true))}
      />
      <Modal
        open={open()}
        title={tr('Languages I understand')}
        onClose={close}
        actions={
          <>
            <Button
              label={tr('Cancel')}
              variant="ghost"
              onPress={() => dismiss(close)}
            />
            <Button
              label={tr('Done')}
              onPress={() =>
                dismiss(
                  () => (
                    close(),
                    useKnownLanguages(
                      TRANSLATION_LANGUAGES.map(l => l.code).filter(c =>
                        ticked().includes(c),
                      ),
                    )
                  ),
                )
              }
            />
          </>
        }
      >
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr(
            "Subtitles don't turn on by themselves for videos in these languages",
          )}
        </Text>
        <View style={{height: 360}}>
          <List
            smoothWheel={smoothWheel()}
            each={items()}
            keyExtractor={l => l.code}
            style={{flex: 1}}
          >
            {l => (
              <Tick
                checked={ticked().includes(l().code)}
                label={l().name}
                onChange={on =>
                  ticked.set(
                    on
                      ? [...ticked(), l().code]
                      : ticked().filter(c => c !== l().code),
                  )
                }
              >
                <Text
                  class="text-popover-foreground"
                  style={{fontSize: type.body}}
                >
                  {l().name}
                </Text>
              </Tick>
            )}
          </List>
        </View>
      </Modal>
    </>
  );
}
