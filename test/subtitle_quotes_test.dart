import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/ui/pages/watch_page.dart';

void main() {
  test('Chinese faces are told from Western ones', () {
    for (final f in [
      'Noto Sans SC',
      'Noto Sans CJK SC',
      'Microsoft YaHei',
      'PingFang SC',
      'SimSun'
    ]) {
      expect(quotesWideIn(f), isTrue, reason: f);
    }
    for (final f in ['Inter', 'Noto Sans', 'Arial', 'Segoe UI', 'Roboto']) {
      expect(quotesWideIn(f), isFalse, reason: f);
    }
  });

  test('full-width quotes stay only in Chinese, Japanese and Korean lines', () {
    for (final l in ['zh', 'zh-Hans', 'zh-TW', 'ja', 'ko', '']) {
      expect(cjkLanguage(l), isTrue, reason: l);
    }
    for (final l in ['en', 'en-US', 'fr', 'ru', 'pl']) {
      expect(cjkLanguage(l), isFalse, reason: l);
    }
  });
}
