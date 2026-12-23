import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/device.dart';
import 'package:lumtub/skins/skin.dart' show contrastRatio;
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/ui/tv/tv_layout.dart';
import 'package:lumtub/ui/tv/tv_theme.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  setUp(() => Device.tv = true);
  tearDown(() => Device.tv = false);

  Future<ThemeData> pump(WidgetTester tester, Brightness brightness, FocusNode focus) async {
    final theme = buildAppTheme(const Color(0xFF3366FF), brightness);
    await tester.pumpWidget(MaterialApp(
      theme: theme,
      home: Scaffold(
        body: Wrap(children: [
          FilledButton(
              key: const ValueKey('filled'),
              focusNode: focus,
              onPressed: () {},
              child: const Text('Play all')),
          OutlinedButton(
              key: const ValueKey('outlined'), onPressed: () {}, child: const Text('Shuffle')),
          TextButton(key: const ValueKey('text'), onPressed: () {}, child: const Text('Refresh')),
          IconButton(key: const ValueKey('icon'), onPressed: () {}, icon: const Icon(Icons.add)),
          ChoiceChip(
              key: const ValueKey('chip'),
              label: const Text('Latest'),
              selected: true,
              onSelected: (_) {}),
          SegmentedButton<int>(
              key: const ValueKey('segments'),
              showSelectedIcon: false,
              segments: [
                iconSegment(value: 0, label: 'Videos', icon: Icons.movie),
                iconSegment(value: 1, label: 'Live', icon: Icons.sensors),
              ],
              selected: const {0},
              onSelectionChanged: (_) {}),
        ]),
      ),
    ));
    return theme;
  }

  Color? ground(WidgetTester tester, Key key) => tester
      .widget<Material>(find.descendant(of: find.byKey(key), matching: find.byType(Material)).first)
      .color;

  for (final brightness in Brightness.values) {
    testWidgets('a TV\'s buttons are remote-sized pills in ${brightness.name}', (tester) async {
      final focus = FocusNode();
      addTearDown(focus.dispose);
      await pump(tester, brightness, focus);
      for (final key in ['filled', 'outlined', 'text', 'icon', 'chip', 'segments']) {
        final size = tester.getSize(find.byKey(ValueKey(key)));
        expect(size.shortestSide, greaterThanOrEqualTo(TvLayout.focusMin), reason: key);
      }
      for (final key in ['filled', 'outlined', 'text']) {
        final shape = tester
            .widget<Material>(find
                .descendant(of: find.byKey(ValueKey(key)), matching: find.byType(Material))
                .first)
            .shape;
        expect(shape, isA<StadiumBorder>(), reason: key);
      }
    });

    testWidgets('only the focused button is filled, and its words read, in ${brightness.name}',
        (tester) async {
      final focus = FocusNode();
      addTearDown(focus.dispose);
      final theme = await pump(tester, brightness, focus);
      final (:fill, :on) = tvFocusColors(theme.colorScheme);
      expect(contrastRatio(on, fill), greaterThanOrEqualTo(4.5));
      // Resting, the main button is a tint: a full fill means the focus.
      expect(ground(tester, const ValueKey('filled')), isNot(fill));
      focus.requestFocus();
      await tester.pumpAndSettle();
      expect(ground(tester, const ValueKey('filled')), fill);
      expect(ground(tester, const ValueKey('text')), isNot(fill));
      final words = tester.widget<RichText>(find
          .descendant(of: find.byKey(const ValueKey('filled')), matching: find.byType(RichText))
          .first);
      expect(words.text.style?.color, on);
    });
  }

  for (final brightness in Brightness.values) {
    test('the words of a chosen chip or segment read on its tint in ${brightness.name}', () {
      final scheme = buildAppTheme(const Color(0xFF3366FF), brightness).colorScheme;
      final tint = Color.alphaBlend(scheme.primary.withValues(alpha: 0.22), scheme.surface);
      expect(contrastRatio(scheme.onSurface.withValues(alpha: 1), tint), greaterThanOrEqualTo(4.5));
    });
  }

  testWidgets('a skin with sharp corners keeps them', (tester) async {
    final theme = tvControls(ThemeData(), square: true);
    expect(theme.filledButtonTheme.style?.shape?.resolve(const {}), isA<RoundedRectangleBorder>());
    expect(theme.chipTheme.shape, isA<RoundedRectangleBorder>());
  });

  testWidgets('away from a TV the theme is left as it was', (tester) async {
    Device.tv = false;
    final theme = buildAppTheme(const Color(0xFF3366FF), Brightness.dark);
    expect(theme.filledButtonTheme.style?.minimumSize, isNull);
  });
}
