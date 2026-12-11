part of 'learning_page.dart';

/// Puts the learning pack into the player's learning drawer: the 精学
/// lock and its pitch, this video's words, and the dictionary for the
/// subtitles' language. Called once at startup.
void installLearningPack() {
  studyUnlocked = (controller) => controller.learning.unlocked;
  studyLockedView = (context, controller) => _StudyLocked(controller: controller);
  addLearningDrawerSection(
    LearningDrawerSection(
      id: 'video-words',
      tab: LearningDrawerTab.words,
      order: 25,
      title: () => tr('How much you understand'),
      shown: (c) =>
          c.learning.book != null &&
          c.playing != null &&
          c.learningLines.isNotEmpty &&
          _drawerPack(c) == null,
      build: (context, c) => _DrawerVideoWords(controller: c),
    ),
  );
  addLearningDrawerSection(
    LearningDrawerSection(
      id: 'vocabulary',
      tab: LearningDrawerTab.words,
      order: 30,
      title: () => tr('Vocabulary book'),
      shown: (c) => c.learning.book != null && c.playing != null,
      build: (context, c) => _DrawerVocabulary(controller: c),
    ),
  );
  addLearningDrawerSection(
    LearningDrawerSection(
      id: 'dictionary',
      tab: LearningDrawerTab.words,
      order: 40,
      title: () => tr('Dictionary'),
      shown: (c) => _drawerPack(c) != null,
      build: (context, c) => _DrawerDictionary(controller: c),
    ),
  );
  addLearningDrawerSection(
    LearningDrawerSection(
      id: 'study-preview',
      order: 30,
      shown: (c) =>
          c.learning.unlocked &&
          c.learning.book != null &&
          c.playing != null &&
          c.learningLines.isNotEmpty &&
          _drawerPack(c) == null,
      build: (context, c) => _StudyPreview(controller: c),
    ),
  );
  addLearningDrawerSection(
    LearningDrawerSection(
      id: 'key-lines',
      order: 10,
      tab: LearningDrawerTab.lines,
      title: () => tr('Key lines of this video'),
      shown: (c) => c.learning.book != null && c.playing != null && c.learningLines.isNotEmpty,
      build: (context, c) => _DrawerKeyLines(controller: c),
    ),
  );
}

/// This video's words for [controller]'s learner, the lines' times along.
Future<VideoWords?> _videoWordsFor(AppController controller, KnownWords known) {
  final lines = controller.learningLines;
  return videoWordsOf(
    controller.learning,
    known,
    controller.playing!.id,
    [for (final l in lines) l.text],
    spans: [for (final l in lines) (l.start.inMilliseconds, l.end.inMilliseconds)],
  );
}

/// The dictionary this video's subtitles need, while it is not ready.
DictionaryPack? _drawerPack(AppController controller) {
  final lines = controller.learningLines;
  if (lines.isEmpty) return null;
  final sample = [for (final line in lines.take(40)) line.text].join('\n');
  final pack = controller.learning.packFor(sample);
  if (pack == null || controller.learning.stateOf(pack) == PackState.ready) return null;
  return pack;
}

class _StudyLocked extends StatelessWidget {
  const _StudyLocked({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    return _Panel(
      child: Padding(
        padding: const EdgeInsets.all(Space.m),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Padding(
                  padding: const EdgeInsets.only(top: Space.xxs),
                  child: Icon(AppIcons.lock, size: 16, color: colors.onSurfaceVariant),
                ),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Text(
                    tr('Study mode is part of the learning pack'),
                    style: context.text.bodyMedium?.copyWith(fontWeight: FontWeight.w600),
                  ),
                ),
              ],
            ),
            const SizedBox(height: Space.s),
            const LearningPriceTag(size: 15),
            const SizedBox(height: Space.m),
            Wrap(
              spacing: Space.s,
              runSpacing: Space.s,
              children: [
                LearningFocusFrame(
                  child: FilledButton(
                    style: LearningStyle.action(context).copyWith(
                      minimumSize: WidgetStatePropertyAll(Size(0, tv ? 48 : 40)),
                    ),
                    onPressed: () => unawaited(buyLearningPack()),
                    child: Text(tr('Buy the learning pack')),
                  ),
                ),
                LearningFocusFrame(
                  child: TextButton(
                    style: tv ? TextButton.styleFrom(minimumSize: const Size(0, 48)) : null,
                    onPressed: () => unawaited(
                      claimPurchase(
                        context,
                        controller.learning,
                        afdianFirst: currentLanguage.isChinese,
                      ),
                    ),
                    child: Text(tr('I bought it: unlock')),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// The book's words by the video each was heard in, newest first; made
/// once per change of the book (its list of words is new each time), not
/// on every rebuild of the drawer.
Map<String, List<VocabularyWord>> _wordsByVideo(List<VocabularyWord> words) =>
    _byVideo[words] ??= () {
      final by = <String, List<VocabularyWord>>{};
      for (final w in words.reversed) {
        (by[w.videoId] ??= []).add(w);
      }
      return by;
    }();
final _byVideo = Expando<Map<String, List<VocabularyWord>>>();

/// The words kept from this video, newest first, and the whole book.
class _DrawerVocabulary extends StatelessWidget {
  const _DrawerVocabulary({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final book = controller.learning.book!;
    final colors = context.colors;
    final tv = LearningDevice.tv;

    return ListenableBuilder(
      listenable: book,
      builder: (context, _) {
        final id = controller.playing?.id;
        final here = _wordsByVideo(book.words)[id] ?? const <VocabularyWord>[];
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (here.isEmpty)
              _Panel(
                child: Padding(
                  padding: const EdgeInsets.all(Space.m),
                  child: Text(
                    tr(
                      'Tap a word in the subtitles, then Add to vocabulary book: it keeps the line and the moment.',
                    ),
                    style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                  ),
                ),
              )
            else
              _Panel(
                child: Column(
                  children: [
                    for (final (index, w) in here.take(6).indexed) ...[
                      if (index > 0) Divider(height: 1, color: colors.outlineVariant),
                      LearningFocusFrame(
                        child: ListTile(
                          dense: !tv,
                          minTileHeight: tv ? 56 : 44,
                          contentPadding: const EdgeInsets.symmetric(
                            horizontal: Space.m,
                            vertical: Space.xxs,
                          ),
                          title: Text(
                            w.reading.isEmpty ? w.word : '${w.word}  ${w.reading}',
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: (tv ? context.text.titleSmall : context.text.bodyMedium)
                                ?.copyWith(fontWeight: FontWeight.w600),
                          ),
                          subtitle: w.meaning.isEmpty
                              ? null
                              : Text(
                                  w.meaning,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: context.text.bodySmall?.copyWith(
                                    color: colors.onSurfaceVariant,
                                  ),
                                ),
                          trailing: Text(
                            formatPlaybackTime(w.at),
                            style: context.text.labelSmall?.copyWith(
                              color: colors.onSurfaceVariant,
                              fontFeatures: const [FontFeature.tabularFigures()],
                            ),
                          ),
                          onTap: () => unawaited(
                            controller.seek(
                              w.at > const Duration(seconds: 1)
                                  ? w.at - const Duration(seconds: 1)
                                  : Duration.zero,
                            ),
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            const SizedBox(height: Space.xs),
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: LearningFocusFrame(
                child: TextButton(
                  onPressed: () => unawaited(openVocabularyBook(context, controller)),
                  child: Text(tr('See all {0} words', [book.wordCount])),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

/// The subtitles are in a language whose dictionary is not here yet:
/// one tap gets it.
class _DrawerDictionary extends StatelessWidget {
  const _DrawerDictionary({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    final tv = LearningDevice.tv;

    return ListenableBuilder(
      listenable: learning,
      builder: (context, _) {
        final pack = _drawerPack(controller);
        if (pack == null) {
          return Text(tr('Ready. Tap any word in the subtitles.'), style: context.text.bodySmall);
        }
        final state = learning.stateOf(pack);
        final busy = state == PackState.downloading || state == PackState.loading;

        return _Panel(
          child: Padding(
            padding: const EdgeInsets.all(Space.m),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  tr(
                    'These subtitles are in {0}. Download its dictionary to tap any word for its meaning, offline.',
                    [_packLanguage(pack)],
                  ),
                  style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
                    color: colors.onSurfaceVariant,
                  ),
                ),
                const SizedBox(height: Space.m),
                if (busy)
                  LinearProgressIndicator(value: learning.progressOf(pack))
                else
                  Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: LearningFocusFrame(
                      child: FilledButton.icon(
                        style: LearningStyle.action(context).copyWith(
                          minimumSize: WidgetStatePropertyAll(Size(0, tv ? 48 : 40)),
                        ),
                        onPressed: () => unawaited(_getDictionary(context, learning, pack)),
                        icon: Icon(AppIcons.downloadSimple, size: 18),
                        label: Text(tr('Download the {0} dictionary', [_packLanguage(pack)])),
                      ),
                    ),
                  ),
                if (state == PackState.failed) ...[
                  const SizedBox(height: Space.s),
                  Text(
                    tr('Failed: {0}', [learning.errorOf(pack) ?? '']),
                    style: context.text.bodySmall?.copyWith(color: colors.error),
                  ),
                ],
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Downloads [pack]'s dictionary, or, once the free trial is over without
/// the pack, says that dictionaries come with it.
Future<void> _getDictionary(BuildContext context, Learning learning, DictionaryPack pack) =>
    learning.unlocked ? learning.download(pack) : showLearningLocked(context, learning);

/// How much of this video the learner knows, how hard that makes it, and
/// the new words said most often: learnt first, they open up the most.
class _DrawerVideoWords extends StatelessWidget {
  const _DrawerVideoWords({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    if (!learning.unlocked) {
      return _Panel(
        child: Padding(
          padding: const EdgeInsets.all(Space.m),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.only(top: Space.xxs),
                child: Icon(AppIcons.lock, size: 16, color: colors.onSurfaceVariant),
              ),
              const SizedBox(width: Space.s),
              Expanded(
                child: Text(
                  tr(
                    'See how much of this video you understand, and its key new words, with the learning pack',
                  ),
                  style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                ),
              ),
            ],
          ),
        ),
      );
    }
    final known = knownWordsOf(learning.book!);
    final lines = controller.learningLines;
    return ListenableBuilder(
      listenable: known,
      builder: (context, _) => FutureBuilder<VideoWords?>(
        future: _videoWordsFor(controller, known),
        builder: (context, snapshot) {
          final words = snapshot.data;
          if (words == null) {
            return snapshot.connectionState == ConnectionState.done
                ? const SizedBox.shrink()
                : const LinearProgressIndicator(minHeight: 2);
          }
          final label = switch (words.level) {
            VideoLevel.easy => tr('Easy for you'),
            VideoLevel.right => tr('Just right for learning'),
            VideoLevel.challenging => tr('Challenging'),
            VideoLevel.hard => tr('Difficult'),
            VideoLevel.tooHard => tr('Very hard for now'),
          };
          final color = LearningStyle.difficulty(colors, words.level);
          final percent = (words.known * 100).round();

          return Entrance(
            scale: 0.98,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _Panel(
                  child: Padding(
                    padding: const EdgeInsets.all(Space.m),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Semantics(
                          label: '$percent% ${tr('of what is said you know')}, $label',
                          child: ExcludeSemantics(
                            child: Wrap(
                              alignment: WrapAlignment.spaceBetween,
                              crossAxisAlignment: WrapCrossAlignment.center,
                              spacing: Space.s,
                              runSpacing: Space.xs,
                              children: [
                                Row(
                                  mainAxisSize: MainAxisSize.min,
                                  crossAxisAlignment: CrossAxisAlignment.baseline,
                                  textBaseline: TextBaseline.alphabetic,
                                  children: [
                                    TweenAnimationBuilder<double>(
                                      tween: Tween(begin: 0, end: words.known),
                                      duration: learningMotion(context, 280),
                                      curve: Curves.easeOutCubic,
                                      builder: (context, v, _) => Text(
                                        '${(v * 100).round()}%',
                                        style: context.text.headlineSmall?.copyWith(
                                          fontWeight: FontWeight.w800,
                                          color: color,
                                          fontFeatures: const [FontFeature.tabularFigures()],
                                        ),
                                      ),
                                    ),
                                    const SizedBox(width: Space.s),
                                    Flexible(
                                      child: Text(
                                        tr('of what is said you know'),
                                        style: context.text.bodySmall?.copyWith(
                                          color: colors.onSurfaceVariant,
                                        ),
                                      ),
                                    ),
                                  ],
                                ),
                                StateChip(label, color: color),
                              ],
                            ),
                          ),
                        ),
                        const SizedBox(height: Space.s),
                        ExcludeSemantics(
                          child: ClipRRect(
                            borderRadius: BorderRadius.circular(Radii.xs),
                            child: LinearProgressIndicator(
                              value: words.known.clamp(0.0, 1.0),
                              minHeight: 5,
                              color: color,
                              backgroundColor: colors.surfaceContainerHighest,
                            ),
                          ),
                        ),
                        const SizedBox(height: Space.m),
                        _WordMix(words: words),
                        const SizedBox(height: Space.s),
                        Text(
                          tr(
                            '{0} different words, {1} new to you · {2} lines with just one new word',
                            [words.words, words.newWords, words.oneNew.length],
                          ),
                          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                        ),
                        if (words.pace case final pace? when pace.rate > 0) ...[
                          const SizedBox(height: Space.xs),
                          Text(
                            [
                              tr('About {0} new words a minute', [pace.newPerMinute.round()]),
                              if (pace.fast(words.language)) tr('Fast speech'),
                              if (pace.hardestAt case final at?)
                                tr('Hardest from {0}', [_clock(at)]),
                            ].join(' · '),
                            style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                          ),
                        ],
                        if (words.language.isNotEmpty &&
                            LevelScale.of(words.language) != null &&
                            learning.levelIn(words.language) == null) ...[
                          const SizedBox(height: Space.xs),
                          Align(
                            alignment: AlignmentDirectional.centerStart,
                            child: LearningFocusFrame(
                              child: TextButton.icon(
                                style: TextButton.styleFrom(
                                  padding: EdgeInsets.zero,
                                  visualDensity: VisualDensity.compact,
                                ),
                                onPressed: () => unawaited(
                                  words.language == 'en'
                                      ? _pickEnglishLevel(context, learning)
                                      : pickLanguageLevel(context, learning, words.language),
                                ),
                                icon: Icon(AppIcons.graduationCap, size: 16),
                                label: Text(tr('Set your level for a truer picture')),
                              ),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
                if (words.often.isNotEmpty) ...[
                  const SizedBox(height: Space.m),
                  Semantics(
                    header: true,
                    child: Text(
                      tr('Learn these first: the new words said most'),
                      style: context.text.labelMedium?.copyWith(color: colors.onSurfaceVariant),
                    ),
                  ),
                  const SizedBox(height: Space.s),
                  _Panel(
                    child: Column(
                      children: [
                        for (final (index, (token, count)) in words.often.indexed) ...[
                          if (index > 0) Divider(height: 1, color: colors.outlineVariant),
                          _VideoWordRow(
                            token: token,
                            count: count,
                            learning: known.learning(token),
                            onTap: () => unawaited(
                              showWordCard(
                                context,
                                controller,
                                token,
                                sentence: _lineWith(lines, token),
                              ),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ],
              ],
            ),
          );
        },
      ),
    );
  }
}

/// A new word of the video: how often it is said, and whether it is
/// already being learnt; a tap opens its card.
class _VideoWordRow extends StatelessWidget {
  const _VideoWordRow({
    required this.token,
    required this.count,
    required this.learning,
    required this.onTap,
  });

  final WordToken token;
  final int count;
  final bool learning;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final status = learning ? tr('Being learnt') : tr('New word');
    final chipColor = learning ? LearningStyle.learning(colors) : LearningStyle.unknown(colors);

    return LearningFocusFrame(
      child: Semantics(
        button: true,
        label: '${token.text}, ×$count, $status',
        child: InkWell(
          borderRadius: context.controlRadius,
          onTap: onTap,
          child: ConstrainedBox(
            constraints: BoxConstraints(minHeight: tv ? 52 : 42),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
              child: Row(
                children: [
                  Expanded(
                    child: Text.rich(
                      TextSpan(
                        children: [
                          TextSpan(
                            text: token.text,
                            style: (tv ? context.text.titleSmall : context.text.bodyMedium)
                                ?.copyWith(fontWeight: FontWeight.w600),
                          ),
                          TextSpan(
                            text: '  ×$count',
                            style: context.text.bodySmall?.copyWith(
                              color: colors.onSurfaceVariant,
                              fontFeatures: const [FontFeature.tabularFigures()],
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(width: Space.s),
                  StateChip(status, color: chipColor),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// The first line saying [token], for its word card.
String _lineWith(List<SubtitleCue> lines, WordToken token) =>
    lines.firstWhere((l) => l.text.contains(token.text), orElse: () => lines.first).text;

/// 生词 / 在学 / 已会: the video's different words as one bar in three
/// parts, with a wrapping legend that never overflows at 200% text scale.
class _WordMix extends StatelessWidget {
  const _WordMix({required this.words});

  final VideoWords words;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final known = math.max(0, words.words - words.newWords);
    final parts = [
      (tr('New word'), words.freshWords, LearningStyle.unknown(colors).withValues(alpha: 0.75)),
      (tr('Being learnt'), words.learningWords, LearningStyle.learning(colors)),
      (tr('Learnt'), known, colors.onSurface.withValues(alpha: 0.16)),
    ];
    final total = math.max(1, parts.fold(0, (sum, p) => sum + p.$2));

    return Semantics(
      label: [for (final (label, n, _) in parts) '$n $label'].join(', '),
      child: ExcludeSemantics(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            TweenAnimationBuilder<double>(
              tween: Tween(begin: 0, end: 1),
              duration: learningMotion(context, 260),
              curve: Curves.easeOutCubic,
              builder: (context, grown, _) => ClipRRect(
                borderRadius: BorderRadius.circular(Radii.s),
                child: SizedBox(
                  height: 8,
                  child: Row(
                    children: [
                      for (final (i, (_, n, color)) in parts.indexed)
                        if (n > 0)
                          Expanded(
                            flex: math.max(1, (n * 1000 * (i == 2 ? 1 : grown) / total).round()),
                            child: Container(
                              margin: EdgeInsetsDirectional.only(end: i < 2 ? Space.xxs : 0),
                              color: color,
                            ),
                          ),
                    ],
                  ),
                ),
              ),
            ),
            const SizedBox(height: Space.s),
            Wrap(
              spacing: Space.m,
              runSpacing: Space.xs,
              children: [
                for (final (label, n, color) in parts)
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Container(
                        width: 8,
                        height: 8,
                        decoration: BoxDecoration(
                          color: color,
                          borderRadius: BorderRadius.circular(Radii.xs),
                        ),
                      ),
                      const SizedBox(width: Space.xs + Space.xxs),
                      Text.rich(
                        TextSpan(
                          children: [
                            TextSpan(
                              text: '$n ',
                              style: const TextStyle(
                                fontWeight: FontWeight.w700,
                                fontFeatures: [FontFeature.tabularFigures()],
                              ),
                            ),
                            TextSpan(text: label, style: TextStyle(color: colors.onSurfaceVariant)),
                          ],
                        ),
                        style: context.text.labelMedium,
                      ),
                    ],
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// 本视频重点字幕: the few lines most worth studying closely (key_lines.rs),
/// each to jump to or loop; below, the whole subtitle list.
class _DrawerKeyLines extends StatelessWidget {
  const _DrawerKeyLines({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final colors = context.colors;
    final player = controller.player;
    final listButton = player == null
        ? null
        : Align(
            alignment: AlignmentDirectional.centerStart,
            child: LearningFocusFrame(
              child: TextButton.icon(
                onPressed: () => unawaited(showSubtitleList(context, controller, player)),
                icon: Icon(AppIcons.listDashes, size: 16),
                label: Text(tr('All subtitle lines')),
              ),
            ),
          );
    if (!learning.unlocked) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _Panel(
            child: Padding(
              padding: const EdgeInsets.all(Space.m),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Padding(
                    padding: const EdgeInsets.only(top: Space.xxs),
                    child: Icon(AppIcons.lock, size: 16, color: colors.onSurfaceVariant),
                  ),
                  const SizedBox(width: Space.s),
                  Expanded(
                    child: Text(
                      tr('The key lines of each video come with the learning pack'),
                      style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                    ),
                  ),
                ],
              ),
            ),
          ),
          if (listButton != null) ...[const SizedBox(height: Space.xs), listButton],
        ],
      );
    }
    final known = knownWordsOf(learning.book!);
    final lines = controller.learningLines;
    return ListenableBuilder(
      listenable: known,
      builder: (context, _) => FutureBuilder<VideoWords?>(
        future: _videoWordsFor(controller, known),
        builder: (context, snapshot) {
          final words = snapshot.data;
          if (words == null && snapshot.connectionState != ConnectionState.done) {
            return const LinearProgressIndicator(minHeight: 2);
          }
          final picks = [
            for (final i in words?.keyLines ?? const <int>[])
              if (i < lines.length) lines[i],
          ];
          final position = player?.state.position ?? Duration.zero;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                tr(
                  'Picked for you: one new word among words you know, in a line short enough to say along.',
                ),
                style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
              ),
              const SizedBox(height: Space.s),
              if (picks.isEmpty)
                Text(
                  tr('No line stands out yet.'),
                  style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                )
              else
                for (final (i, line) in picks.indexed) ...[
                  if (i > 0) const SizedBox(height: Space.s),
                  Entrance(
                    scale: 0.98,
                    child: _KeyLineRow(
                      line: line,
                      now: position >= line.start && position < line.end,
                      known: known,
                      learning: learning,
                      onTap: () => unawaited(controller.seek(lineStart(line))),
                      onLoop: () async {
                        await controller.seek(lineStart(line));
                        await controller.toggleLineLoop();
                      },
                    ),
                  ),
                ],
              const SizedBox(height: Space.s),
              if (listButton != null) listButton,
            ],
          );
        },
      ),
    );
  }
}

/// One key line: when it is said, the line with its new and learnt
/// words marked as in the subtitles, and a loop button.
class _KeyLineRow extends StatelessWidget {
  const _KeyLineRow({
    required this.line,
    required this.now,
    required this.known,
    required this.learning,
    required this.onTap,
    required this.onLoop,
  });

  final SubtitleCue line;
  final bool now;
  final KnownWords known;
  final Learning learning;
  final VoidCallback onTap;
  final VoidCallback onLoop;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final stackStamp = textGrowth(context) > 1.45;
    final cleanLine = line.text.replaceAll('\n', ' ');
    final base = (tv ? context.text.bodyLarge : context.text.bodyMedium)!;
    final tokens = learning.wordsOf(cleanLine);
    // The line's words asked about in one call, not one a word.
    final below = tokens == null ? null : Map.fromIterables(tokens, learning.belowLevelAll(tokens));
    final spans = tokens == null
        ? [TextSpan(text: cleanLine)]
        : [
            for (final t in tokens)
              if (!t.isWord || !KnownWords.counts(t) || known.knows(t) || below![t]!)
                TextSpan(text: t.text)
              else if (known.learning(t))
                TextSpan(
                  text: t.text,
                  style: TextStyle(
                    color: LearningStyle.learning(colors),
                    fontWeight: FontWeight.w600,
                  ),
                )
              else
                TextSpan(
                  text: t.text,
                  style: TextStyle(
                    fontWeight: FontWeight.w600,
                    decoration: TextDecoration.underline,
                    decorationStyle: TextDecorationStyle.dotted,
                    decorationColor: LearningStyle.unknown(colors),
                  ),
                ),
          ];

    final stamp = Text(
      studyClock(line.start),
      style: context.text.labelSmall?.copyWith(
        color: colors.onSurfaceVariant,
        fontFeatures: const [FontFeature.tabularFigures()],
      ),
    );

    final loopButton = LearningFocusFrame(
      child: IconButton(
        tooltip: tr('Loop this line'),
        visualDensity: tv ? VisualDensity.standard : VisualDensity.compact,
        iconSize: tv ? 20 : 16,
        onPressed: onLoop,
        icon: Icon(AppIcons.repeatOnce),
      ),
    );

    return LearningFocusFrame(
      radius: context.cardRadius,
      child: Material(
        color: now ? colors.primary.withValues(alpha: 0.08) : colors.surfaceContainerLow,
        shape: RoundedRectangleBorder(
          borderRadius: context.cardRadius,
          side: BorderSide(
            color: now ? colors.primary.withValues(alpha: 0.6) : colors.outlineVariant,
          ),
        ),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(Space.m, Space.s, Space.xs, Space.s),
            child: stackStamp
                ? Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        children: [
                          stamp,
                          const Spacer(),
                          loopButton,
                        ],
                      ),
                      const SizedBox(height: Space.xs),
                      Text.rich(TextSpan(children: spans), style: base),
                    ],
                  )
                : Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Padding(padding: const EdgeInsets.only(top: Space.xxs), child: stamp),
                      const SizedBox(width: Space.s),
                      Expanded(child: Text.rich(TextSpan(children: spans), style: base)),
                      loopButton,
                    ],
                  ),
          ),
        ),
      ),
    );
  }
}

/// Under the four steps: the first few new words of the video (tappable for
/// quick lookup) and its first key lines, each linking to its full tab.
class _StudyPreview extends StatelessWidget {
  const _StudyPreview({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final learning = controller.learning;
    final known = knownWordsOf(learning.book!);
    final lines = controller.learningLines;
    final colors = context.colors;
    final tv = LearningDevice.tv;

    Widget head(String title, LearningDrawerTab tab) => Row(
          children: [
            Expanded(
              child: Semantics(
                header: true,
                child: Text(
                  title,
                  style: (tv ? context.text.titleMedium : context.text.titleSmall)?.copyWith(
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
            ),
            LearningFocusFrame(
              child: TextButton(
                style: TextButton.styleFrom(
                  visualDensity: VisualDensity.compact,
                  foregroundColor: colors.onSurfaceVariant,
                  padding: const EdgeInsets.symmetric(horizontal: Space.xs),
                ),
                onPressed: () => LearningDrawer.showTab(context, tab),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(tr('See more')),
                    const SizedBox(width: Space.xxs),
                    Icon(AppIcons.caretRight, size: 12),
                  ],
                ),
              ),
            ),
          ],
        );

    return ListenableBuilder(
      listenable: known,
      builder: (context, _) => FutureBuilder<VideoWords?>(
        future: _videoWordsFor(controller, known),
        builder: (context, snapshot) {
          final words = snapshot.data;
          if (words == null) return const SizedBox.shrink();
          final picks = [
            for (final i in words.keyLines.take(2))
              if (i < lines.length) lines[i],
          ];
          final position = controller.player?.state.position ?? Duration.zero;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (words.often.isNotEmpty) ...[
                head(tr('Words in this video ({0})', [words.newWords]), LearningDrawerTab.words),
                const SizedBox(height: Space.xs),
                _Panel(
                  child: Column(
                    children: [
                      for (final (i, (token, times)) in words.often.take(3).indexed) ...[
                        if (i > 0) Divider(height: 1, color: colors.outlineVariant),
                        LearningFocusFrame(
                          child: InkWell(
                            onTap: () => unawaited(
                              showWordCard(
                                context,
                                controller,
                                token,
                                sentence: _lineWith(lines, token),
                              ),
                            ),
                            child: ConstrainedBox(
                              constraints: BoxConstraints(minHeight: tv ? 52 : 42),
                              child: Padding(
                                padding: const EdgeInsets.symmetric(
                                  horizontal: Space.m,
                                  vertical: Space.s,
                                ),
                                child: Row(
                                  children: [
                                    ExcludeSemantics(
                                      child: Container(
                                        width: 8,
                                        height: 8,
                                        decoration: BoxDecoration(
                                          shape: BoxShape.circle,
                                          color: known.learning(token)
                                              ? LearningStyle.learning(colors)
                                              : learning.isHard(token)
                                                  ? LearningStyle.hard(colors)
                                                  : null,
                                          border: known.learning(token) || learning.isHard(token)
                                              ? null
                                              : Border.all(
                                                  color: LearningStyle.unknown(colors),
                                                  width: 1.5,
                                                ),
                                        ),
                                      ),
                                    ),
                                    const SizedBox(width: Space.s),
                                    Expanded(
                                      child: Text.rich(
                                        TextSpan(
                                          children: [
                                            TextSpan(
                                              text: token.text,
                                              style: const TextStyle(fontWeight: FontWeight.w700),
                                            ),
                                            TextSpan(
                                              text: '  ×$times',
                                              style: context.text.bodySmall?.copyWith(
                                                color: colors.onSurfaceVariant,
                                                fontFeatures: const [FontFeature.tabularFigures()],
                                              ),
                                            ),
                                          ],
                                        ),
                                      ),
                                    ),
                                    const SizedBox(width: Space.s),
                                    known.learning(token)
                                        ? StateChip(
                                            tr('Being learnt'),
                                            color: LearningStyle.learning(colors),
                                          )
                                        : learning.isHard(token)
                                            ? StateChip(
                                                tr('Above your level'),
                                                color: LearningStyle.hard(colors),
                                              )
                                            : StateChip(
                                                tr('New word'),
                                                color: LearningStyle.unknown(colors),
                                              ),
                                  ],
                                ),
                              ),
                            ),
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
              ],
              if (picks.isNotEmpty) ...[
                const SizedBox(height: Space.l),
                head(tr('Key lines ({0})', [words.keyLines.length]), LearningDrawerTab.lines),
                const SizedBox(height: Space.xs),
                for (final (i, line) in picks.indexed) ...[
                  if (i > 0) const SizedBox(height: Space.s),
                  _KeyLineRow(
                    line: line,
                    now: position >= line.start && position < line.end,
                    known: known,
                    learning: learning,
                    onTap: () => unawaited(controller.seek(lineStart(line))),
                    onLoop: () async {
                      await controller.seek(lineStart(line));
                      await controller.toggleLineLoop();
                    },
                  ),
                ],
              ],
            ],
          );
        },
      ),
    );
  }
}

/// A time in a video as 3:05 or 1:02:05.
String _clock(Duration d) {
  final s = d.inSeconds;
  final m = (s ~/ 60) % 60;
  final h = s ~/ 3600;
  final ss = (s % 60).toString().padLeft(2, '0');
  return h > 0 ? '$h:${m.toString().padLeft(2, '0')}:$ss' : '$m:$ss';
}
