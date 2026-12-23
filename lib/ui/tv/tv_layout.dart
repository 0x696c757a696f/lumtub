import 'package:material_ui/material_ui.dart';

import '../theme.dart';

/// Sizes of the TV layout, in the logical pixels of a TV's 960 × 540 page
/// (a 1080p picture at a pixel ratio of 2), after Android TV's layout
/// guide: a 5 % margin kept clear on every edge (the window does that, see
/// `_TvFrame`), four cards to a row, and room round each card for it to
/// grow when it takes the remote's focus.
abstract final class TvLayout {
  /// The side menu with icons only, and opened, with names.
  /// Closed, it is as wide as one round 56 px button with its margins.
  static const navClosed = 72.0;
  static const navOpen = 240.0;

  /// The least height or width of anything the remote can focus: the
  /// 56 px TV focus minimum of REQUIREMENTS.md section 12. Menu rows,
  /// keyboard keys and player buttons are this tall.
  static const focusMin = 56.0;

  /// The narrowest card: Android TV's four-card width (196 dp) less the
  /// room a 64 px menu takes.
  static const cardWidth = 180.0;
  static const gap = Space.l;

  /// How much a focused card grows: tvOS and Google TV use 1.05 to 1.1.
  static const focusScale = 1.06;
  static const focusBorder = 3.0;

  /// While OK is held on a control it sinks to this size and dims a
  /// little, the opposite of growing with the focus; let go, it comes
  /// back. [pressShown] is the longest it stays down when the release is
  /// not seen, as when the press opened another page.
  static const pressScale = 0.95;
  static const pressOpacity = 0.85;
  static const pressShown = Duration(seconds: 2);

  /// Buttons and chips with words on a TV: this tall, as pills, with
  /// this much room at the sides of the words.
  static const buttonPadding = Space.xl;

  /// The details of the focused video above the rows of the home page.
  static const heroHeight = 172.0;

  /// The 5% of the screen a TV may cut off at its edges (Android TV's
  /// 48 x 27 dp at 960 x 540), kept free of text and buttons.
  static const safeArea = EdgeInsets.symmetric(horizontal: 48, vertical: 27);

  /// How long OK is held before it opens a card's menu instead of the
  /// video, as YouPipe-TV and SmartTube do.
  static const holdForMenu = Duration(milliseconds: 600);
}
