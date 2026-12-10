import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/encoded_rows.dart';

void main() {
  test('saved rows read back as the whole list encoded', () {
    final rows = <Map<String, Object?>>[];
    final text = EncodedRows<Map<String, Object?>>((row) => row);
    String saved() => text.into(jsonEncode({'version': 2}), 'log', rows);
    Object? whole() => {'version': 2, 'log': rows};

    expect(jsonDecode(saved()), whole());
    for (var i = 0; i < 50; i++) {
      final row = {'k': 'w$i', 't': i, 'quote': '"$i"\n'};
      rows.add(row);
      text.appended(row);
      if (i % 7 == 0) expect(jsonDecode(saved()), whole());
    }
    rows.removeRange(0, 10);
    text.droppedFirst(10);
    expect(jsonDecode(saved()), whole());
    // Changed without a word: the length gives it away.
    rows.removeWhere((row) => (row['t']! as int).isEven);
    expect(jsonDecode(saved()), whole());
    rows.clear();
    text.reset();
    expect(jsonDecode(saved()), whole());
    expect(jsonDecode(text.into('{}', 'log', rows)), {'log': <Object?>[]});
  });
}
