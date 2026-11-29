import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../app_log.dart';
import '../../l10n/l10n.dart';
import '../../learning/anki_connect.dart';
import '../../learning/anki_package.dart' show isWebp;
import '../../learning/learning_log.dart';
import '../../learning/vocabulary.dart';
import '../../thumbnail_cache.dart' show CachedThumbnail;

/// The picture of the video [videoId] for its Anki cards, from the
/// thumbnail cache in [folder] or downloaded into it; null when it cannot
/// be had.
Future<AnkiPictureFile?> ankiPictureOf(String videoId, Directory? folder) async {
  try {
    final url = 'https://i.ytimg.com/vi/$videoId/mqdefault.jpg';
    final bytes = await CachedThumbnail(
            url, folder == null ? null : CachedThumbnail.fileFor(folder, videoId, 'mqdefault'))
        .bytes()
        .timeout(const Duration(seconds: 15));
    return (bytes: bytes, webp: isWebp(bytes));
  } catch (e) {
    logDebug(() => 'No picture of $videoId for Anki: $e');
    return null;
  }
}

/// Sends [words] of [book] straight into Anki through AnkiConnect, and
/// says how it went under [context]'s scaffold. Anki listens only on the
/// computer it runs on, so this is for computers.
Future<void> sendWordsToAnki(BuildContext context, AppController controller, VocabularyBook book,
    List<VocabularyWord> words) async {
  if (words.isEmpty) return;
  final messenger = ScaffoldMessenger.maybeOf(context);
  final anki = AnkiConnect();
  try {
    final folder = controller.thumbnailDirectory;
    final added =
        await anki.send(words, book, picture: (videoId) => ankiPictureOf(videoId, folder));
    if (added > 0) unawaited(learningLogOf(book).add(LearningLogKind.ankiSend, added));
    messenger?.showSnackBar(SnackBar(
        content: Text(added == 0
            ? tr('Nothing new: these words are in the Lumtub deck already')
            : tr('{0} words added to the Lumtub deck in Anki', [added]))));
  } on AnkiException catch (e) {
    logWarn('Could not send words to Anki: $e');
    messenger?.showSnackBar(SnackBar(
      duration: const Duration(seconds: 10),
      content: Text(e.notRunning
          ? tr(
              'Anki did not answer. Open Anki with the AnkiConnect add-on (code 2055492159), or use the Anki file instead.')
          : tr('Anki said: {0}', [e.detail])),
    ));
  } finally {
    anki.close();
  }
}
