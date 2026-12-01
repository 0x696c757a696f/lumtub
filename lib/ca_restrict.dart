/// 限制 CA 信任范围: the jurisdictions whose certificate authorities the
/// app refuses anywhere in a site's certificate chain (native core
/// pins.rs, yt-dlp's plugin). The groups follow a threat model (state
/// censorship, arrests over circumvention and known HTTPS interception);
/// they say where an authority is, not that it misbehaved.
abstract final class CaRestrict {
  /// The levels, in the order offered.
  static const levels = ['off', 'core', 'extended', 'all', 'custom'];

  static const core = [
    'CN', 'HK', 'MO', 'KP', 'MM', 'VN', 'AF', 'KZ', 'TM', 'TJ', 'UZ', 'RU', 'BY', //
    'AZ', 'IR', 'SA', 'AE', 'SY', 'EG', 'LY', 'SD', 'ER', 'GQ', 'CU', 'VE',
  ];

  static const extended = [
    'LA', 'KH', 'TH', 'BN', 'PK', 'KG', 'TR', 'BH', 'QA', 'OM', 'KW', 'IQ', 'YE', //
    'DZ', 'ET', 'RW', 'DJ', 'SO', 'SS', 'TD', 'BI', 'CM', 'CF', 'CG', 'CD', 'UG',
    'ZW', 'ML', 'NE', 'BF', 'GN', 'GA', 'AO', 'SZ', 'TZ', 'TG', 'NI', 'HT',
  ];

  /// Reviewed separately: regulation or a state-run public CA, not by
  /// themselves a reason to distrust their authorities.
  static const review = ['IN', 'ID', 'SG', 'MY', 'TN', 'HU', 'JO', 'MA'];

  /// The countries [level] restricts; [custom] is the user's own list.
  static List<String> countries(String level, String custom) => switch (level) {
        'core' => core,
        'extended' => const [...core, ...extended],
        'all' => const [...core, ...extended, ...review],
        'custom' => parse(custom),
        _ => const [],
      };

  /// The two-letter codes in [text], upper case, each once, in order;
  /// anything else is left out.
  static List<String> parse(String text) {
    final seen = <String>{};
    for (final word in text.split(RegExp(r'[^A-Za-z]+'))) {
      if (word.length == 2) seen.add(word.toUpperCase());
    }
    return seen.toList();
  }
}
