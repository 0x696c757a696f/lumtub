part of 'learning_page.dart';

/// Where known words are brought in from.
enum _KnownSource { anki, file }

/// 导入已会的词: words the learner already knows, from an Anki deck they
/// studied (through AnkiConnect) or a word list, so the subtitles stop
/// marking them and a video's difficulty counts them. Only words come in;
/// nothing goes out to Anki. A learning pack feature, as known words are.
Future<void> importKnownWords(BuildContext context, AppController controller) async {
  final learning = controller.learning;
  final book = learning.book;
  if (book == null) return;
  if (!learning.unlocked) return showLearningLocked(context, learning);
  await showDialog<void>(
      context: context,
      builder: (context) => _KnownImportDialog(known: knownWordsOf(book), book: book));
}

class _KnownImportDialog extends StatefulWidget {
  const _KnownImportDialog({required this.known, required this.book});
  final KnownWords known;
  final VocabularyBook book;

  @override
  State<_KnownImportDialog> createState() => _KnownImportDialogState();
}

class _KnownImportDialogState extends State<_KnownImportDialog> {
  // AnkiConnect listens on the computer Anki runs on; phones have none.
  static final _ankiHere = !Platform.isAndroid && !Platform.isIOS;

  late _KnownSource _source = _ankiHere ? _KnownSource.anki : _KnownSource.file;
  late String _language = _likelyLanguage();
  final _anki = AnkiConnect();
  List<String>? _decks;
  String? _deck;
  List<String> _fields = const [];
  String? _field;
  bool _mature = false;
  bool _busy = false;
  String? _error;

  /// The language most words in the book are in, else English.
  String _likelyLanguage() {
    final counts = <String, int>{};
    for (final word in widget.book.words.take(200)) {
      counts.update(word.language, (n) => n + 1, ifAbsent: () => 1);
    }
    final known = {for (final pack in DictionaryPack.values) pack.language};
    final top = counts.entries.where((e) => known.contains(e.key)).toList()
      ..sort((a, b) => b.value.compareTo(a.value));
    return top.firstOrNull?.key ?? 'en';
  }

  @override
  void initState() {
    super.initState();
    if (_source == _KnownSource.anki) unawaited(_loadDecks());
  }

  @override
  void dispose() {
    _anki.close();
    super.dispose();
  }

  Future<void> _loadDecks() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final decks = await _anki.decks();
      if (!mounted) return;
      setState(() {
        _decks = decks;
        _deck = decks.where((d) => d != AnkiCard.deckName).firstOrNull ?? decks.firstOrNull;
      });
      await _loadFields();
    } on AnkiException catch (e) {
      logWarn('Could not read the decks of Anki: $e');
      if (mounted) setState(() => _error = _ankiError(e));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _loadFields() async {
    final deck = _deck;
    if (deck == null) return;
    try {
      final fields = await _anki.fieldsOf(deck);
      if (!mounted || deck != _deck) return;
      setState(() {
        _fields = fields;
        _field = fields.firstOrNull;
      });
    } on AnkiException catch (e) {
      if (mounted) setState(() => _error = _ankiError(e));
    }
  }

  static String _ankiError(AnkiException e) => e.notRunning
      ? tr(
          'Anki did not answer. Open Anki with the AnkiConnect add-on (code 2055492159), or use a word list instead.')
      : tr('Anki said: {0}', [e.detail]);

  Future<void> _import() async {
    final messenger = ScaffoldMessenger.maybeOf(context);
    final navigator = Navigator.of(context);
    final language = _language;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final List<String>? words;
      if (_source == _KnownSource.anki) {
        final deck = _deck, field = _field;
        if (deck == null) return;
        final texts = await _anki.studiedFields(deck, field: field ?? '', mature: _mature);
        words = await WordImport.ofFields(texts, language);
      } else {
        final file = await openFile(acceptedTypeGroups: [
          XTypeGroup(label: tr('Word list'), extensions: const ['txt', 'csv', 'tsv'])
        ]);
        if (file == null) return;
        if (await file.length() > _maxListBytes) {
          setState(() => _error =
              tr('That file is too large for a word list (over {0} MB)', [_maxListBytes >> 20]));
          return;
        }
        final text = utf8.decode(await file.readAsBytes(), allowMalformed: true);
        words = await WordImport.ofList(text, language);
      }
      if (words == null) {
        setState(() => _error = NativeCore.missingMessage);
        return;
      }
      if (words.isEmpty) {
        setState(() => _error = _source == _KnownSource.anki
            ? tr('No studied words were found in this deck.')
            : tr('No words were found in this file.'));
        return;
      }
      final added = await widget.known.importWords(language, words);
      unawaited(learningLogOf(widget.book).add(LearningLogKind.knownWords, words.length,
          detail: _source == _KnownSource.anki ? 'Anki · ${_deck ?? ''}' : language));
      logInfo('Imported ${words.length} known words ($added new) for $language');
      navigator.pop();
      messenger?.showSnackBar(SnackBar(
          content: Text(tr('{0} words marked as known ({1} read)', [added, words.length]))));
    } on AnkiException catch (e) {
      logWarn('Could not read the words from Anki: $e');
      if (mounted) setState(() => _error = _ankiError(e));
    } catch (e) {
      logWarn('Could not import the known words: $e');
      if (mounted) setState(() => _error = tr('Could not open the file'));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  static const _maxListBytes = 32 << 20;

  Future<void> _forget() async {
    final count = widget.known.imported;
    await widget.known.forgetImported();
    if (!mounted) return;
    setState(() {});
    ScaffoldMessenger.maybeOf(context)
        ?.showSnackBar(SnackBar(content: Text(tr('{0} imported words removed', [count]))));
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final small = theme.textTheme.bodySmall?.copyWith(color: theme.colorScheme.onSurfaceVariant);
    final anki = _source == _KnownSource.anki;
    final ready = !_busy && (!anki || (_deck != null && _error == null));
    return AlertDialog(
      title: Text(tr('Import known words')),
      content: SizedBox(
        width: 440,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                  tr('Words you know lose their reading above the subtitles and count toward how hard a video is. Only the words are read; nothing is sent anywhere.'),
                  style: small),
              const SizedBox(height: Space.m),
              _row(
                tr('Language'),
                DropdownButton<String>(
                  value: _language,
                  isExpanded: true,
                  onChanged: _busy ? null : (v) => setState(() => _language = v ?? _language),
                  items: [
                    for (final pack in DictionaryPack.values)
                      DropdownMenuItem(value: pack.language, child: Text(_packLanguage(pack))),
                  ],
                ),
              ),
              if (_ankiHere) ...[
                const SizedBox(height: Space.s),
                SegmentedButton<_KnownSource>(
                  showSelectedIcon: false,
                  segments: [
                    ButtonSegment(
                        value: _KnownSource.anki,
                        icon: Icon(AppIcons.cards, size: 18),
                        label: Text(tr('From Anki'))),
                    ButtonSegment(
                        value: _KnownSource.file,
                        icon: Icon(AppIcons.fileArrowUp, size: 18),
                        label: Text(tr('From a word list'))),
                  ],
                  selected: {_source},
                  onSelectionChanged: _busy
                      ? null
                      : (picked) {
                          setState(() {
                            _source = picked.first;
                            _error = null;
                          });
                          if (_source == _KnownSource.anki && _decks == null) {
                            unawaited(_loadDecks());
                          }
                        },
                ),
              ],
              const SizedBox(height: Space.s),
              if (anki) ...[
                if (_decks != null) ...[
                  _row(
                    tr('Deck'),
                    DropdownButton<String>(
                      value: _deck,
                      isExpanded: true,
                      onChanged: _busy
                          ? null
                          : (v) {
                              setState(() => _deck = v);
                              unawaited(_loadFields());
                            },
                      items: [
                        for (final deck in _decks!)
                          DropdownMenuItem(
                              value: deck, child: Text(deck, overflow: TextOverflow.ellipsis)),
                      ],
                    ),
                  ),
                  if (_fields.isNotEmpty)
                    _row(
                      tr('Field with the word'),
                      DropdownButton<String>(
                        value: _field,
                        isExpanded: true,
                        onChanged: _busy ? null : (v) => setState(() => _field = v),
                        items: [
                          for (final field in _fields)
                            DropdownMenuItem(value: field, child: Text(field)),
                        ],
                      ),
                    ),
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: Text(tr('Only mature cards')),
                    subtitle: Text(tr(
                        'Cards shown at least three weeks apart; otherwise every card already studied')),
                    value: _mature,
                    onChanged: _busy ? null : (on) => setState(() => _mature = on),
                  ),
                ],
              ] else
                Text(
                    tr('A text or CSV file with one word a line, or the first column a word, such as Anki’s “Notes in Plain Text” export.'),
                    style: small),
              if (_error != null) ...[
                const SizedBox(height: Space.s),
                Text(_error!, style: small?.copyWith(color: theme.colorScheme.error)),
              ],
              if (widget.known.imported > 0) ...[
                const SizedBox(height: Space.s),
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: TextButton(
                    onPressed: _busy ? null : () => unawaited(_forget()),
                    child: Text(tr('Remove the {0} imported words', [widget.known.imported])),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
        FilledButton(
          onPressed: ready ? () => unawaited(_import()) : null,
          child: _busy
              ? const SizedBox(
                  width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2))
              : Text(anki ? tr('Import') : tr('Choose a file…')),
        ),
      ],
    );
  }

  // The label above its field, so a large text size still fits.
  Widget _row(String label, Widget field) => Padding(
        padding: const EdgeInsets.only(top: Space.xs),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Text(label, style: Theme.of(context).textTheme.labelMedium),
          field,
        ]),
      );
}
