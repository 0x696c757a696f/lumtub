import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app_preferences.dart';
import 'package:lumtub/dynamic_range.dart';
import 'package:lumtub/player_settings.dart';

void main() {
  test('the log says which range plays and what was offered', () {
    final info = <String, dynamic>{
      'formats': [
        {'format_id': '313', 'height': 2160, 'vcodec': 'vp9', 'dynamic_range': 'SDR'},
        {'format_id': '337', 'height': 2160, 'vcodec': 'vp09.02', 'dynamic_range': 'HDR10'},
        {'format_id': '251', 'vcodec': 'none'},
      ],
      'requested_formats': [
        {'format_id': '313', 'height': 2160, 'vcodec': 'vp9', 'dynamic_range': 'SDR'},
        {'format_id': '251', 'vcodec': 'none'},
      ],
    };
    final line = rangeChoice('abc', info, const PlayerSettings());
    expect(line, contains('picked 313 2160p vp9 SDR'));
    expect(line, contains('1 HDR versions offered (337 2160p vp09.02 HDR10)'));
    expect(line, contains('setting auto'));
    expect(rangeChoice('abc', {'formats': <Object>[]}, const PlayerSettings()),
        contains('no HDR version offered'));
  });

  test('search suggestions are off until turned on', () {
    expect(const AppPreferences().searchSuggestions, isFalse);
    final on = const AppPreferences().copyWith(searchSuggestions: true);
    expect(AppPreferences.fromJson(on.toJson()).searchSuggestions, isTrue);
  });
}
