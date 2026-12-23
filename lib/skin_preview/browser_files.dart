import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

/// A file chosen in the page: its path inside the skin folder (the first
/// folder of a picked folder left out) and its bytes.
typedef PickedFile = ({String path, Uint8List bytes});

@JS('document')
external _Document get _document;

extension type _Document(JSObject _) implements JSObject {
  external _Input createElement(String tag);
  external _Element? getElementById(String id);
  external void addEventListener(String type, JSFunction listener);
}

extension type _Element(JSObject _) implements JSObject {
  external void remove();
}

extension type _Input(JSObject _) implements JSObject {
  external set href(String value);
  external set download(String value);
  external set type(String value);
  external set multiple(bool value);
  external void setAttribute(String name, String value);
  external void click();
  external _FileList? get files;
  external void addEventListener(String type, JSFunction listener);
}

extension type _FileList(JSObject _) implements JSObject {
  external int get length;
  external _File? item(int index);
}

extension type _File(JSObject _) implements JSObject {
  external String get name;
  external String get webkitRelativePath;
  external int get size;
  external JSPromise<JSArrayBuffer> arrayBuffer();
}

extension type _DragEvent(JSObject _) implements JSObject {
  external void preventDefault();
  external _DataTransfer? get dataTransfer;
}

extension type _DataTransfer(JSObject _) implements JSObject {
  external _FileList? get files;
}

/// Files larger than this are left out: no skin needs them.
const maxFileBytes = 20 << 20;

Future<List<PickedFile>> _read(_FileList? list) async {
  final out = <PickedFile>[];
  if (list == null) return out;
  for (var i = 0; i < list.length; i++) {
    final file = list.item(i);
    if (file == null || file.size > maxFileBytes) continue;
    final relative = file.webkitRelativePath;
    final path = relative.isEmpty ? file.name : relative.substring(relative.indexOf('/') + 1);
    final buffer = await file.arrayBuffer().toDart;
    out.add((path: path, bytes: buffer.toDart.asUint8List()));
  }
  return out;
}

/// Asks for a skin folder ([folder]) or some of its files.
Future<List<PickedFile>> pickFiles({required bool folder}) {
  final done = Completer<List<PickedFile>>();
  final input = _document.createElement('input')
    ..type = 'file'
    ..multiple = true;
  if (folder) input.setAttribute('webkitdirectory', '');
  input.addEventListener(
      'change',
      ((JSObject _) {
        unawaited(_read(input.files).then(done.complete));
      }).toJS);
  input.click();
  return done.future;
}

/// Calls [onFiles] with files dropped anywhere on the page.
void listenForDrops(void Function(List<PickedFile> files) onFiles) {
  _document.addEventListener(
      'dragover',
      ((_DragEvent event) {
        event.preventDefault();
      }).toJS);
  _document.addEventListener(
      'drop',
      ((_DragEvent event) {
        event.preventDefault();
        unawaited(_read(event.dataTransfer?.files).then(onFiles));
      }).toJS);
}

@JS('location.search')
external String get _search;

/// A value from the page address, such as ?skin=aero.
String? queryValue(String name) =>
    Uri.splitQueryString(_search.startsWith('?') ? _search.substring(1) : _search)[name];

/// Takes away the page's loading note once the preview draws.
void removeLoadingNote() => _document.getElementById('loading')?.remove();

@JS('Blob')
extension type _Blob._(JSObject _) implements JSObject {
  external factory _Blob(JSArray<JSString> parts, _BlobOptions options);
}

extension type _BlobOptions._(JSObject _) implements JSObject {
  external factory _BlobOptions({String type});
}

@JS('URL.createObjectURL')
external String _objectUrl(_Blob blob);

@JS('URL.revokeObjectURL')
external void _revokeUrl(String url);

/// Lets the browser save [text] as a file called [name].
void saveText(String name, String text) {
  final url = _objectUrl(_Blob([text.toJS].toJS, _BlobOptions(type: 'application/json')));
  _document.createElement('a')
    ..href = url
    ..download = name
    ..click();
  Future<void>.delayed(const Duration(seconds: 5), () => _revokeUrl(url));
}

/// Opens [url] in a new tab, which gets no handle on this page.
void openLink(String url) {
  _document.createElement('a')
    ..href = url
    ..setAttribute('target', '_blank')
    ..setAttribute('rel', 'noopener noreferrer')
    ..click();
}
