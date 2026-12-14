import 'package:flutter/widgets.dart';

/// The icons Lumtub uses, from Phosphor (MIT, assets/fonts/phosphor):
/// outlined, and filled for a selected state or a player control.
abstract final class AppIcons {
  /// Every icon drawn filled, as a skin may ask ("icons": {"style": "fill"}).
  static bool filled = false;

  static IconData get airplaneTakeoff => filled
      ? const IconData(0xe504, fontFamily: 'Phosphor Fill')
      : const IconData(0xe504, fontFamily: 'Phosphor');
  static IconData get airplay => filled
      ? const IconData(0xe004, fontFamily: 'Phosphor Fill')
      : const IconData(0xe004, fontFamily: 'Phosphor');
  static IconData get alignBottom => filled
      ? const IconData(0xe506, fontFamily: 'Phosphor Fill')
      : const IconData(0xe506, fontFamily: 'Phosphor');
  static IconData get alignTop => filled
      ? const IconData(0xe512, fontFamily: 'Phosphor Fill')
      : const IconData(0xe512, fontFamily: 'Phosphor');
  static IconData get archive => filled
      ? const IconData(0xe00c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe00c, fontFamily: 'Phosphor');
  static IconData get arrowCircleDown => filled
      ? const IconData(0xe028, fontFamily: 'Phosphor Fill')
      : const IconData(0xe028, fontFamily: 'Phosphor');
  static const arrowCircleDownFill = IconData(0xe028, fontFamily: 'Phosphor Fill');
  static IconData get arrowClockwise => filled
      ? const IconData(0xe036, fontFamily: 'Phosphor Fill')
      : const IconData(0xe036, fontFamily: 'Phosphor');
  static IconData get arrowCounterClockwise => filled
      ? const IconData(0xe038, fontFamily: 'Phosphor Fill')
      : const IconData(0xe038, fontFamily: 'Phosphor');
  static const arrowCounterClockwiseFill = IconData(0xe038, fontFamily: 'Phosphor Fill');
  static IconData get arrowLeft => filled
      ? const IconData(0xe058, fontFamily: 'Phosphor Fill')
      : const IconData(0xe058, fontFamily: 'Phosphor');
  static IconData get arrowLineDown => filled
      ? const IconData(0xe05c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe05c, fontFamily: 'Phosphor');
  static IconData get arrowSquareOut => filled
      ? const IconData(0xe5de, fontFamily: 'Phosphor Fill')
      : const IconData(0xe5de, fontFamily: 'Phosphor');
  static IconData get arrowsClockwise => filled
      ? const IconData(0xe094, fontFamily: 'Phosphor Fill')
      : const IconData(0xe094, fontFamily: 'Phosphor');
  static IconData get arrowsCounterClockwise => filled
      ? const IconData(0xe096, fontFamily: 'Phosphor Fill')
      : const IconData(0xe096, fontFamily: 'Phosphor');
  static IconData get arrowsDownUp => filled
      ? const IconData(0xe098, fontFamily: 'Phosphor Fill')
      : const IconData(0xe098, fontFamily: 'Phosphor');
  static IconData get arrowsHorizontal => filled
      ? const IconData(0xeb06, fontFamily: 'Phosphor Fill')
      : const IconData(0xeb06, fontFamily: 'Phosphor');
  static IconData get arrowsLeftRight => filled
      ? const IconData(0xe0a0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0a0, fontFamily: 'Phosphor');
  static IconData get arrowsOut => filled
      ? const IconData(0xe0a2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0a2, fontFamily: 'Phosphor');
  static IconData get arrowsOutSimple => filled
      ? const IconData(0xe0a6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0a6, fontFamily: 'Phosphor');
  static IconData get backspace => filled
      ? const IconData(0xe0ae, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0ae, fontFamily: 'Phosphor');
  static IconData get bank => filled
      ? const IconData(0xe0b4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0b4, fontFamily: 'Phosphor');
  static IconData get bell => filled
      ? const IconData(0xe0ce, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0ce, fontFamily: 'Phosphor');
  static IconData get bookOpen => filled
      ? const IconData(0xe0e6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0e6, fontFamily: 'Phosphor');
  static const bookOpenFill = IconData(0xe0e6, fontFamily: 'Phosphor Fill');
  static IconData get fire => filled
      ? const IconData(0xe242, fontFamily: 'Phosphor Fill')
      : const IconData(0xe242, fontFamily: 'Phosphor');
  static IconData get bookOpenText => filled
      ? const IconData(0xe8f2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe8f2, fontFamily: 'Phosphor');
  static IconData get bookmarkSimple => filled
      ? const IconData(0xe0ea, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0ea, fontFamily: 'Phosphor');
  static IconData get brain => filled
      ? const IconData(0xe74e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe74e, fontFamily: 'Phosphor');
  static IconData get broadcast => filled
      ? const IconData(0xe0f2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0f2, fontFamily: 'Phosphor');
  static IconData get broom => filled
      ? const IconData(0xec54, fontFamily: 'Phosphor Fill')
      : const IconData(0xec54, fontFamily: 'Phosphor');
  static IconData get browsers => filled
      ? const IconData(0xe0f6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0f6, fontFamily: 'Phosphor');
  static IconData get bug => filled
      ? const IconData(0xe5f4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe5f4, fontFamily: 'Phosphor');
  static IconData get buildings => filled
      ? const IconData(0xe102, fontFamily: 'Phosphor Fill')
      : const IconData(0xe102, fontFamily: 'Phosphor');
  static IconData get calendar => filled
      ? const IconData(0xe108, fontFamily: 'Phosphor Fill')
      : const IconData(0xe108, fontFamily: 'Phosphor');
  static IconData get camera => filled
      ? const IconData(0xe10e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe10e, fontFamily: 'Phosphor');
  static const cameraFill = IconData(0xe10e, fontFamily: 'Phosphor Fill');
  static IconData get car => filled
      ? const IconData(0xe112, fontFamily: 'Phosphor Fill')
      : const IconData(0xe112, fontFamily: 'Phosphor');
  static IconData get cards => filled
      ? const IconData(0xe0f8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe0f8, fontFamily: 'Phosphor');
  static IconData get caretDoubleRight => filled
      ? const IconData(0xe12a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe12a, fontFamily: 'Phosphor');
  static IconData get caretDown => filled
      ? const IconData(0xe136, fontFamily: 'Phosphor Fill')
      : const IconData(0xe136, fontFamily: 'Phosphor');
  static IconData get caretLeft => filled
      ? const IconData(0xe138, fontFamily: 'Phosphor Fill')
      : const IconData(0xe138, fontFamily: 'Phosphor');
  static IconData get caretLineLeft => filled
      ? const IconData(0xe132, fontFamily: 'Phosphor Fill')
      : const IconData(0xe132, fontFamily: 'Phosphor');
  static IconData get caretLineRight => filled
      ? const IconData(0xe130, fontFamily: 'Phosphor Fill')
      : const IconData(0xe130, fontFamily: 'Phosphor');
  static IconData get caretRight => filled
      ? const IconData(0xe13a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe13a, fontFamily: 'Phosphor');
  static IconData get caretUp => filled
      ? const IconData(0xe13c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe13c, fontFamily: 'Phosphor');
  static IconData get chartBar => filled
      ? const IconData(0xe150, fontFamily: 'Phosphor Fill')
      : const IconData(0xe150, fontFamily: 'Phosphor');
  static IconData get chartLine => filled
      ? const IconData(0xe154, fontFamily: 'Phosphor Fill')
      : const IconData(0xe154, fontFamily: 'Phosphor');
  static IconData get chartLineUp => filled
      ? const IconData(0xe156, fontFamily: 'Phosphor Fill')
      : const IconData(0xe156, fontFamily: 'Phosphor');
  static IconData get chatCenteredText => filled
      ? const IconData(0xe166, fontFamily: 'Phosphor Fill')
      : const IconData(0xe166, fontFamily: 'Phosphor');
  static IconData get chatCircle => filled
      ? const IconData(0xe168, fontFamily: 'Phosphor Fill')
      : const IconData(0xe168, fontFamily: 'Phosphor');
  static IconData get chatCircleSlash => filled
      ? const IconData(0xe16a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe16a, fontFamily: 'Phosphor');
  static IconData get chats => filled
      ? const IconData(0xe17c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe17c, fontFamily: 'Phosphor');
  static const chatsFill = IconData(0xe17c, fontFamily: 'Phosphor Fill');
  static IconData get check => filled
      ? const IconData(0xe182, fontFamily: 'Phosphor Fill')
      : const IconData(0xe182, fontFamily: 'Phosphor');
  static IconData get checkCircle => filled
      ? const IconData(0xe184, fontFamily: 'Phosphor Fill')
      : const IconData(0xe184, fontFamily: 'Phosphor');
  static const checkCircleFill = IconData(0xe184, fontFamily: 'Phosphor Fill');
  static IconData get checkSquare => filled
      ? const IconData(0xe186, fontFamily: 'Phosphor Fill')
      : const IconData(0xe186, fontFamily: 'Phosphor');
  static IconData get church => filled
      ? const IconData(0xecea, fontFamily: 'Phosphor Fill')
      : const IconData(0xecea, fontFamily: 'Phosphor');
  static IconData get circle => filled
      ? const IconData(0xe18a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe18a, fontFamily: 'Phosphor');
  static IconData get circleHalf => filled
      ? const IconData(0xe18c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe18c, fontFamily: 'Phosphor');
  static IconData get circuitry => filled
      ? const IconData(0xe9c2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe9c2, fontFamily: 'Phosphor');
  static IconData get clock => filled
      ? const IconData(0xe19a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe19a, fontFamily: 'Phosphor');
  static const clockFill = IconData(0xe19a, fontFamily: 'Phosphor Fill');
  static IconData get clockClockwise => filled
      ? const IconData(0xe19e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe19e, fontFamily: 'Phosphor');
  static IconData get clockCountdown => filled
      ? const IconData(0xed2c, fontFamily: 'Phosphor Fill')
      : const IconData(0xed2c, fontFamily: 'Phosphor');
  static IconData get clockCounterClockwise => filled
      ? const IconData(0xe1a0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1a0, fontFamily: 'Phosphor');
  static const clockCounterClockwiseFill = IconData(0xe1a0, fontFamily: 'Phosphor Fill');
  static IconData get closedCaptioning => filled
      ? const IconData(0xe1a4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1a4, fontFamily: 'Phosphor');
  static const closedCaptioningFill = IconData(0xe1a4, fontFamily: 'Phosphor Fill');
  static IconData get cloud => filled
      ? const IconData(0xe1aa, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1aa, fontFamily: 'Phosphor');
  static IconData get cloudSlash => filled
      ? const IconData(0xe1b6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1b6, fontFamily: 'Phosphor');
  static IconData get code => filled
      ? const IconData(0xe1bc, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1bc, fontFamily: 'Phosphor');
  static IconData get columns => filled
      ? const IconData(0xe546, fontFamily: 'Phosphor Fill')
      : const IconData(0xe546, fontFamily: 'Phosphor');
  static IconData get compass => filled
      ? const IconData(0xe1c8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1c8, fontFamily: 'Phosphor');
  static const compassFill = IconData(0xe1c8, fontFamily: 'Phosphor Fill');
  static IconData get confetti => filled
      ? const IconData(0xe81a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe81a, fontFamily: 'Phosphor');
  static IconData get copy => filled
      ? const IconData(0xe1ca, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1ca, fontFamily: 'Phosphor');
  static IconData get copySimple => filled
      ? const IconData(0xe1cc, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1cc, fontFamily: 'Phosphor');
  static IconData get cornersIn => filled
      ? const IconData(0xe1ce, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1ce, fontFamily: 'Phosphor');
  static IconData get cornersOut => filled
      ? const IconData(0xe1d0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1d0, fontFamily: 'Phosphor');
  static IconData get cpu => filled
      ? const IconData(0xe610, fontFamily: 'Phosphor Fill')
      : const IconData(0xe610, fontFamily: 'Phosphor');
  static const cpuFill = IconData(0xe610, fontFamily: 'Phosphor Fill');
  static IconData get crosshair => filled
      ? const IconData(0xe1d6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1d6, fontFamily: 'Phosphor');
  static IconData get currencyBtc => filled
      ? const IconData(0xe618, fontFamily: 'Phosphor Fill')
      : const IconData(0xe618, fontFamily: 'Phosphor');
  static IconData get database => filled
      ? const IconData(0xe1de, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1de, fontFamily: 'Phosphor');
  static IconData get deviceMobile => filled
      ? const IconData(0xe1e0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1e0, fontFamily: 'Phosphor');
  static IconData get deviceMobileSpeaker => filled
      ? const IconData(0xe1e4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1e4, fontFamily: 'Phosphor');
  static IconData get deviceRotate => filled
      ? const IconData(0xedf2, fontFamily: 'Phosphor Fill')
      : const IconData(0xedf2, fontFamily: 'Phosphor');
  static IconData get dotsSixVertical => filled
      ? const IconData(0xeae2, fontFamily: 'Phosphor Fill')
      : const IconData(0xeae2, fontFamily: 'Phosphor');
  static IconData get dotsThreeVertical => filled
      ? const IconData(0xe208, fontFamily: 'Phosphor Fill')
      : const IconData(0xe208, fontFamily: 'Phosphor');
  static IconData get downloadSimple => filled
      ? const IconData(0xe20c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe20c, fontFamily: 'Phosphor');
  static IconData get drop => filled
      ? const IconData(0xe210, fontFamily: 'Phosphor Fill')
      : const IconData(0xe210, fontFamily: 'Phosphor');
  static IconData get ear => filled
      ? const IconData(0xe70c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe70c, fontFamily: 'Phosphor');
  static IconData get equalizer => filled
      ? const IconData(0xebbc, fontFamily: 'Phosphor Fill')
      : const IconData(0xebbc, fontFamily: 'Phosphor');
  static IconData get equals => filled
      ? const IconData(0xe21c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe21c, fontFamily: 'Phosphor');
  static IconData get eye => filled
      ? const IconData(0xe220, fontFamily: 'Phosphor Fill')
      : const IconData(0xe220, fontFamily: 'Phosphor');
  static IconData get eyeSlash => filled
      ? const IconData(0xe224, fontFamily: 'Phosphor Fill')
      : const IconData(0xe224, fontFamily: 'Phosphor');
  static const eyeSlashFill = IconData(0xe224, fontFamily: 'Phosphor Fill');
  static IconData get eyedropper => filled
      ? const IconData(0xe568, fontFamily: 'Phosphor Fill')
      : const IconData(0xe568, fontFamily: 'Phosphor');
  static IconData get fastForward => filled
      ? const IconData(0xe6a6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6a6, fontFamily: 'Phosphor');
  static const fastForwardFill = IconData(0xe6a6, fontFamily: 'Phosphor Fill');
  static IconData get fileArrowUp => filled
      ? const IconData(0xe61e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe61e, fontFamily: 'Phosphor');
  static IconData get fileText => filled
      ? const IconData(0xe23a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe23a, fontFamily: 'Phosphor');
  static IconData get fileVideo => filled
      ? const IconData(0xea22, fontFamily: 'Phosphor Fill')
      : const IconData(0xea22, fontFamily: 'Phosphor');
  static IconData get filmReel => filled
      ? const IconData(0xe8c0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe8c0, fontFamily: 'Phosphor');
  static const filmReelFill = IconData(0xe8c0, fontFamily: 'Phosphor Fill');
  static IconData get filmSlate => filled
      ? const IconData(0xe8c2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe8c2, fontFamily: 'Phosphor');
  static const filmSlateFill = IconData(0xe8c2, fontFamily: 'Phosphor Fill');
  static IconData get filmStrip => filled
      ? const IconData(0xe792, fontFamily: 'Phosphor Fill')
      : const IconData(0xe792, fontFamily: 'Phosphor');
  static IconData get flashlight => filled
      ? const IconData(0xe246, fontFamily: 'Phosphor Fill')
      : const IconData(0xe246, fontFamily: 'Phosphor');
  static IconData get flask => filled
      ? const IconData(0xe79e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe79e, fontFamily: 'Phosphor');
  static IconData get flipHorizontal => filled
      ? const IconData(0xed6a, fontFamily: 'Phosphor Fill')
      : const IconData(0xed6a, fontFamily: 'Phosphor');
  static IconData get folder => filled
      ? const IconData(0xe24a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe24a, fontFamily: 'Phosphor');
  static IconData get folderOpen => filled
      ? const IconData(0xe256, fontFamily: 'Phosphor Fill')
      : const IconData(0xe256, fontFamily: 'Phosphor');
  static IconData get folderPlus => filled
      ? const IconData(0xe258, fontFamily: 'Phosphor Fill')
      : const IconData(0xe258, fontFamily: 'Phosphor');
  static IconData get forkKnife => filled
      ? const IconData(0xe262, fontFamily: 'Phosphor Fill')
      : const IconData(0xe262, fontFamily: 'Phosphor');
  static IconData get frameCorners => filled
      ? const IconData(0xe626, fontFamily: 'Phosphor Fill')
      : const IconData(0xe626, fontFamily: 'Phosphor');
  static IconData get funnel => filled
      ? const IconData(0xe266, fontFamily: 'Phosphor Fill')
      : const IconData(0xe266, fontFamily: 'Phosphor');
  static IconData get funnelSimple => filled
      ? const IconData(0xe268, fontFamily: 'Phosphor Fill')
      : const IconData(0xe268, fontFamily: 'Phosphor');
  static IconData get gameController => filled
      ? const IconData(0xe26e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe26e, fontFamily: 'Phosphor');
  static IconData get gauge => filled
      ? const IconData(0xe628, fontFamily: 'Phosphor Fill')
      : const IconData(0xe628, fontFamily: 'Phosphor');
  static IconData get gavel => filled
      ? const IconData(0xea32, fontFamily: 'Phosphor Fill')
      : const IconData(0xea32, fontFamily: 'Phosphor');
  static IconData get gear => filled
      ? const IconData(0xe270, fontFamily: 'Phosphor Fill')
      : const IconData(0xe270, fontFamily: 'Phosphor');
  static const gearFill = IconData(0xe270, fontFamily: 'Phosphor Fill');
  static IconData get gearFine => filled
      ? const IconData(0xe87c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe87c, fontFamily: 'Phosphor');
  static IconData get gearSix => filled
      ? const IconData(0xe272, fontFamily: 'Phosphor Fill')
      : const IconData(0xe272, fontFamily: 'Phosphor');
  static IconData get gitCommit => filled
      ? const IconData(0xe27a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe27a, fontFamily: 'Phosphor');
  static IconData get gitMerge => filled
      ? const IconData(0xe280, fontFamily: 'Phosphor Fill')
      : const IconData(0xe280, fontFamily: 'Phosphor');
  static IconData get globe => filled
      ? const IconData(0xe288, fontFamily: 'Phosphor Fill')
      : const IconData(0xe288, fontFamily: 'Phosphor');
  static IconData get gradient => filled
      ? const IconData(0xeb42, fontFamily: 'Phosphor Fill')
      : const IconData(0xeb42, fontFamily: 'Phosphor');
  static IconData get graduationCap => filled
      ? const IconData(0xe62c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe62c, fontFamily: 'Phosphor');
  static IconData get graph => filled
      ? const IconData(0xeb58, fontFamily: 'Phosphor Fill')
      : const IconData(0xeb58, fontFamily: 'Phosphor');
  static IconData get gridFour => filled
      ? const IconData(0xe296, fontFamily: 'Phosphor Fill')
      : const IconData(0xe296, fontFamily: 'Phosphor');
  static IconData get handHeart => filled
      ? const IconData(0xe810, fontFamily: 'Phosphor Fill')
      : const IconData(0xe810, fontFamily: 'Phosphor');
  static const handHeartFill = IconData(0xe810, fontFamily: 'Phosphor Fill');
  static IconData get handTap => filled
      ? const IconData(0xec90, fontFamily: 'Phosphor Fill')
      : const IconData(0xec90, fontFamily: 'Phosphor');
  static IconData get handsPraying => filled
      ? const IconData(0xecc8, fontFamily: 'Phosphor Fill')
      : const IconData(0xecc8, fontFamily: 'Phosphor');
  static IconData get hardDrive => filled
      ? const IconData(0xe29e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe29e, fontFamily: 'Phosphor');
  static IconData get hardDrives => filled
      ? const IconData(0xe2a0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2a0, fontFamily: 'Phosphor');
  static IconData get headphones => filled
      ? const IconData(0xe2a6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2a6, fontFamily: 'Phosphor');
  static const headphonesFill = IconData(0xe2a6, fontFamily: 'Phosphor Fill');
  static IconData get heart => filled
      ? const IconData(0xe2a8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2a8, fontFamily: 'Phosphor');
  static const heartFill = IconData(0xe2a8, fontFamily: 'Phosphor Fill');
  static IconData get highDefinition => filled
      ? const IconData(0xea8e, fontFamily: 'Phosphor Fill')
      : const IconData(0xea8e, fontFamily: 'Phosphor');
  static IconData get hourglassMedium => filled
      ? const IconData(0xe2b8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2b8, fontFamily: 'Phosphor');
  static IconData get house => filled
      ? const IconData(0xe2c2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2c2, fontFamily: 'Phosphor');
  static const houseFill = IconData(0xe2c2, fontFamily: 'Phosphor Fill');
  static IconData get identificationBadge => filled
      ? const IconData(0xe6f6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6f6, fontFamily: 'Phosphor');
  static IconData get image => filled
      ? const IconData(0xe2ca, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2ca, fontFamily: 'Phosphor');
  static IconData get imagesSquare => filled
      ? const IconData(0xe834, fontFamily: 'Phosphor Fill')
      : const IconData(0xe834, fontFamily: 'Phosphor');
  static IconData get info => filled
      ? const IconData(0xe2ce, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2ce, fontFamily: 'Phosphor');
  static IconData get key => filled
      ? const IconData(0xe2d6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2d6, fontFamily: 'Phosphor');
  static const keyFill = IconData(0xe2d6, fontFamily: 'Phosphor Fill');
  static IconData get keyboard => filled
      ? const IconData(0xe2d8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2d8, fontFamily: 'Phosphor');
  static IconData get layout => filled
      ? const IconData(0xe6d6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6d6, fontFamily: 'Phosphor');
  static IconData get lightbulb => filled
      ? const IconData(0xe2dc, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2dc, fontFamily: 'Phosphor');
  static const lightbulbFill = IconData(0xe2dc, fontFamily: 'Phosphor Fill');
  static IconData get lightning => filled
      ? const IconData(0xe2de, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2de, fontFamily: 'Phosphor');
  static IconData get lineSegment => filled
      ? const IconData(0xe6d2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6d2, fontFamily: 'Phosphor');
  static IconData get link => filled
      ? const IconData(0xe2e2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2e2, fontFamily: 'Phosphor');
  static const listFill = IconData(0xe2f0, fontFamily: 'Phosphor Fill');
  static IconData get listChecks => filled
      ? const IconData(0xeadc, fontFamily: 'Phosphor Fill')
      : const IconData(0xeadc, fontFamily: 'Phosphor');
  static IconData get listDashes => filled
      ? const IconData(0xe2f4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2f4, fontFamily: 'Phosphor');
  static IconData get listMagnifyingGlass => filled
      ? const IconData(0xebe0, fontFamily: 'Phosphor Fill')
      : const IconData(0xebe0, fontFamily: 'Phosphor');
  static IconData get listNumbers => filled
      ? const IconData(0xe2f6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2f6, fontFamily: 'Phosphor');
  static IconData get listPlus => filled
      ? const IconData(0xe2f8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2f8, fontFamily: 'Phosphor');
  static IconData get lock => filled
      ? const IconData(0xe2fa, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2fa, fontFamily: 'Phosphor');
  static IconData get lockKey => filled
      ? const IconData(0xe2fe, fontFamily: 'Phosphor Fill')
      : const IconData(0xe2fe, fontFamily: 'Phosphor');
  static IconData get lockOpen => filled
      ? const IconData(0xe306, fontFamily: 'Phosphor Fill')
      : const IconData(0xe306, fontFamily: 'Phosphor');
  static IconData get lockSimple => filled
      ? const IconData(0xe308, fontFamily: 'Phosphor Fill')
      : const IconData(0xe308, fontFamily: 'Phosphor');
  static IconData get magnifyingGlass => filled
      ? const IconData(0xe30c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe30c, fontFamily: 'Phosphor');
  static IconData get magnifyingGlassMinus => filled
      ? const IconData(0xe30e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe30e, fontFamily: 'Phosphor');
  static IconData get magnifyingGlassPlus => filled
      ? const IconData(0xe310, fontFamily: 'Phosphor Fill')
      : const IconData(0xe310, fontFamily: 'Phosphor');
  static IconData get medal => filled
      ? const IconData(0xe320, fontFamily: 'Phosphor Fill')
      : const IconData(0xe320, fontFamily: 'Phosphor');
  static IconData get megaphone => filled
      ? const IconData(0xe324, fontFamily: 'Phosphor Fill')
      : const IconData(0xe324, fontFamily: 'Phosphor');
  static const microphoneFill = IconData(0xe326, fontFamily: 'Phosphor Fill');
  static IconData get microphone => filled
      ? const IconData(0xe326, fontFamily: 'Phosphor Fill')
      : const IconData(0xe326, fontFamily: 'Phosphor');
  static IconData get microphoneStage => filled
      ? const IconData(0xe75c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe75c, fontFamily: 'Phosphor');
  static IconData get minus => filled
      ? const IconData(0xe32a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe32a, fontFamily: 'Phosphor');
  static IconData get minusCircle => filled
      ? const IconData(0xe32c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe32c, fontFamily: 'Phosphor');
  static IconData get monitorArrowUp => filled
      ? const IconData(0xe58a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe58a, fontFamily: 'Phosphor');
  static IconData get monitorPlay => filled
      ? const IconData(0xe58c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe58c, fontFamily: 'Phosphor');
  static const monitorPlayFill = IconData(0xe58c, fontFamily: 'Phosphor Fill');
  static IconData get moon => filled
      ? const IconData(0xe330, fontFamily: 'Phosphor Fill')
      : const IconData(0xe330, fontFamily: 'Phosphor');
  static IconData get moonStars => filled
      ? const IconData(0xe58e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe58e, fontFamily: 'Phosphor');
  static IconData get mosque => filled
      ? const IconData(0xecee, fontFamily: 'Phosphor Fill')
      : const IconData(0xecee, fontFamily: 'Phosphor');
  static IconData get mountains => filled
      ? const IconData(0xe7ae, fontFamily: 'Phosphor Fill')
      : const IconData(0xe7ae, fontFamily: 'Phosphor');
  static IconData get musicNote => filled
      ? const IconData(0xe33c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe33c, fontFamily: 'Phosphor');
  static const musicNoteFill = IconData(0xe33c, fontFamily: 'Phosphor Fill');
  static IconData get musicNotes => filled
      ? const IconData(0xe340, fontFamily: 'Phosphor Fill')
      : const IconData(0xe340, fontFamily: 'Phosphor');
  static IconData get musicNotesMinus => filled
      ? const IconData(0xee0c, fontFamily: 'Phosphor Fill')
      : const IconData(0xee0c, fontFamily: 'Phosphor');
  static IconData get network => filled
      ? const IconData(0xedde, fontFamily: 'Phosphor Fill')
      : const IconData(0xedde, fontFamily: 'Phosphor');
  static IconData get newspaper => filled
      ? const IconData(0xe344, fontFamily: 'Phosphor Fill')
      : const IconData(0xe344, fontFamily: 'Phosphor');
  static IconData get notePencil => filled
      ? const IconData(0xe34c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe34c, fontFamily: 'Phosphor');
  static IconData get notepad => filled
      ? const IconData(0xe63e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe63e, fontFamily: 'Phosphor');
  static IconData get paintBrush => filled
      ? const IconData(0xe6f0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6f0, fontFamily: 'Phosphor');
  static IconData get paintRoller => filled
      ? const IconData(0xe6f4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6f4, fontFamily: 'Phosphor');
  static IconData get palette => filled
      ? const IconData(0xe6c8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6c8, fontFamily: 'Phosphor');
  static const paletteFill = IconData(0xe6c8, fontFamily: 'Phosphor Fill');
  static IconData get paperPlaneRight => filled
      ? const IconData(0xe396, fontFamily: 'Phosphor Fill')
      : const IconData(0xe396, fontFamily: 'Phosphor');
  static const pauseFill = IconData(0xe39e, fontFamily: 'Phosphor Fill');
  static IconData get pauseCircle => filled
      ? const IconData(0xe3a0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3a0, fontFamily: 'Phosphor');
  static IconData get pencilLine => filled
      ? const IconData(0xe3b2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3b2, fontFamily: 'Phosphor');
  static IconData get pencilSimple => filled
      ? const IconData(0xe3b4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3b4, fontFamily: 'Phosphor');
  static IconData get personSimpleTaiChi => filled
      ? const IconData(0xed5c, fontFamily: 'Phosphor Fill')
      : const IconData(0xed5c, fontFamily: 'Phosphor');
  static IconData get pictureInpicture => filled
      ? const IconData(0xe64c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe64c, fontFamily: 'Phosphor');
  static const playFill = IconData(0xe3d0, fontFamily: 'Phosphor Fill');
  static IconData get playCircle => filled
      ? const IconData(0xe3d2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3d2, fontFamily: 'Phosphor');
  static const playCircleFill = IconData(0xe3d2, fontFamily: 'Phosphor Fill');
  static IconData get playlist => filled
      ? const IconData(0xe6aa, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6aa, fontFamily: 'Phosphor');
  static IconData get plus => filled
      ? const IconData(0xe3d4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3d4, fontFamily: 'Phosphor');
  static IconData get plusCircle => filled
      ? const IconData(0xe3d6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3d6, fontFamily: 'Phosphor');
  static IconData get prohibit => filled
      ? const IconData(0xe3de, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3de, fontFamily: 'Phosphor');
  static const prohibitFill = IconData(0xe3de, fontFamily: 'Phosphor Fill');
  static IconData get pushPin => filled
      ? const IconData(0xe3e2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3e2, fontFamily: 'Phosphor');
  static const pushPinFill = IconData(0xe3e2, fontFamily: 'Phosphor Fill');
  static IconData get puzzlePiece => filled
      ? const IconData(0xe596, fontFamily: 'Phosphor Fill')
      : const IconData(0xe596, fontFamily: 'Phosphor');
  static IconData get question => filled
      ? const IconData(0xe3e8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3e8, fontFamily: 'Phosphor');
  static IconData get queue => filled
      ? const IconData(0xe6ac, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6ac, fontFamily: 'Phosphor');
  static IconData get radio => filled
      ? const IconData(0xe77e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe77e, fontFamily: 'Phosphor');
  static IconData get radioButton => filled
      ? const IconData(0xeb08, fontFamily: 'Phosphor Fill')
      : const IconData(0xeb08, fontFamily: 'Phosphor');
  static IconData get rectangle => filled
      ? const IconData(0xe3f0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3f0, fontFamily: 'Phosphor');
  static IconData get rectangleDashed => filled
      ? const IconData(0xe3f2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3f2, fontFamily: 'Phosphor');
  static IconData get repeat => filled
      ? const IconData(0xe3f6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3f6, fontFamily: 'Phosphor');
  static IconData get repeatOnce => filled
      ? const IconData(0xe3f8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe3f8, fontFamily: 'Phosphor');
  static const rewindFill = IconData(0xe6a8, fontFamily: 'Phosphor Fill');
  static IconData get robot => filled
      ? const IconData(0xe762, fontFamily: 'Phosphor Fill')
      : const IconData(0xe762, fontFamily: 'Phosphor');
  static IconData get rows => filled
      ? const IconData(0xe5a2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe5a2, fontFamily: 'Phosphor');
  static IconData get scanSmiley => filled
      ? const IconData(0xebb4, fontFamily: 'Phosphor Fill')
      : const IconData(0xebb4, fontFamily: 'Phosphor');
  static IconData get scissors => filled
      ? const IconData(0xeae0, fontFamily: 'Phosphor Fill')
      : const IconData(0xeae0, fontFamily: 'Phosphor');
  static IconData get screencast => filled
      ? const IconData(0xe404, fontFamily: 'Phosphor Fill')
      : const IconData(0xe404, fontFamily: 'Phosphor');
  static IconData get scroll => filled
      ? const IconData(0xeb7a, fontFamily: 'Phosphor Fill')
      : const IconData(0xeb7a, fontFamily: 'Phosphor');
  static IconData get sealCheck => filled
      ? const IconData(0xe606, fontFamily: 'Phosphor Fill')
      : const IconData(0xe606, fontFamily: 'Phosphor');
  static IconData get shapes => filled
      ? const IconData(0xec5e, fontFamily: 'Phosphor Fill')
      : const IconData(0xec5e, fontFamily: 'Phosphor');
  static IconData get share => filled
      ? const IconData(0xe406, fontFamily: 'Phosphor Fill')
      : const IconData(0xe406, fontFamily: 'Phosphor');
  static IconData get shield => filled
      ? const IconData(0xe40a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe40a, fontFamily: 'Phosphor');
  static IconData get shieldWarning => filled
      ? const IconData(0xe412, fontFamily: 'Phosphor Fill')
      : const IconData(0xe412, fontFamily: 'Phosphor');
  static IconData get shuffle => filled
      ? const IconData(0xe422, fontFamily: 'Phosphor Fill')
      : const IconData(0xe422, fontFamily: 'Phosphor');
  static IconData get sidebar => filled
      ? const IconData(0xeab6, fontFamily: 'Phosphor Fill')
      : const IconData(0xeab6, fontFamily: 'Phosphor');
  static IconData get signIn => filled
      ? const IconData(0xe428, fontFamily: 'Phosphor Fill')
      : const IconData(0xe428, fontFamily: 'Phosphor');
  static IconData get signOut => filled
      ? const IconData(0xe42a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe42a, fontFamily: 'Phosphor');
  static const skipBackFill = IconData(0xe5a4, fontFamily: 'Phosphor Fill');
  static IconData get skipForward => filled
      ? const IconData(0xe5a6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe5a6, fontFamily: 'Phosphor');
  static const skipForwardFill = IconData(0xe5a6, fontFamily: 'Phosphor Fill');
  static IconData get slidersHorizontal => filled
      ? const IconData(0xe434, fontFamily: 'Phosphor Fill')
      : const IconData(0xe434, fontFamily: 'Phosphor');
  static IconData get smiley => filled
      ? const IconData(0xe436, fontFamily: 'Phosphor Fill')
      : const IconData(0xe436, fontFamily: 'Phosphor');
  static IconData get smileySticker => filled
      ? const IconData(0xe440, fontFamily: 'Phosphor Fill')
      : const IconData(0xe440, fontFamily: 'Phosphor');
  static IconData get soccerBall => filled
      ? const IconData(0xe716, fontFamily: 'Phosphor Fill')
      : const IconData(0xe716, fontFamily: 'Phosphor');
  static IconData get sortAscending => filled
      ? const IconData(0xe444, fontFamily: 'Phosphor Fill')
      : const IconData(0xe444, fontFamily: 'Phosphor');
  static IconData get sortDescending => filled
      ? const IconData(0xe446, fontFamily: 'Phosphor Fill')
      : const IconData(0xe446, fontFamily: 'Phosphor');
  static IconData get sparkle => filled
      ? const IconData(0xe6a2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6a2, fontFamily: 'Phosphor');
  static const sparkleFill = IconData(0xe6a2, fontFamily: 'Phosphor Fill');
  static IconData get speakerHifi => filled
      ? const IconData(0xea08, fontFamily: 'Phosphor Fill')
      : const IconData(0xea08, fontFamily: 'Phosphor');
  static IconData get speakerHigh => filled
      ? const IconData(0xe44a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe44a, fontFamily: 'Phosphor');
  static const speakerHighFill = IconData(0xe44a, fontFamily: 'Phosphor Fill');
  static IconData get speakerLow => filled
      ? const IconData(0xe44c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe44c, fontFamily: 'Phosphor');
  static const speakerLowFill = IconData(0xe44c, fontFamily: 'Phosphor Fill');
  static IconData get speakerSlash => filled
      ? const IconData(0xe45a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe45a, fontFamily: 'Phosphor');
  static IconData get speedometer => filled
      ? const IconData(0xee74, fontFamily: 'Phosphor Fill')
      : const IconData(0xee74, fontFamily: 'Phosphor');
  static IconData get spiral => filled
      ? const IconData(0xe9fa, fontFamily: 'Phosphor Fill')
      : const IconData(0xe9fa, fontFamily: 'Phosphor');
  static const spiralFill = IconData(0xe9fa, fontFamily: 'Phosphor Fill');
  static IconData get squaresFour => filled
      ? const IconData(0xe464, fontFamily: 'Phosphor Fill')
      : const IconData(0xe464, fontFamily: 'Phosphor');
  static IconData get stack => filled
      ? const IconData(0xe466, fontFamily: 'Phosphor Fill')
      : const IconData(0xe466, fontFamily: 'Phosphor');
  static const stackFill = IconData(0xe466, fontFamily: 'Phosphor Fill');
  static IconData get stackSimple => filled
      ? const IconData(0xe468, fontFamily: 'Phosphor Fill')
      : const IconData(0xe468, fontFamily: 'Phosphor');
  static const stackSimpleFill = IconData(0xe468, fontFamily: 'Phosphor Fill');
  static IconData get star => filled
      ? const IconData(0xe46a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe46a, fontFamily: 'Phosphor');
  static const starFill = IconData(0xe46a, fontFamily: 'Phosphor Fill');
  static const stopFill = IconData(0xe46c, fontFamily: 'Phosphor Fill');
  static IconData get stop => filled
      ? const IconData(0xe46c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe46c, fontFamily: 'Phosphor');
  static IconData get subtitles => filled
      ? const IconData(0xe1a8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1a8, fontFamily: 'Phosphor');
  static IconData get subtitlesSlash => filled
      ? const IconData(0xe1a6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe1a6, fontFamily: 'Phosphor');
  static IconData get sun => filled
      ? const IconData(0xe472, fontFamily: 'Phosphor Fill')
      : const IconData(0xe472, fontFamily: 'Phosphor');
  static IconData get sunDim => filled
      ? const IconData(0xe474, fontFamily: 'Phosphor Fill')
      : const IconData(0xe474, fontFamily: 'Phosphor');
  static IconData get sunHorizon => filled
      ? const IconData(0xe5b6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe5b6, fontFamily: 'Phosphor');
  static IconData get synagogue => filled
      ? const IconData(0xecec, fontFamily: 'Phosphor Fill')
      : const IconData(0xecec, fontFamily: 'Phosphor');
  static IconData get television => filled
      ? const IconData(0xe754, fontFamily: 'Phosphor Fill')
      : const IconData(0xe754, fontFamily: 'Phosphor');
  static IconData get televisionSimple => filled
      ? const IconData(0xeae6, fontFamily: 'Phosphor Fill')
      : const IconData(0xeae6, fontFamily: 'Phosphor');
  static IconData get terminal => filled
      ? const IconData(0xe47e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe47e, fontFamily: 'Phosphor');
  static IconData get textAUnderline => filled
      ? const IconData(0xed34, fontFamily: 'Phosphor Fill')
      : const IconData(0xed34, fontFamily: 'Phosphor');
  static IconData get textAa => filled
      ? const IconData(0xe6ee, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6ee, fontFamily: 'Phosphor');
  static IconData get textAlignLeft => filled
      ? const IconData(0xe484, fontFamily: 'Phosphor Fill')
      : const IconData(0xe484, fontFamily: 'Phosphor');
  static IconData get textB => filled
      ? const IconData(0xe5be, fontFamily: 'Phosphor Fill')
      : const IconData(0xe5be, fontFamily: 'Phosphor');
  static IconData get textT => filled
      ? const IconData(0xe48a, fontFamily: 'Phosphor Fill')
      : const IconData(0xe48a, fontFamily: 'Phosphor');
  static IconData get textbox => filled
      ? const IconData(0xeb0a, fontFamily: 'Phosphor Fill')
      : const IconData(0xeb0a, fontFamily: 'Phosphor');
  static IconData get thermometer => filled
      ? const IconData(0xe5c6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe5c6, fontFamily: 'Phosphor');
  static IconData get thumbsDown => filled
      ? const IconData(0xe48c, fontFamily: 'Phosphor Fill')
      : const IconData(0xe48c, fontFamily: 'Phosphor');
  static const thumbsDownFill = IconData(0xe48c, fontFamily: 'Phosphor Fill');
  static IconData get thumbsUp => filled
      ? const IconData(0xe48e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe48e, fontFamily: 'Phosphor');
  static const thumbsUpFill = IconData(0xe48e, fontFamily: 'Phosphor Fill');
  static IconData get timer => filled
      ? const IconData(0xe492, fontFamily: 'Phosphor Fill')
      : const IconData(0xe492, fontFamily: 'Phosphor');
  static IconData get translate => filled
      ? const IconData(0xe4a2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4a2, fontFamily: 'Phosphor');
  static IconData get trash => filled
      ? const IconData(0xe4a6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4a6, fontFamily: 'Phosphor');
  static IconData get trashSimple => filled
      ? const IconData(0xe4a8, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4a8, fontFamily: 'Phosphor');
  static IconData get tray => filled
      ? const IconData(0xe4aa, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4aa, fontFamily: 'Phosphor');
  static IconData get tree => filled
      ? const IconData(0xe6da, fontFamily: 'Phosphor Fill')
      : const IconData(0xe6da, fontFamily: 'Phosphor');
  static IconData get trophy => filled
      ? const IconData(0xe67e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe67e, fontFamily: 'Phosphor');
  static IconData get user => filled
      ? const IconData(0xe4c2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4c2, fontFamily: 'Phosphor');
  static const userFill = IconData(0xe4c2, fontFamily: 'Phosphor Fill');
  static IconData get userCircle => filled
      ? const IconData(0xe4c4, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4c4, fontFamily: 'Phosphor');
  static IconData get userGear => filled
      ? const IconData(0xe4cc, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4cc, fontFamily: 'Phosphor');
  static IconData get userMinus => filled
      ? const IconData(0xe4ce, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4ce, fontFamily: 'Phosphor');
  static IconData get userSound => filled
      ? const IconData(0xeca8, fontFamily: 'Phosphor Fill')
      : const IconData(0xeca8, fontFamily: 'Phosphor');
  static const userSoundFill = IconData(0xeca8, fontFamily: 'Phosphor Fill');
  static IconData get usersThree => filled
      ? const IconData(0xe68e, fontFamily: 'Phosphor Fill')
      : const IconData(0xe68e, fontFamily: 'Phosphor');
  static IconData get videoCamera => filled
      ? const IconData(0xe4da, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4da, fontFamily: 'Phosphor');
  static IconData get videoCameraSlash => filled
      ? const IconData(0xe4dc, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4dc, fontFamily: 'Phosphor');
  static IconData get warning => filled
      ? const IconData(0xe4e0, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4e0, fontFamily: 'Phosphor');
  static IconData get warningCircle => filled
      ? const IconData(0xe4e2, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4e2, fontFamily: 'Phosphor');
  static IconData get waveform => filled
      ? const IconData(0xe802, fontFamily: 'Phosphor Fill')
      : const IconData(0xe802, fontFamily: 'Phosphor');
  static IconData get x => filled
      ? const IconData(0xe4f6, fontFamily: 'Phosphor Fill')
      : const IconData(0xe4f6, fontFamily: 'Phosphor');
}
