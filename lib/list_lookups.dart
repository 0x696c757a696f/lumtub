import 'dart:convert';
import 'dart:ffi';

import 'package:ffi/ffi.dart';

import 'native_core.dart';

/// When a `/player` request made for a list may go: the Rust core's gate
/// (crates/lumtub-discover/src/list_lookups.rs), which spaces lookups, pauses
/// after a burst, lets a video's start go first, counts the hour's and says
/// when YouTube refused too many. Without the core nothing is held back,
/// and nothing is looked up either.
class ListLookups implements Finalizable {
  factory ListLookups() {
    final core = NativeCore.instance;
    final lookups = ListLookups._(core, core == null ? nullptr : _Bindings.of(core).make());
    if (core != null) _Bindings.of(core).finalizer.attach(lookups, lookups._gate);
    return lookups;
  }

  ListLookups._(this._core, this._gate);

  final NativeCore? _core;
  final Pointer<Void> _gate;

  /// What the next lookup does: goes in [go], looks again in [wait], or is
  /// not asked at all (neither).
  ({Duration? go, Duration? wait}) turn() {
    final core = _core;
    if (core == null) return (go: Duration.zero, wait: null);
    final answer = jsonDecode(core.take(_Bindings.of(core).turn(_gate)) ?? '{}');
    Duration? of(String key) =>
        answer is Map && answer[key] is int ? Duration(milliseconds: answer[key] as int) : null;
    return (go: of('go'), wait: of('wait'));
  }

  /// A video starts ([begins]), or its start was answered.
  void start({required bool begins}) {
    if (_core case final core?) _Bindings.of(core).start(_gate, begins);
  }

  /// Whether a video is being started.
  bool get starting => switch (_core) {
        final core? => _Bindings.of(core).starting(_gate),
        null => false,
      };

  /// Whether the hour's lookups are used up.
  bool get spent => switch (_core) {
        final core? => _Bindings.of(core).spent(_gate),
        null => false,
      };

  /// Counts a video's answer, [bot] when YouTube took the lookup for a
  /// bot's: how long lookups rest from now on, zero for not at all.
  Duration answered({required bool bot}) => switch (_core) {
        final core? => Duration(milliseconds: _Bindings.of(core).answered(_gate, bot)),
        null => Duration.zero,
      };
}

class _Bindings {
  _Bindings._(DynamicLibrary library)
      : make = library.lookupFunction<Pointer<Void> Function(), Pointer<Void> Function()>(
            'lumtub_lookups_new'),
        finalizer = NativeFinalizer(library.lookup<NativeFinalizerFunction>('lumtub_lookups_free')),
        turn = library.lookupFunction<Pointer<Utf8> Function(Pointer<Void>),
            Pointer<Utf8> Function(Pointer<Void>)>('lumtub_lookups_turn'),
        start = library.lookupFunction<Void Function(Pointer<Void>, Bool),
            void Function(Pointer<Void>, bool)>('lumtub_lookups_start'),
        starting =
            library.lookupFunction<Bool Function(Pointer<Void>), bool Function(Pointer<Void>)>(
                'lumtub_lookups_starting'),
        spent = library.lookupFunction<Bool Function(Pointer<Void>), bool Function(Pointer<Void>)>(
            'lumtub_lookups_spent'),
        answered = library.lookupFunction<Uint64 Function(Pointer<Void>, Bool),
            int Function(Pointer<Void>, bool)>('lumtub_lookups_answered');

  static _Bindings? _known;
  static _Bindings of(NativeCore core) => _known ??= _Bindings._(core.library);

  final Pointer<Void> Function() make;
  final NativeFinalizer finalizer;
  final Pointer<Utf8> Function(Pointer<Void> gate) turn;
  final void Function(Pointer<Void> gate, bool begins) start;
  final bool Function(Pointer<Void> gate) starting;
  final bool Function(Pointer<Void> gate) spent;
  final int Function(Pointer<Void> gate, bool bot) answered;
}
