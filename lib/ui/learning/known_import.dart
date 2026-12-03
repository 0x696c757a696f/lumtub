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
  await showPanel<void>(
    context,
    (context) => _KnownImportDialog(known: knownWordsOf(book), book: book),
  );
}

class _KnownImportDialog extends StatefulWidget {
  const _KnownImportDialog({required this.known, required this.book});

  final KnownWords known;
  final VocabularyBook book;

  @override
  State<_KnownImportDialog> createState() => _KnownImportDialogState();
}

class _KnownImportDialogState extends State<_KnownImportDialog> {
  // AnkiConnect listens on the computer Anki runs on; phones and TVs have none.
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
          'Anki did not answer. Open Anki with the AnkiConnect add-on (code 2055492159), or use a word list instead.',
        )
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
        final deck = _deck;
        final field = _field;
        if (deck == null) return;
        final texts = await _anki.studiedFields(deck, field: field ?? '', mature: _mature);
        words = await WordImport.ofFields(texts, language);
      } else {
        final file = await openFile(
          acceptedTypeGroups: [
            XTypeGroup(label: tr('Word list'), extensions: const ['txt', 'csv', 'tsv']),
          ],
        );
        if (file == null) return;
        if (await file.length() > _maxListBytes) {
          setState(
            () => _error = tr(
              'That file is too large for a word list (over {0} MB)',
              [_maxListBytes >> 20],
            ),
          );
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
        setState(
          () => _error = _source == _KnownSource.anki
              ? tr('No studied words were found in this deck.')
              : tr('No words were found in this file.'),
        );
        return;
      }
      final added = await widget.known.importWords(language, words);
      unawaited(
        learningLogOf(widget.book).add(
          LearningLogKind.knownWords,
          words.length,
          detail: _source == _KnownSource.anki ? 'Anki · ${_deck ?? ''}' : language,
        ),
      );
      logInfo('Imported ${words.length} known words ($added new) for $language');
      navigator.pop();
      messenger?.showSnackBar(
        SnackBar(
          content: Text(tr('{0} words marked as known ({1} read)', [added, words.length])),
        ),
      );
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
    ScaffoldMessenger.maybeOf(context)?.showSnackBar(
      SnackBar(content: Text(tr('{0} imported words removed', [count]))),
    );
  }

  Future<void> _pickStringModal({
    required String title,
    required String? current,
    required List<String> values,
    required String Function(String) name,
    required ValueChanged<String> onPicked,
  }) async {
    if (values.isEmpty) return;
    if (LearningDevice.tv) {
      final picked = await showAppDialog<_ModalChoice<String>>(
        context: context,
        builder: (context) => _LearningTvOptionDialog<String>(
          title: title,
          current: current ?? values.first,
          values: values,
          label: name,
        ),
      );
      if (picked != null) onPicked(picked.value);
      return;
    }

    final picked = await pickFromSheet<_ModalChoice<String>>(
      context,
      [
        for (final v in values)
          (value: _ModalChoice<String>(v), icon: null, label: name(v), selected: v == current),
      ],
      title: title,
    );
    if (picked != null) onPicked(picked.value);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);
    final small = context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant);
    final anki = _source == _KnownSource.anki;
    final ready = !_busy && (!anki || (_deck != null && _error == null));

    Widget selectField({
      required String label,
      required String? value,
      required List<String> values,
      required String Function(String) name,
      required ValueChanged<String> onChanged,
    }) {
      if (tv || phone) {
        final shown = value == null ? '' : name(value);
        return _row(
          label,
          LearningFocusFrame(
            child: Semantics(
              button: true,
              label: '$label: $shown',
              child: Material(
                color: colors.surfaceContainerLow,
                shape: RoundedRectangleBorder(
                  borderRadius: context.controlRadius,
                  side: BorderSide(color: colors.outlineVariant),
                ),
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: _busy
                      ? null
                      : () => unawaited(
                            _pickStringModal(
                              title: label,
                              current: value,
                              values: values,
                              name: name,
                              onPicked: onChanged,
                            ),
                          ),
                  child: ConstrainedBox(
                    constraints: BoxConstraints(minHeight: tv ? 52 : 44),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
                      child: Row(
                        children: [
                          Expanded(
                            child: Text(
                              shown,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: tv ? context.text.titleSmall : context.text.bodyMedium,
                            ),
                          ),
                          Icon(AppIcons.caretDown, size: 16, color: colors.onSurfaceVariant),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      }

      return _row(
        label,
        InputDecorator(
          decoration: const InputDecoration(
            contentPadding: EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.xs),
          ),
          child: DropdownButtonHideUnderline(
            child: DropdownButton<String>(
              value: value,
              isExpanded: true,
              isDense: true,
              onChanged: _busy
                  ? null
                  : (v) {
                      if (v != null) onChanged(v);
                    },
              items: [
                for (final v in values)
                  DropdownMenuItem(
                    value: v,
                    child: Text(name(v), overflow: TextOverflow.ellipsis),
                  ),
              ],
            ),
          ),
        ),
      );
    }

    final languages = [for (final pack in DictionaryPack.values) pack.language];
    String languageLabel(String code) =>
        _packLanguage(DictionaryPack.values.firstWhere((p) => p.language == code));

    return PanelDialog(
      title: Text(tr('Import known words')),
      scrollable: true,
      content: FocusTraversalGroup(
        policy: ReadingOrderTraversalPolicy(),
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: dialogWidth(context, 460)),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                tr(
                  'Words you know lose their reading above the subtitles and count toward how hard a video is. Only the words are read; nothing is sent anywhere.',
                ),
                style: small,
              ),
              const SizedBox(height: Space.m),
              selectField(
                label: tr('Language'),
                value: _language,
                values: languages,
                name: languageLabel,
                onChanged: (v) => setState(() => _language = v),
              ),
              if (_ankiHere) ...[
                const SizedBox(height: Space.m),
                Wrap(
                  spacing: Space.s,
                  runSpacing: Space.s,
                  children: [
                    _LearningFilterPill(
                      icon: AppIcons.cards,
                      label: tr('From Anki'),
                      selected: _source == _KnownSource.anki,
                      onTap: () {
                        if (_busy || _source == _KnownSource.anki) return;
                        setState(() {
                          _source = _KnownSource.anki;
                          _error = null;
                        });
                        if (_decks == null) unawaited(_loadDecks());
                      },
                    ),
                    _LearningFilterPill(
                      icon: AppIcons.fileArrowUp,
                      label: tr('From a word list'),
                      selected: _source == _KnownSource.file,
                      onTap: () {
                        if (_busy || _source == _KnownSource.file) return;
                        setState(() {
                          _source = _KnownSource.file;
                          _error = null;
                        });
                      },
                    ),
                  ],
                ),
              ],
              const SizedBox(height: Space.m),
              if (anki) ...[
                if (_decks != null) ...[
                  selectField(
                    label: tr('Deck'),
                    value: _deck,
                    values: _decks!,
                    name: (d) => d,
                    onChanged: (v) {
                      setState(() => _deck = v);
                      unawaited(_loadFields());
                    },
                  ),
                  if (_fields.isNotEmpty) ...[
                    const SizedBox(height: Space.s),
                    selectField(
                      label: tr('Field with the word'),
                      value: _field,
                      values: _fields,
                      name: (f) => f,
                      onChanged: (v) => setState(() => _field = v),
                    ),
                  ],
                  const SizedBox(height: Space.xs),
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: Text(tr('Only mature cards')),
                    subtitle: Text(
                      tr(
                        'Cards shown at least three weeks apart; otherwise every card already studied',
                      ),
                    ),
                    value: _mature,
                    onChanged: _busy ? null : (on) => setState(() => _mature = on),
                  ),
                ],
              ] else
                DecoratedBox(
                  decoration: BoxDecoration(
                    color: colors.surfaceContainerLow,
                    borderRadius: context.controlRadius,
                    border: Border.all(color: colors.outlineVariant),
                  ),
                  child: Padding(
                    padding: const EdgeInsets.all(Space.m),
                    child: Text(
                      tr(
                        'A text or CSV file with one word a line, or the first column a word, such as Anki’s “Notes in Plain Text” export.',
                      ),
                      style: small,
                    ),
                  ),
                ),
              if (_error != null) ...[
                const SizedBox(height: Space.m),
                ErrorBanner(_error!),
              ],
              if (widget.known.imported > 0) ...[
                const SizedBox(height: Space.m),
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: LearningFocusFrame(
                    child: TextButton.icon(
                      icon: Icon(AppIcons.trash, size: 16),
                      onPressed: _busy ? null : () => unawaited(_forget()),
                      label: Text(tr('Remove the {0} imported words', [widget.known.imported])),
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
      actions: [
        LearningFocusFrame(
          child: TextButton(onPressed: () => Navigator.pop(context), child: Text(tr('Cancel'))),
        ),
        LearningFocusFrame(
          child: FilledButton(
            style: LearningStyle.action(context),
            onPressed: ready ? () => unawaited(_import()) : null,
            child: _busy
                ? const SizedBox(
                    width: 16,
                    height: 16,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : Text(anki ? tr('Import') : tr('Choose a file…')),
          ),
        ),
      ],
    );
  }

  // The label above its field so enlarged text scales stay readable.
  Widget _row(String label, Widget field) => Padding(
        padding: const EdgeInsets.only(top: Space.xs),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(label, style: context.text.labelMedium),
            const SizedBox(height: Space.xs),
            field,
          ],
        ),
      );
}
