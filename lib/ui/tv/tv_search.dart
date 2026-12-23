import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../l10n/l10n.dart';
import '../app_icons.dart';
import '../close_route.dart';
import '../motion.dart';
import '../theme.dart';
import 'tv_layout.dart';
import 'tv_press.dart';

/// Opens search as a TV app does: a page with a keyboard to walk with the
/// arrows, recent searches and YouTube's suggestions beside it, and a key
/// that brings up the system's keyboard, whose microphone does voice
/// search on Android TV. Typing with a remote takes many presses, so every
/// letter typed refreshes the suggestions, and one OK on a suggestion
/// searches. [onSubmit] gets the words to search for.
Future<void> showTvSearch(BuildContext context, AppController app, TextEditingController text,
        {required ValueChanged<String> onSubmit}) =>
    Navigator.of(context).push(PageRouteBuilder<void>(
      transitionDuration: Motion.of(Ease.move),
      reverseTransitionDuration: Motion.of(Ease.fade),
      pageBuilder: (context, _, __) => TvSearchPage(app: app, text: text, onSubmit: onSubmit),
      transitionsBuilder: (context, animation, _, child) => FadeTransition(
          opacity: CurvedAnimation(parent: animation, curve: Ease.out), child: child),
    ));

class TvSearchPage extends StatefulWidget {
  const TvSearchPage({super.key, required this.app, required this.text, required this.onSubmit});
  final AppController app;
  final TextEditingController text;
  final ValueChanged<String> onSubmit;

  @override
  State<TvSearchPage> createState() => _TvSearchPageState();
}

/// One suggestion row: a search made before, or one YouTube offers.
typedef _Suggestion = ({String text, bool recent});

class _TvSearchPageState extends State<TvSearchPage> {
  static const _keys = 'abcdefghijklmnopqrstuvwxyz1234567890';
  static const _columns = 9;

  final _field = FocusNode(debugLabel: 'tv search field', skipTraversal: true);
  final _firstKey = FocusNode(debugLabel: 'tv search a');
  List<_Suggestion> _suggestions = const [];

  /// Counts the lookups, so a slow answer for older text is dropped.
  int _asked = 0;
  Timer? _pause;

  TextEditingController get _text => widget.text;

  @override
  void initState() {
    super.initState();
    _text.addListener(_changed);
    unawaited(_suggest());
  }

  @override
  void dispose() {
    _pause?.cancel();
    _text.removeListener(_changed);
    _field.dispose();
    _firstKey.dispose();
    super.dispose();
  }

  void _changed() {
    _pause?.cancel();
    // Waits for the remote to rest a moment before asking YouTube.
    _pause = Timer(const Duration(milliseconds: 250), () => unawaited(_suggest()));
  }

  Future<void> _suggest() async {
    final asked = ++_asked;
    final app = widget.app;
    final query = _text.text.trim();
    final recent = app.preferences.recordHistory
        ? await app.searchHistory?.items() ?? const <String>[]
        : const <String>[];
    final lower = query.toLowerCase();
    final mine = [
      for (final q in recent)
        if (query.isEmpty || (q.toLowerCase().startsWith(lower) && q != query)) q
    ].take(query.isEmpty ? 8 : 3).toList();
    // Nothing typed leaves the device unless YouTube's suggestions are on.
    final theirs = query.isEmpty || !app.preferences.searchSuggestions
        ? const <String>[]
        : await app.searchSuggestions.forQuery(query);
    if (!mounted || asked != _asked) return;
    setState(() => _suggestions = [
          for (final q in mine) (text: q, recent: true),
          for (final q in theirs)
            if (!mine.contains(q)) (text: q, recent: false),
        ].take(8).toList());
  }

  void _type(String letters) {
    final value = _text.text + letters;
    _text.value =
        TextEditingValue(text: value, selection: TextSelection.collapsed(offset: value.length));
  }

  void _erase() {
    final characters = _text.text.characters;
    if (characters.isEmpty) return;
    final value = characters.skipLast(1).toString();
    _text.value =
        TextEditingValue(text: value, selection: TextSelection.collapsed(offset: value.length));
  }

  void _clear() => _text.clear();

  /// The system's keyboard, with its microphone on Android TV.
  void _systemKeyboard() {
    _field.requestFocus();
    unawaited(SystemChannels.textInput.invokeMethod<void>('TextInput.show'));
  }

  void _search([String? words]) {
    final query = (words ?? _text.text).trim();
    if (query.isEmpty) return;
    if (words != null) _text.text = words;
    closeRoute(context);
    widget.onSubmit(query);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Scaffold(
      body: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          SizedBox(
            width: _columns * TvLayout.focusMin + (_columns - 1) * Space.xs,
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              _QueryField(text: _text, focusNode: _field, onSubmit: _search),
              const SizedBox(height: Space.m),
              FocusTraversalGroup(
                child: Column(children: [
                  for (var row = 0; row < _keys.length ~/ _columns; row++)
                    Padding(
                      padding: const EdgeInsets.only(bottom: Space.xs),
                      child: Row(children: [
                        for (var col = 0; col < _columns; col++) ...[
                          if (col > 0) const SizedBox(width: Space.xs),
                          Expanded(
                            child: _Key(
                              label: _keys[row * _columns + col],
                              autofocus: row == 0 && col == 0,
                              focusNode: row == 0 && col == 0 ? _firstKey : null,
                              onPressed: () => _type(_keys[row * _columns + col]),
                            ),
                          ),
                        ],
                      ]),
                    ),
                  Row(children: [
                    Expanded(
                        flex: 2,
                        child: _Key(
                            icon: AppIcons.arrowsHorizontal,
                            label: tr('Space bar'),
                            onPressed: () => _type(' '))),
                    const SizedBox(width: Space.xs),
                    Expanded(
                        child:
                            _Key(icon: AppIcons.backspace, label: tr('Delete'), onPressed: _erase)),
                    const SizedBox(width: Space.xs),
                    Expanded(child: _Key(icon: AppIcons.x, label: tr('Clear'), onPressed: _clear)),
                  ]),
                  const SizedBox(height: Space.xs),
                  Row(children: [
                    Expanded(
                        child: _Key(
                            icon: AppIcons.microphone,
                            label: tr('Keyboard and voice'),
                            wide: true,
                            onPressed: _systemKeyboard)),
                    const SizedBox(width: Space.xs),
                    Expanded(
                        child: _Key(
                            icon: AppIcons.magnifyingGlass,
                            label: tr('Search'),
                            wide: true,
                            strong: true,
                            onPressed: _search)),
                  ]),
                ]),
              ),
            ]),
          ),
          const SizedBox(width: Space.xxl),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              if (_suggestions.isNotEmpty)
                Text(_text.text.trim().isEmpty ? tr('Recent searches') : tr('Suggestions'),
                    style: context.text.titleMedium?.copyWith(color: colors.onSurfaceVariant)),
              const SizedBox(height: Space.s),
              Expanded(
                child: ListView(children: [
                  for (final s in _suggestions)
                    _SuggestionRow(suggestion: s, onPressed: () => _search(s.text)),
                ]),
              ),
            ]),
          ),
        ]),
      ),
    );
  }
}

/// What is typed so far, large. The field itself takes focus only from
/// the Keyboard and voice key, so the arrows walk the keys, not its text.
class _QueryField extends StatelessWidget {
  const _QueryField({required this.text, required this.focusNode, required this.onSubmit});
  final TextEditingController text;
  final FocusNode focusNode;
  final ValueChanged<String> onSubmit;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return TextField(
      controller: text,
      focusNode: focusNode,
      textInputAction: TextInputAction.search,
      onSubmitted: onSubmit,
      style:
          context.text.titleLarge?.copyWith(fontWeight: FontWeight.w500, color: colors.onSurface),
      decoration: InputDecoration(
        filled: true,
        fillColor: colors.surfaceContainerHigh,
        hintText: tr('Search YouTube'),
        prefixIcon: Icon(AppIcons.magnifyingGlass, size: 22),
        border: OutlineInputBorder(
            borderRadius: BorderRadius.circular(Radii.xl), borderSide: BorderSide.none),
      ),
    );
  }
}

/// A key of the on-screen keyboard. The focused key is the text colour
/// filled, as every focus on the TV is.
class _Key extends StatefulWidget {
  const _Key(
      {required this.label,
      required this.onPressed,
      this.icon,
      this.focusNode,
      this.autofocus = false,
      this.wide = false,
      this.strong = false});
  final String label;
  final IconData? icon;
  final VoidCallback onPressed;
  final FocusNode? focusNode;
  final bool autofocus;

  /// Shows the label beside the icon, not as its name only.
  final bool wide;

  /// The main action: filled even without focus.
  final bool strong;

  @override
  State<_Key> createState() => _KeyState();
}

class _KeyState extends State<_Key> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final lit = _focused || widget.strong;
    final background = _focused
        ? colors.onSurface
        : widget.strong
            ? colors.onSurface.withValues(alpha: 0.85)
            : colors.surfaceContainerHigh;
    final foreground = lit ? colors.surface : colors.onSurface;
    final icon = widget.icon;
    final face = icon == null
        ? Text(widget.label.toUpperCase(),
            style: context.text.titleLarge?.copyWith(color: foreground))
        : widget.wide
            ? Row(mainAxisAlignment: MainAxisAlignment.center, children: [
                Icon(icon, size: 20, color: foreground),
                const SizedBox(width: Space.s),
                Flexible(
                    child: Text(widget.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.labelLarge?.copyWith(color: foreground))),
              ])
            : Icon(icon, size: 22, color: foreground);
    return Semantics(
      button: true,
      label: widget.label,
      excludeSemantics: true,
      onTap: widget.onPressed,
      child: TvPress(
        child: Material(
          color: background,
          borderRadius: BorderRadius.circular(Radii.l),
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            focusNode: widget.focusNode,
            autofocus: widget.autofocus,
            focusColor: Colors.transparent,
            onFocusChange: (focused) => setState(() => _focused = focused),
            onTap: widget.onPressed,
            child: Tooltip(
              message: icon != null && !widget.wide ? widget.label : '',
              child: SizedBox(height: TvLayout.focusMin, child: Center(child: face)),
            ),
          ),
        ),
      ),
    );
  }
}

class _SuggestionRow extends StatefulWidget {
  const _SuggestionRow({required this.suggestion, required this.onPressed});
  final _Suggestion suggestion;
  final VoidCallback onPressed;

  @override
  State<_SuggestionRow> createState() => _SuggestionRowState();
}

class _SuggestionRowState extends State<_SuggestionRow> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final foreground = _focused ? colors.surface : colors.onSurface;
    return Padding(
      padding: const EdgeInsets.only(bottom: Space.xs),
      child: TvPress(
          child: Material(
        color: _focused ? colors.onSurface : Colors.transparent,
        borderRadius: BorderRadius.circular(Radii.l),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          focusColor: Colors.transparent,
          onFocusChange: (focused) => setState(() => _focused = focused),
          onTap: widget.onPressed,
          child: SizedBox(
            height: TvLayout.focusMin,
            child: Row(children: [
              const SizedBox(width: Space.m),
              Icon(
                  widget.suggestion.recent
                      ? AppIcons.clockCounterClockwise
                      : AppIcons.magnifyingGlass,
                  size: 20,
                  color: _focused ? foreground : colors.onSurfaceVariant),
              const SizedBox(width: Space.m),
              Expanded(
                child: Text(widget.suggestion.text,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.bodyLarge?.copyWith(color: foreground)),
              ),
            ]),
          ),
        ),
      )),
    );
  }
}
