import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/chip_strip.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:material_ui/material_ui.dart';

double _luminance(Color c) {
  double channel(double v) =>
      v <= 0.03928 ? v / 12.92 : math.pow((v + 0.055) / 1.055, 2.4).toDouble();
  return 0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b);
}

double _contrast(Color a, Color b) {
  final x = _luminance(a), y = _luminance(b);
  return (math.max(x, y) + 0.05) / (math.min(x, y) + 0.05);
}

/// What a chip strip really paints, for every built-in skin on both sides
/// and with no skin: the chosen chip's label must read on the pixels under
/// it. The chips leave their fill to the strip's travelling mark, and a
/// chip's own canvas once covered that mark, leaving the chosen label
/// (drawn for the mark) on the page colour, white on near white.
void main() {
  final skins = <String?>[
    null,
    ...Directory('skins')
        .listSync()
        .whereType<Directory>()
        .where((d) => File('${d.path}/skin.jsonc').existsSync() && !d.path.endsWith('template'))
        .map((d) => d.path),
  ];
  for (final path in skins) {
    for (final mode in Brightness.values) {
      testWidgets('${path ?? 'no skin'} ${mode.name}: the chosen chip label reads on its mark',
          (tester) async {
        final side = path == null
            ? null
            : Skin.parse(decodeJsonc(File('$path/skin.jsonc').readAsStringSync()),
                    folder: path, builtIn: true)
                .forBrightness(mode);
        final theme = buildAppTheme(const Color(0xFF2E7D6B), side?.brightness ?? mode, skin: side);
        tester.view.physicalSize = const Size(600, 120);
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);
        final key = GlobalKey();
        Widget strip(String first, {bool compact = false}) => ChipStrip(
              compact: compact,
              choices: [
                for (final l in [first, 'Other', 'Third']) (label: l, icon: null)
              ],
              selected: 0,
              onSelected: (_) {},
            );
        await tester.pumpWidget(MaterialApp(
            theme: theme,
            home: RepaintBoundary(
                key: key,
                child: Scaffold(
                    body: Column(children: [strip('Chosen'), strip('All', compact: true)])))));
        await tester.pump(const Duration(milliseconds: 500));
        final boundary = key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
        await tester.runAsync(() async {
          final image = await boundary.toImage();
          final pixels = (await image.toByteData())!;
          Color at(Offset p) {
            final i = (p.dy.round() * image.width + p.dx.round()) * 4;
            return Color.fromARGB(
                255, pixels.getUint8(i), pixels.getUint8(i + 1), pixels.getUint8(i + 2));
          }

          for (final label in ['Chosen', 'All']) {
            final text = find.text(label);
            final r = tester.getRect(text);
            final fill = at(Offset(r.left - 3, r.center.dy));
            final words = tester
                .widget<RichText>(find.descendant(of: text, matching: find.byType(RichText)))
                .text
                .style!
                .color!;
            expect(_contrast(Color.alphaBlend(words, fill), fill), greaterThanOrEqualTo(4.5),
                reason: '$label: ${words.toARGB32().toRadixString(16)} on '
                    '${fill.toARGB32().toRadixString(16)}');
          }
        });
      });
    }
  }
}
