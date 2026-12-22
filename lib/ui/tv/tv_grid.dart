import 'dart:math';

import 'package:flutter/rendering.dart';

import 'tv_layout.dart';
import 'tv_video_card.dart';

/// Lays TV cards out in rows of as many [TvLayout.cardWidth] cards as fit,
/// four on a TV with the side menu closed. The gap leaves room for a
/// focused card to grow without covering its neighbours.
class TvGridDelegate extends SliverGridDelegate {
  const TvGridDelegate(this.scaler, {this.padding = 0});
  final TextScaler scaler;

  /// The room a skin leaves round each card.
  final double padding;

  /// How many cards a row [width] wide holds.
  static int columnsFor(double width) =>
      max(1, ((width + TvLayout.gap) / (TvLayout.cardWidth + TvLayout.gap)).floor());

  @override
  SliverGridLayout getLayout(SliverConstraints constraints) {
    const gap = TvLayout.gap;
    final width = constraints.crossAxisExtent;
    final columns = columnsFor(width);
    final itemWidth = (width - gap * (columns - 1)) / columns;
    final itemHeight = TvVideoCard.heightFor(itemWidth, scaler, padding: padding);
    return SliverGridRegularTileLayout(
      crossAxisCount: columns,
      mainAxisStride: itemHeight + gap * 1.5,
      crossAxisStride: itemWidth + gap,
      childMainAxisExtent: itemHeight,
      childCrossAxisExtent: itemWidth,
      reverseCrossAxis: axisDirectionIsReversed(constraints.crossAxisDirection),
    );
  }

  @override
  bool shouldRelayout(TvGridDelegate oldDelegate) =>
      oldDelegate.scaler != scaler || oldDelegate.padding != padding;
}
