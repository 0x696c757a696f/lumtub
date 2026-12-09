import 'dart:io';

abstract final class HostOs {
  static bool get windows => Platform.isWindows;
  static bool get linux => Platform.isLinux;
  static bool get macOS => Platform.isMacOS;
  static bool get android => Platform.isAndroid;
  static bool get iOS => Platform.isIOS;
}
