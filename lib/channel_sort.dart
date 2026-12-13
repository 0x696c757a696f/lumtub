import 'l10n/l10n.dart';
import 'models.dart';
import 'video_repository.dart' show ChannelTab;

/// The order of a channel tab: YouTube's own orders, asked for by the
/// English name the core reads them by (its sort chips, a playlists tab's
/// "Sort by" menu), and by length, which YouTube does not offer: the whole
/// tab is read and ordered here. Popular and Oldest are ordered here too on
/// a tab that comes without their chips.
enum ChannelSort {
  latest('Latest', 'Latest'),
  popular('Popular', 'Popular'),
  oldest('Oldest', 'Oldest'),
  longest('Longest', null),
  shortest('Shortest', null),

  /// A playlists tab's playlists by their newest video.
  lastVideoAdded('Last video added', 'Last video added');

  const ChannelSort(this._label, this.youtubeName);
  final String _label;

  /// The order's name in YouTube's English interface; null for an order
  /// made here from the newest-first listing.
  final String? youtubeName;
  String get label => tr(_label);

  /// How the videos rank, highest first, for an order made here. A video
  /// of unknown length, such as an upcoming stream, comes last either way.
  /// Oldest has none: it turns the newest-first list around.
  double Function(VideoItem item)? get rank => switch (this) {
        longest => (item) => (item.duration ?? -1).toDouble(),
        shortest => (item) => -(item.duration ?? _unknown).toDouble(),
        popular => (item) => (item.viewCount ?? -1).toDouble(),
        _ => null,
      };
  static const _unknown = 1 << 40;

  /// Whether YouTube never offers this order, so it is always made here.
  bool get madeHere => youtubeName == null;

  /// Whether this order can be made here from the tab read newest first,
  /// when YouTube does not offer it.
  bool get canBeMadeHere => this != latest && this != lastVideoAdded;

  /// How many videos one reading of the tab takes in, for an order made
  /// here; scrolling to the end reads on from there.
  static const wholeTab = 2000;

  /// Whether this order fits [tab]. Every Short is about as short as the
  /// next, so they are not ordered by length; a playlists tab is ordered
  /// by when a playlist was made or last got a video.
  bool fits(ChannelTab tab) => switch (tab) {
        ChannelTab.videos || ChannelTab.live => this != lastVideoAdded,
        ChannelTab.shorts => this == latest || this == popular || this == oldest,
        ChannelTab.playlists => this == latest || this == lastVideoAdded,
        _ => false,
      };

  /// Whether [tab] has orders to choose from.
  static bool sortable(ChannelTab tab) => ChannelSort.values.where((v) => v.fits(tab)).length > 1;
}
