import 'dart:convert';

/// The rows of a log kept as JSON text beside it, so saving a log that
/// grows one row at a time encodes only the new row: a save joins the kept
/// texts, one copy of the bytes, instead of encoding every old row again
/// on the UI thread (a three-year review log is ~100k rows, ~10 MB).
///
/// [appended] and [droppedFirst] keep the texts in step; any other change
/// to the log calls [reset]. [join] also encodes everything again when the
/// log's length or last row is not what the texts were made from.
class EncodedRows<T> {
  EncodedRows(this._encode);

  final Map<String, Object?> Function(T row) _encode;
  final List<String> _texts = [];
  Object? _last;
  bool _valid = false;

  /// [row] was added at the end of the log. O(row).
  void appended(T row) {
    if (!_valid) return;
    _texts.add(jsonEncode(_encode(row)));
    _last = row;
  }

  /// The first [count] rows were taken off the log. O(log).
  void droppedFirst(int count) {
    if (!_valid) return;
    if (count >= _texts.length) return reset();
    _texts.removeRange(0, count);
  }

  /// The log changed in some other way.
  void reset() {
    _valid = false;
    _texts.clear();
    _last = null;
  }

  /// [rows] as a JSON list. Linear in the bytes kept; rows are encoded
  /// only when the texts are not in step with [rows].
  String join(List<T> rows) {
    final inStep = _valid &&
        _texts.length == rows.length &&
        (rows.isEmpty ? _last == null : identical(rows.last, _last));
    if (!inStep) {
      _texts
        ..clear()
        ..addAll(rows.map((row) => jsonEncode(_encode(row))));
      _last = rows.lastOrNull;
      _valid = true;
    }
    return '[${_texts.join(',')}]';
  }

  /// [head], a JSON object encoded without [key], with [key] set to
  /// [rows].
  String into(String head, String key, List<T> rows) {
    assert(head.startsWith('{') && head.endsWith('}'));
    final list = join(rows);
    final open = head.length > 2 ? ',' : '';
    return '${head.substring(0, head.length - 1)}$open${jsonEncode(key)}:$list}';
  }
}
