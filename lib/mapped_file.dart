import 'dart:convert';
import 'dart:ffi';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';

import 'native_core.dart';

typedef _Open = Pointer<Void> Function(Pointer<Uint8>, Size);
typedef _OpenDart = Pointer<Void> Function(Pointer<Uint8>, int);
typedef _Data = Pointer<Uint8> Function(Pointer<Void>);
typedef _Length = Size Function(Pointer<Void>);
typedef _LengthDart = int Function(Pointer<Void>);
typedef _Close = Void Function(Pointer<Void>);
typedef _CloseDart = void Function(Pointer<Void>);

/// Files read in place through the core's read-only maps
/// (crates/lumtub-learning/src/mapped.rs): the system pages a file in as it
/// is read and can drop those pages again, so its bytes are not the app's
/// own memory the way a file read into the Dart heap is.
class MappedFile {
  MappedFile._(DynamicLibrary library)
      : _open = library.lookupFunction<_Open, _OpenDart>('lumtub_map_open'),
        _data = library.lookupFunction<_Data, _Data>('lumtub_map_data'),
        _length = library.lookupFunction<_Length, _LengthDart>('lumtub_map_length'),
        _close = library.lookupFunction<_Close, _CloseDart>('lumtub_map_close'),
        _finalizer = library.lookup<NativeFinalizerFunction>('lumtub_map_close');

  final _OpenDart _open;
  final _Data _data;
  final _LengthDart _length;
  final _CloseDart _close;
  final Pointer<NativeFinalizerFunction> _finalizer;

  static MappedFile? _instance;
  static var _looked = false;

  static MappedFile? get _core {
    if (_looked) return _instance;
    _looked = true;
    final library = NativeCore.instance?.library;
    if (library == null || !library.providesSymbol('lumtub_map_close')) return null;
    return _instance = MappedFile._(library);
  }

  /// Whether files can be mapped: not with an older core.
  static bool get available => _core != null;

  /// The bytes of the file at [path], mapped for reading; the map closes
  /// when the list and every view of it are gone. Null when the core
  /// cannot map files or the file cannot be opened or is empty. The file
  /// must not be changed while it is mapped: write a new one instead.
  static Uint8List? open(String path) {
    final core = _core;
    if (core == null) return null;
    final name = utf8.encode(path);
    final arena = malloc<Uint8>(name.isEmpty ? 1 : name.length);
    try {
      arena.asTypedList(name.length).setAll(0, name);
      final handle = core._open(arena, name.length);
      if (handle == nullptr) return null;
      final length = core._length(handle);
      final data = core._data(handle);
      if (length == 0 || data == nullptr) {
        core._close(handle);
        return null;
      }
      return data.asTypedList(length, finalizer: core._finalizer.cast(), token: handle);
    } finally {
      malloc.free(arena);
    }
  }
}
