import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';

final _systemParametersInfo = Platform.isWindows
    ? DynamicLibrary.open('user32.dll').lookupFunction<
        Int32 Function(Uint32, Uint32, Pointer<Int32>, Uint32),
        int Function(int, int, Pointer<Int32>, int)>('SystemParametersInfoW')
    : null;
const _spiGetClientAreaAnimation = 0x1042;

/// Whether Windows has client-area animations turned off, or null off
/// Windows or when it can't tell.
bool? windowsAnimationsOff() {
  final call = _systemParametersInfo;
  if (call == null) return null;
  final value = calloc<Int32>();
  try {
    if (call(_spiGetClientAreaAnimation, 0, value, 0) != 0) return value.value == 0;
    return null;
  } finally {
    calloc.free(value);
  }
}
