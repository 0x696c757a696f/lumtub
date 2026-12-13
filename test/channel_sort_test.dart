import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/channel_sort.dart';
import 'package:lumtub/video_repository.dart';

void main() {
  test('each tab offers the orders YouTube has for it or that can be made here', () {
    List<ChannelSort> of(ChannelTab tab) => ChannelSort.values.where((v) => v.fits(tab)).toList();
    const length = [ChannelSort.longest, ChannelSort.shortest];
    const youtube = [ChannelSort.latest, ChannelSort.popular, ChannelSort.oldest];
    expect(of(ChannelTab.videos), [...youtube, ...length]);
    expect(of(ChannelTab.live), [...youtube, ...length]);
    expect(of(ChannelTab.shorts), youtube);
    expect(of(ChannelTab.playlists), [ChannelSort.latest, ChannelSort.lastVideoAdded]);
    for (final tab in [ChannelTab.releases, ChannelTab.podcasts, ChannelTab.posts]) {
      expect(ChannelSort.sortable(tab), isFalse, reason: tab.name);
    }
  });

  test('only orders YouTube never offers are always made here', () {
    expect([
      for (final v in ChannelSort.values)
        if (v.madeHere) v
    ], [
      ChannelSort.longest,
      ChannelSort.shortest
    ]);
    expect([
      for (final v in ChannelSort.values)
        if (!v.canBeMadeHere) v
    ], [
      ChannelSort.latest,
      ChannelSort.lastVideoAdded
    ]);
    expect(ChannelSort.lastVideoAdded.youtubeName, 'Last video added');
  });
}
