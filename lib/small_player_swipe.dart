import 'l10n/l10n.dart';

/// What an up or down swipe on a phone's small player does, outside
/// fullscreen. In fullscreen it always changes brightness and volume.
enum SmallPlayerSwipe {
  /// As in fullscreen: left half brightness, right half volume.
  adjust('Left half brightness, right half volume'),

  /// Up goes fullscreen, down leaves the watch page for the mini player.
  screen('Up for fullscreen, down to leave the video'),
  off('Off');

  const SmallPlayerSwipe(this._label);
  final String _label;
  String get label => tr(_label);

  static SmallPlayerSwipe parse(Object? raw, SmallPlayerSwipe fallback) =>
      values.where((v) => v.name == raw).firstOrNull ?? fallback;
}
