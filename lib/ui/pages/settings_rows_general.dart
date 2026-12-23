part of 'settings_sections.dart';

/// The rows of the groups under General.
extension _GeneralRows on _Rows {
  List<SettingSection> get style => [
        SettingSection(entries: [
          SettingEntry(
              tr('Language'),
              (context) => PopupItem<AppLanguage>(
                    title: tr('Language'),
                    leading: _icon(AppIcons.translate),
                    value: appearance.language,
                    values: [for (final l in AppLanguage.selectable) (l, l.label)],
                    onSelected: (language) =>
                        changeLanguage(context, appearance.copyWith(language: language)),
                  ),
              subtitle: 'Language 语言 English 简体中文'),
          SettingEntry(
              tr('Skins'),
              (context) => NormalItem(
                    title: tr('Skins'),
                    subtitle: tr('Current: {0}', [
                      SkinLibrary.instance.byId(appearance.skin)?.nameIn(currentLanguage.tag) ??
                          tr('Legacy')
                    ]),
                    leading: _icon(AppIcons.paintBrush),
                    trailing: CircleAvatar(radius: 12, backgroundColor: controller.accentColor),
                    onTap: () => openSkins(context, controller),
                    // Theme mode and the app theme (accent color) are chosen on
                    // the skins page.
                  ),
              subtitle:
                  '${tr('skin theme y2k retro aero chrome pixel classic window frame title bar menu bar')} ${tr('color scheme theme rice paper candlelight ink bamboo rime pine soot night voyage dusk hills falling petals sandstone high contrast')} ${tr('Custom color')} ${tr('theme color palette dynamic color')} ${tr('Theme mode')} ${tr('dark light sunrise sunset schedule night')}'),
          if (Platform.isWindows || Platform.isLinux || Platform.isMacOS || Platform.isAndroid)
            SettingEntry(
                tr('App icon'),
                (context) => NormalItem(
                      title: tr('App icon'),
                      subtitle: tr('Current: {0}. {1}', [
                        appearance.appIcon.label,
                        Platform.isAndroid
                            ? tr('The home screen icon; your launcher may take a moment to show it')
                            : Platform.isMacOS
                                ? tr(
                                    'Shown in the Dock while Lumtub runs; when it is closed the Dock shows the classic one')
                                : tr(
                                    'The icon on the window, taskbar and tray; the installed program keeps the classic one'),
                      ]),
                      leading: ClipRRect(
                        borderRadius: BorderRadius.circular(5),
                        child: Image.asset(appearance.appIcon.preview, width: 24, height: 24),
                      ),
                      onTap: () => pickFromDialog<AppIcon>(
                        context,
                        title: tr('App icon'),
                        value: appearance.appIcon,
                        values: _enumValues(AppIcon.values, (i) => i.label),
                        onSelected: (icon) =>
                            saveLooks(controller.appearance.copyWith(appIcon: icon)),
                      ),
                    ),
                subtitle: tr('logo launcher dock taskbar tray icon')),
          SettingEntry(
              tr('App font'),
              (context) => NormalItem(
                    title: tr('App font'),
                    subtitle: tr('{0} · font size {1}%', [
                      fontChoices
                              .where((f) => f.$1 == appearance.fontFamily)
                              .map((f) => f.$2)
                              .firstOrNull ??
                          tr('System default'),
                      (appearance.textScale * 100).round()
                    ]),
                    leading: _icon(AppIcons.textbox),
                    page: true,
                    onTap: () => openFontSettings(context, controller),
                  ),
              subtitle: tr('Font size text size')),
          SettingEntry(
              tr('Pure black theme'),
              (context) => SwitchItem(
                    title: tr('Pure black theme'),
                    subtitle: tr('Pure black background in dark mode'),
                    leading: _icon(AppIcons.moon),
                    value: appearance.pureBlack,
                    onChanged: (v) => saveLooks(appearance.copyWith(pureBlack: v)),
                  ),
              subtitle: 'AMOLED'),
          SettingEntry(
              tr('Compact mode'),
              (context) => SwitchItem(
                    title: tr('Compact mode'),
                    subtitle: tr('Tighter lists, menus and settings rows, so more fits on screen'),
                    leading: _icon(AppIcons.rows),
                    value: appearance.compact,
                    onChanged: (v) => saveLooks(appearance.copyWith(compact: v)),
                  ),
              subtitle: tr('spacing density')),
          SettingEntry(
              tr('Low resource mode'),
              (context) => SwitchItem(
                    title: tr('Low resource mode'),
                    subtitle: tr(
                        'No animations, the smallest thumbnails, nothing loaded while the pointer rests on a video, and a smaller image cache. For older computers or to save laptop battery'),
                    leading: _icon(AppIcons.gauge),
                    value: appearance.lowResource,
                    onChanged: (v) => saveLooks(appearance.copyWith(lowResource: v)),
                  ),
              subtitle: tr('battery performance low end memory smooth')),
        ]),
        SettingSection(heading: tr('Warm light'), entries: [
          SettingEntry(
              tr('Warm light'),
              (context) => NormalItem(
                    title: tr('Warm light'),
                    subtitle: tr(
                        'Now: {0}. Lays a warm light over the whole window, video included, with less blue; black stays black and white turns warm like paper',
                        [_eyeCareLabel(appearance)]),
                    leading: _icon(AppIcons.eye),
                    onTap: () => pickFromDialog<EyeCare>(
                      context,
                      title: tr('Warm light'),
                      value: appearance.eyeCare,
                      values: _enumValues(EyeCare.values, (e) => e.label),
                      onSelected: (care) async {
                        if (care != EyeCare.hours) {
                          return saveLooks(appearance.copyWith(eyeCare: care));
                        }
                        final hours = await _pickHours(context, tr('Warm light hours'),
                            appearance.eyeCareStart, appearance.eyeCareEnd);
                        if (hours != null) {
                          saveLooks(controller.appearance.copyWith(
                              eyeCare: care, eyeCareStart: hours.$1, eyeCareEnd: hours.$2));
                        }
                      },
                    ),
                  ),
              subtitle: tr('eye care warm blue light night mode night light color temperature')),
          if (appearance.eyeCare == EyeCare.hours)
            SettingEntry(
                tr('Warm light hours'),
                (context) => NormalItem(
                      title: tr('Warm light hours'),
                      subtitle: _hoursLabel(appearance.eyeCareStart, appearance.eyeCareEnd),
                      leading: _icon(AppIcons.clock),
                      onTap: () async {
                        final hours = await _pickHours(context, tr('Warm light hours'),
                            appearance.eyeCareStart, appearance.eyeCareEnd);
                        if (hours != null) {
                          saveLooks(controller.appearance
                              .copyWith(eyeCareStart: hours.$1, eyeCareEnd: hours.$2));
                        }
                      },
                    )),
          if (appearance.eyeCare != EyeCare.off)
            SettingEntry(
                tr('Color temperature'),
                (context) => NormalItem(
                      title: tr('Color temperature'),
                      subtitle: tr('{0} K, lower is warmer; on a schedule it changes over an hour',
                          [AppearanceSettings.kelvinOf(appearance.warmth)]),
                      leading: _icon(AppIcons.sun),
                      onTap: () => pickWithSlider(
                        context,
                        title: tr('Color temperature'),
                        value:
                            (AppearanceSettings.kelvinOf(appearance.warmth) / 100).roundToDouble() *
                                100,
                        min: 1900,
                        max: 6000,
                        divisions: 41,
                        suffix: ' K',
                        onSelected: (v) => saveLooks(
                            appearance.copyWith(warmth: AppearanceSettings.warmthOf(v.round()))),
                      ),
                    ),
                subtitle: tr('eye care warm blue light night mode night light color temperature')),
        ]),
        SettingSection(heading: tr('Videos'), entries: [
          SettingEntry(
              tr('Video list style'),
              (context) => PopupItem<VideoLayout>(
                    title: tr('Video list style'),
                    leading: _icon(AppIcons.listDashes),
                    value: appearance.layout,
                    values: _enumValues(VideoLayout.values, (l) => l.label),
                    onSelected: (v) => saveLooks(appearance.copyWith(layout: v)),
                  ),
              subtitle: tr('list grid text only layout')),
          SettingEntry(
              tr('Video card width'),
              (context) => NormalItem(
                    title: tr('Minimum video card width'),
                    subtitle: tr('Current: {0} px. Smaller fits more videos per row',
                        [appearance.cardWidth.round()]),
                    leading: _icon(AppIcons.gridFour),
                    onTap: () => pickWithSlider(context,
                        title: tr('Minimum video card width'),
                        value: appearance.cardWidth,
                        min: 180,
                        max: 420,
                        divisions: 24,
                        suffix: tr(' px'),
                        onSelected: (v) => saveLooks(appearance.copyWith(cardWidth: v))),
                  ),
              subtitle: tr('column width columns')),
          SettingEntry(
              tr('Thumbnail quality'),
              (context) => NormalItem(
                    title: tr('Thumbnail quality'),
                    subtitle: appearance.lowResource
                        ? tr('Set by Low resource mode')
                        : tr('Current: {0}', [appearance.thumbnailQuality.label]),
                    enabled: !appearance.lowResource,
                    leading: _icon(AppIcons.image),
                    onTap: () => pickFromDialog<ThumbnailQuality>(
                      context,
                      title: tr('Thumbnail quality'),
                      value: appearance.thumbnailQuality,
                      values: _enumValues(ThumbnailQuality.values, (q) => q.label),
                      onSelected: (v) => saveLooks(appearance.copyWith(thumbnailQuality: v)),
                    ),
                  ),
              subtitle: tr('Thumbnail')),
          SettingEntry(
              tr('Use dark theme on the video page'),
              (context) => SwitchItem(
                    title: tr('Use dark theme on the video page'),
                    leading: _icon(AppIcons.circleHalf),
                    value: appearance.darkWatchPage,
                    onChanged: (v) => saveLooks(appearance.copyWith(darkWatchPage: v)),
                  )),
        ]),
        SettingSection(heading: tr('Animation'), entries: [
          SettingEntry(
              tr('Page transitions'),
              (context) => NormalItem(
                    title: tr('Page transitions'),
                    subtitle: tr('Current: {0}', [appearance.transition.label]),
                    leading: _icon(AppIcons.spiral),
                    onTap: () => pickFromDialog<PageTransition>(
                      context,
                      title: tr('Page transitions'),
                      value: appearance.transition,
                      values: _enumValues(PageTransition.values, (t) => t.label),
                      onSelected: (v) => saveLooks(appearance.copyWith(transition: v)),
                    ),
                  )),
          SettingEntry(
              tr('Reduce animations'),
              (context) => NormalItem(
                    title: tr('Reduce animations'),
                    subtitle: appearance.lowResource
                        ? tr('Set by Low resource mode')
                        : tr(
                            'Current: {0}{1}. With fewer animations, page changes, expanding sections and hover effects finish at once',
                            [
                                appearance.motion.label,
                                appearance.motion == MotionPreference.system
                                    ? (Motion.reduced
                                        ? tr(' (animations are off in the system)')
                                        : tr(' (animations are on in the system)'))
                                    : '',
                              ]),
                    enabled: !appearance.lowResource,
                    leading: _icon(AppIcons.videoCameraSlash),
                    onTap: () => pickFromDialog<MotionPreference>(
                      context,
                      title: tr('Reduce animations'),
                      value: appearance.motion,
                      values: _enumValues(MotionPreference.values, (m) => m.label),
                      onSelected: (v) => saveLooks(appearance.copyWith(motion: v)),
                    ),
                  ),
              subtitle: tr('animation motion reduce motion accessibility')),
        ]),
        SettingSection(heading: tr('Home'), entries: [
          SettingEntry(
              tr('Default start page'),
              (context) => PopupItem<String>(
                    title: tr('Default start page'),
                    leading: _icon(AppIcons.house),
                    value: prefs.startPage,
                    values: startPages,
                    onSelected: (v) => savePrefs(prefs.copyWith(startPage: v)),
                  )),
          SettingEntry(
              tr('Navigation bar style'),
              (context) => PopupItem<NavigationStyle>(
                    title: tr('Navigation bar style'),
                    leading: _icon(AppIcons.sidebar),
                    value: appearance.navigation,
                    values: _enumValues(NavigationStyle.values, (n) => n.label),
                    onSelected: (v) => saveLooks(appearance.copyWith(navigation: v)),
                  ),
              subtitle: tr('sidebar bottom bar')),
          // Phones and TVs watch without the rail already.
          if (!touchFirst || Device.tablet)
            SettingEntry(
                tr('Hide the side rail while watching'),
                (context) => SwitchItem(
                      title: tr('Hide the side rail while watching'),
                      subtitle: tr(
                          'The video gets its room, as on YouTube; theater mode always hides it'),
                      leading: _icon(AppIcons.sidebar),
                      value: appearance.watchHidesRail,
                      onChanged: (v) => saveLooks(appearance.copyWith(watchHidesRail: v)),
                    ),
                subtitle: tr('sidebar bottom bar')),
          // Phones show the pages as tabs along the bottom instead.
          if (!touchFirst || Device.tablet || Device.tv)
            SettingEntry(
                tr('Side rail icons only'),
                (context) => SwitchItem(
                      title: tr('Side rail icons only'),
                      subtitle: tr(
                          'Hides the page names so the rail is narrower; pointing at an icon shows its name'),
                      leading: _icon(AppIcons.sidebar),
                      value: appearance.railIconsOnly,
                      onChanged: (v) => saveLooks(appearance.copyWith(railIconsOnly: v)),
                    ),
                subtitle: tr('sidebar bottom bar')),
          if (!touchFirst)
            SettingEntry(
                tr('Show bottom status bar'),
                (context) => SwitchItem(
                      title: tr('Show bottom status bar'),
                      subtitle: tr('libmpv version and status at the bottom of the window'),
                      leading: _icon(AppIcons.lineSegment),
                      value: appearance.showStatusBar,
                      onChanged: (v) => saveLooks(appearance.copyWith(showStatusBar: v)),
                    )),
        ]),
        SettingSection(heading: tr('Window'), entries: [
          if (WindowGlass.possible)
            SettingEntry(
                tr('Window transparency'),
                (context) => SwitchItem(
                      title: Platform.isAndroid
                          ? tr('See the wallpaper through the app')
                          : tr('See the desktop through the window'),
                      subtitle: tr(
                          'Glass like Windows 7 under any skin; how clear, where and blur are on the Skins page'),
                      leading: _icon(AppIcons.browsers),
                      value: appearance.windowGlass,
                      onChanged: (v) =>
                          controller.saveAppearance(controller.appearance.copyWith(windowGlass: v)),
                      onTap: () => openSkins(context, controller),
                    ),
                subtitle: tr(
                    'transparent translucent glass aero acrylic mica blur frosted desktop wallpaper see-through')),
          // The title bar and menu bar of every skin, whichever is chosen.
          if (WindowFrame.supported)
            SettingEntry(
                tr('Use the system title bar'),
                (context) => SwitchItem(
                      title: tr('Use the system title bar'),
                      subtitle: tr(
                          'Keep the usual window frame instead of the title bar and menu bar a skin draws'),
                      leading: _icon(AppIcons.browsers),
                      value: appearance.systemTitleBar,
                      onChanged: (v) =>
                          saveLooks(controller.appearance.copyWith(systemTitleBar: v)),
                    ),
                subtitle: tr('window frame title bar menu bar')),
          // On macOS the menus live in the system's menu bar, so these only
          // mean something under the skins that draw their own.
          if (WindowFrame.supported &&
              !appearance.systemTitleBar &&
              (!Platform.isMacOS ||
                  drawsMenuBar(SkinLibrary.instance.byId(appearance.skin),
                      systemTitleBar: false))) ...[
            SettingEntry(
                tr('Hide the title bar'),
                (context) => SwitchItem(
                      title: tr('Hide the title bar'),
                      subtitle: tr('The window buttons move into the menu bar. Turns off “{0}”',
                          [tr('Hide the menu bar')]),
                      leading: _icon(AppIcons.rows),
                      value: appearance.hideTitleBar && !appearance.hideMenuBar,
                      onChanged: (v) => saveLooks(controller.appearance
                          .copyWith(hideTitleBar: v, hideMenuBar: v ? false : null)),
                    ),
                subtitle: tr('window frame title bar menu bar')),
            // The legacy look has a menu bar only while its title bar is
            // hidden, so there is no menu bar of its own to hide.
            if (appearance.skin.isNotEmpty)
              SettingEntry(
                  tr('Hide the menu bar'),
                  (context) => SwitchItem(
                        title: tr('Hide the menu bar'),
                        subtitle: tr(
                            'More room for pages and videos. Alt or the menu button in the title bar shows it for a moment; keyboard shortcuts still work. Turns off “{0}”',
                            [tr('Hide the title bar')]),
                        leading: _icon(AppIcons.rows),
                        value: appearance.hideMenuBar,
                        onChanged: (v) => saveLooks(controller.appearance
                            .copyWith(hideMenuBar: v, hideTitleBar: v ? false : null)),
                      ),
                  subtitle: tr('window frame title bar menu bar')),
          ],
          if (!Platform.isAndroid && !Platform.isIOS)
            SettingEntry(
                tr('Minimize to tray on close'),
                (context) => SwitchItem(
                      title: tr('Minimize to tray on close'),
                      subtitle: tr(
                          'The close button hides the window to the tray icon and playback continues; exit from the tray menu'),
                      leading: _icon(AppIcons.layout),
                      value: prefs.closeToTray,
                      onChanged: (v) => savePrefs(prefs.copyWith(closeToTray: v)),
                    ),
                subtitle: tr('tray background playback')),
          if (!Platform.isAndroid && !Platform.isIOS)
            SettingEntry(
                tr('Minimize to tray'),
                (context) => SwitchItem(
                      title: tr('Minimize to tray'),
                      subtitle: tr(
                          'Minimizing hides the window to the tray icon and takes it off the taskbar; click the icon to bring it back'),
                      leading: _icon(AppIcons.minus),
                      value: prefs.minimizeToTray,
                      onChanged: (v) => savePrefs(prefs.copyWith(minimizeToTray: v)),
                    ),
                subtitle: tr('tray background playback')),
          if (AppWindow.waylandDesktop && controller.directories != null)
            SettingEntry(
                tr('X11 compatibility mode'),
                (context) =>
                    _X11ModeSwitch(controller: controller, data: controller.directories!.data),
                subtitle: tr('Wayland on top picture in picture')),
        ]),
      ];

  List<SettingSection> get network => [
        SettingSection(entries: [
          SettingEntry(tr('Network proxy'), (context) {
            final proxy = controller.proxy;
            final now = proxy.url == null
                ? tr('Currently connecting directly')
                : tr('Currently using {0}{1}', [proxy.url, '']);
            return NormalItem(
              title: tr('Network proxy'),
              subtitle: tr('{0}. {1}', [settings.proxyMode.label, now]),
              leading: _icon(AppIcons.lockKey),
              onTap: () => pickFromDialog<ProxyMode>(
                context,
                title: tr('Network proxy'),
                value: settings.proxyMode,
                values: _enumValues(ProxyMode.values, (m) => m.label),
                onSelected: (mode) async {
                  if (mode != ProxyMode.custom) return save(settings.copyWith(proxyMode: mode));
                  await _editProxy(context, controller);
                },
              ),
            );
          }, subtitle: tr('proxy Clash v2rayN system proxy http-proxy')),
          SettingEntry(
              tr('Encrypted DNS'),
              (context) => NormalItem(
                    title: tr('Encrypted DNS'),
                    subtitle: tr(
                        "Current: {0}. On a direct connection, host names are looked up over DNS-over-HTTPS so DNS can't be tampered with; if the server can't be reached, the system DNS is used. Through a proxy the proxy looks names up and this has no effect. Keep it off with Clash's TUN/fake-ip mode",
                        [DnsServer.label(settings.dnsServer, settings.dnsCustomUrl)]),
                    leading: _icon(AppIcons.hardDrives),
                    onTap: () => pickFromDialog<String>(
                      context,
                      title: tr('Encrypted DNS'),
                      value: settings.dnsServer,
                      values: [
                        ('', DnsServer.label('', '')),
                        for (final server in DnsServer.presets) (server.id, server.name),
                        (DnsServer.custom, tr('Custom…')),
                      ],
                      onSelected: (id) async {
                        var custom = settings.dnsCustomUrl;
                        if (id == DnsServer.custom) {
                          final url = await _editDnsUrl(context, custom);
                          if (url == null) return;
                          custom = url;
                        }
                        await controller
                            .saveSettings(settings.copyWith(dnsServer: id, dnsCustomUrl: custom));
                        final server = DnsServer.of(id, custom);
                        if (server != null && context.mounted) await _testDns(context, server);
                      },
                    ),
                  ),
              subtitle: tr('DNS DoH DNS-over-HTTPS Cloudflare Google Quad9 encrypted poisoning')),
          SettingEntry(tr('IPv4 only'), (context) {
            final modes = [
              ('auto', tr('Automatic (default)')),
              ('ipv4', tr('Always IPv4')),
              ('any', tr('IPv4 and IPv6')),
            ];
            return NormalItem(
              title: tr('IPv4 only'),
              subtitle: tr(
                  "Now: {0}. Whether yt-dlp connects over IPv4 only. Automatic checks at start whether IPv6 reaches YouTube and keeps to IPv4 when it doesn't, so a network with IPv6 addresses that don't work doesn't slow every video down; behind a proxy the proxy decides",
                  [labelOf(modes, settings.ipVersion)]),
              leading: _icon(AppIcons.globe),
              onTap: () => pickFromDialog<String>(context,
                  title: tr('IPv4 only'),
                  value: settings.ipVersion,
                  values: modes,
                  onSelected: (value) => save(settings.copyWith(ipVersion: value))),
            );
          }, subtitle: tr('IPv4 IPv6 force-ipv4 slow start network')),
          SettingEntry(
              tr('Ask again with my account when blocked'),
              (context) => SwitchItem(
                    title: tr('Ask again with my account when blocked'),
                    subtitle: tr(
                        "When YouTube takes this network for a bot, the video you open or download is asked for once more with the browser sign-in's account, and for the next 30 minutes videos are asked for with the account right away (at most 20 times an hour). YouTube then knows the account watched it, and an account used often from a shared address may be flagged too"),
                    leading: _icon(AppIcons.keyFill),
                    value: settings.signInWhenBlocked,
                    onChanged: (v) => save(settings.copyWith(signInWhenBlocked: v)),
                  ),
              subtitle: tr('bot not a bot blocked sign in cookies account')),
        ]),
        SettingSection(entries: [
          SettingEntry(tr('Certificate authorities'), (context) {
            final roots = [
              ('mozilla', tr('Mozilla, the list Firefox uses (default)')),
              ('google', tr('Google (the list Chrome uses)')),
              ('system', tr('System')),
            ];
            return NormalItem(
              title: tr('Certificate authorities'),
              subtitle: tr(
                  'Now: {0}. With Mozilla or Google, only the certificate authorities on that list are trusted, not root certificates added to the system; certificates must be publicly logged (Certificate Transparency), and YouTube and Google are reached only through Google\'s own keys, so a forged certificate is refused. Where a company network, antivirus or proxy tool inspects HTTPS on purpose, choose System. yt-dlp, videos and live streams follow it too; Piped and Invidious servers do not',
                  [labelOf(roots, settings.certificateRoots)]),
              leading: _icon(AppIcons.sealCheck),
              onTap: () => pickFromDialog<String>(context,
                  title: tr('Certificate authorities'),
                  value: settings.certificateRoots,
                  values: roots,
                  onSelected: (value) => save(settings.copyWith(certificateRoots: value))),
            );
          }, subtitle: tr('certificate CA root TLS HTTPS Mozilla Google Chrome Firefox')),
          SettingEntry(tr('Restricted CA trust'), (context) {
            final levels = [
              ('off', tr('Off (default)')),
              ('core', tr('Core: {0} countries and regions', ['${CaRestrict.core.length}'])),
              (
                'extended',
                tr('Extended: {0} countries and regions',
                    ['${CaRestrict.core.length + CaRestrict.extended.length}'])
              ),
              (
                'all',
                tr('Extended and under review: {0}', [
                  '${CaRestrict.core.length + CaRestrict.extended.length + CaRestrict.review.length}'
                ])
              ),
              ('custom', tr('My own list')),
            ];
            final countries = settings.restrictedCountries;
            return NormalItem(
              title: tr('Restricted CA trust'),
              subtitle: tr(
                  'Now: {0}. Refuses any site whose verified certificate chain holds a certificate authority of these jurisdictions, cross-signed ones included, for example a state that could order a forged certificate. Grouped by censorship and known HTTPS interception, not by any authority\'s own record; sites certified there will not open. Applies to every list, System too',
                  [
                    countries.isEmpty
                        ? labelOf(levels, settings.caRestrict)
                        : '${labelOf(levels, settings.caRestrict)} (${countries.join(' ')})'
                  ]),
              leading: _icon(AppIcons.shield),
              onTap: () async {
                // Picking My own list again edits it, so the dialog is not
                // pickFromDialog, which ignores the current choice.
                final value = await showAppDialog<String>(
                    context: context,
                    builder: (_) => SelectDialog<String>(
                        value: settings.caRestrict,
                        values: levels,
                        title: tr('Restricted CA trust')));
                if (value == null || !context.mounted) return;
                if (value != 'custom') {
                  if (value != settings.caRestrict) save(settings.copyWith(caRestrict: value));
                  return;
                }
                final initial = settings.caRestrictCustom.isNotEmpty
                    ? settings.caRestrictCustom
                    : CaRestrict.core.join(' ');
                final text = await promptText(context,
                    title: tr('My own list'),
                    hint: tr('Country codes, such as CN HK RU'),
                    confirm: tr('Save'),
                    initial: initial);
                if (text == null) return;
                save(settings.copyWith(
                    caRestrict: 'custom', caRestrictCustom: CaRestrict.parse(text).join(' ')));
              },
            );
          },
              subtitle:
                  tr('restricted CA trust jurisdiction country certificate authority China MITM')),
          SettingEntry(tr('Post-quantum encryption'), (context) {
            final modes = [
              ('prefer', tr('Prefer (default)')),
              ('off', tr('Off')),
              ('require', tr('Require')),
            ];
            final about = tr(
                "Now: {0}. Lumtub's HTTPS connections (YouTube's pages and data, yt-dlp, videos and live streams, encrypted DNS, updates) offer the X25519MLKEM768 key exchange first, which a future quantum computer can't break; servers without it use a classic exchange. Require refuses servers without it and TLS 1.2. Piped and Invidious servers are not covered",
                [labelOf(modes, settings.postQuantum)]);
            final warning = settings.postQuantum == 'require'
                ? tr(
                    "With Require, videos don't play and updates aren't found: YouTube's video servers and GitHub don't offer post-quantum encryption yet")
                : null;
            return NormalItem(
              title: tr('Post-quantum encryption'),
              subtitle: warning == null ? about : '$about\n$warning',
              leading: _icon(AppIcons.lockSimple),
              onTap: () => pickFromDialog<String>(context,
                  title: tr('Post-quantum encryption'),
                  value: settings.postQuantum,
                  values: modes,
                  onSelected: (value) => save(settings.copyWith(postQuantum: value))),
            );
          }, subtitle: tr('post-quantum quantum ML-KEM Kyber X25519MLKEM768 TLS 1.3 key exchange')),
          SettingEntry(
              tr('Key exchange by site'),
              (context) => NormalItem(
                    title: tr('Key exchange by site'),
                    subtitle: tr('What each site agreed on the last time Lumtub connected to it'),
                    leading: _icon(AppIcons.key),
                    onTap: () => _showTlsSeen(context),
                  ),
              subtitle: tr('post-quantum TLS key exchange X25519MLKEM768 sites hosts')),
        ]),
        SettingSection(heading: tr('Playback source'), entries: [
          SettingEntry(
              tr('Playback source'),
              (context) => NormalItem(
                    title: tr('Playback source'),
                    subtitle: tr(
                        'Current: {0}{1}. Piped and Invidious servers fetch videos from YouTube for you, which avoids rate limits, but they will know which videos you watch. On failure, for livestreams, or when subtitles are on, connect directly to YouTube. When YouTube returns 429, they are tried automatically.',
                        [
                          settings.playbackSource.label,
                          switch (settings.playbackSource) {
                            PlaybackSource.pipedCustom => ' ${settings.pipedServer}',
                            PlaybackSource.invidiousCustom => ' ${settings.invidiousServer}',
                            _ => ''
                          }
                        ]),
                    leading: _icon(AppIcons.hardDrives),
                    onTap: () => pickFromDialog<PlaybackSource>(
                      context,
                      title: tr('Playback source'),
                      value: settings.playbackSource,
                      values: _enumValues(PlaybackSource.values, (s) => s.label),
                      onSelected: (source) async {
                        if (!source.isCustom) {
                          return save(settings.copyWith(playbackSource: source));
                        }
                        if (context.mounted) {
                          await openRelayServers(context, controller, source.relay!);
                        }
                      },
                    ),
                  ),
              subtitle: tr('Piped Invidious server rate limit instance instance 429')),
          SettingEntry(
              tr('Fall back to Piped or Invidious when YouTube refuses'),
              (context) => SwitchItem(
                    title: tr('Fall back to Piped or Invidious when YouTube refuses'),
                    subtitle: tr(
                        'When YouTube answers with a bot check, a rate limit or a refusal, play the video from a public Piped or Invidious server instead. That server learns which video you watch. When off, the error is shown instead'),
                    leading: _icon(AppIcons.hardDrives),
                    value: settings.relayFallback,
                    onChanged: (v) => save(settings.copyWith(relayFallback: v)),
                  ),
              subtitle: tr('Piped Invidious fallback privacy bot check 429')),
          SettingEntry(
              tr('Piped servers'),
              (context) => NormalItem(
                    title: tr('Piped servers'),
                    subtitle: settings.playbackSource == PlaybackSource.pipedCustom
                        ? tr('Current: {0}', [settings.pipedServer])
                        : tr(
                            'Current: automatically picks the fastest server. You can run a speed test or choose manually; the list updates daily'),
                    leading: _icon(AppIcons.gauge),
                    page: true,
                    onTap: () => openRelayServers(context, controller, RelayKind.piped),
                  ),
              subtitle: tr('Piped server speed test list update instance')),
          SettingEntry(
              tr('Invidious instance'),
              (context) => NormalItem(
                    title: tr('Invidious instance'),
                    subtitle: settings.playbackSource == PlaybackSource.invidiousCustom
                        ? tr('Current: {0}', [settings.invidiousServer])
                        : tr(
                            'Current: automatically selects the fastest instance. You can run speed tests or choose manually; the list updates daily.'),
                    leading: _icon(AppIcons.gauge),
                    page: true,
                    onTap: () => openRelayServers(context, controller, RelayKind.invidious),
                  ),
              subtitle: tr('Invidious instance speed test list update instance')),
        ]),
        SettingSection(heading: tr('Buffering'), entries: [
          SettingEntry(
              tr('Buffering mode'),
              (context) => NormalItem(
                    title: tr('Buffering mode'),
                    subtitle: tr('Current: {0}. Memory only, nothing written to disk',
                        [labelOf(_cacheModes, settings.cacheMode)]),
                    leading: _icon(AppIcons.database),
                    onTap: () => pickFromDialog<String>(context,
                        title: tr('Buffering mode'),
                        value: settings.cacheMode,
                        values: _cacheModes,
                        onSelected: (value) => save(settings.copyWith(cacheMode: value))),
                  ),
              subtitle: tr('Network cache')),
          SettingEntry(
              tr('Buffer size'),
              (context) => NormalItem(
                    title: tr('Buffer size'),
                    subtitle: tr(
                        'Current: {0} MB, memory limit for read-ahead', [settings.cacheMemoryMb]),
                    leading: _icon(AppIcons.hardDrive),
                    onTap: () => pickWithSlider(context,
                        title: tr('Buffer size'),
                        value: settings.cacheMemoryMb.toDouble(),
                        min: 16,
                        max: 512,
                        divisions: 31,
                        suffix: ' MB',
                        onSelected: (v) => save(settings.copyWith(cacheMemoryMb: v.round()))),
                  ),
              subtitle: tr('Memory limit')),
          SettingEntry(
              tr('Buffer duration'),
              (context) => NormalItem(
                    title: tr('Buffer duration'),
                    subtitle: tr('Current: {0} seconds, the maximum video to read ahead',
                        [settings.cacheSeconds]),
                    leading: _icon(AppIcons.timer),
                    onTap: () => pickWithSlider(context,
                        title: tr('Buffer duration'),
                        value: settings.cacheSeconds.toDouble(),
                        min: 1,
                        max: 300,
                        divisions: 299,
                        suffix: tr(' s'),
                        onSelected: (v) => save(settings.copyWith(cacheSeconds: v.round()))),
                  ),
              subtitle: tr('Read-ahead time')),
        ]),
        SettingSection(heading: tr('Diagnostics'), entries: [
          SettingEntry(
              tr('Network check'),
              (context) => NormalItem(
                    title: tr('Network check'),
                    subtitle: tr(
                        'Tries the YouTube API, stream extraction, video servers, subtitles and thumbnails one by one, and shows whether each went through the proxy and where it came out'),
                    leading: _icon(AppIcons.globe),
                    onTap: () => showDiagnostics(context, controller),
                  ),
              subtitle: tr('diagnostics network test proxy exit address connection')),
        ]),
      ];

  List<SettingSection> get privacy => [
        SettingSection(entries: [
          SettingEntry(
              tr('Incognito mode'),
              (context) => SwitchItem(
                    title: tr('Incognito mode'),
                    subtitle: keyNames(tr(
                        "Watch history, searches and progress aren't recorded and For you doesn't learn; it ends when Lumtub closes. Shortcut Ctrl+Shift+N")),
                    leading: _icon(AppIcons.eyeSlash),
                    value: controller.incognito,
                    onChanged: controller.setIncognito,
                  ),
              subtitle: tr('incognito private no history')),
          SettingEntry(
              tr('Save watch history'),
              (context) => SwitchItem(
                    title: tr('Save watch history'),
                    subtitle: tr(
                        "When off, newly watched videos won't appear in History or Home, and search terms aren't saved"),
                    leading: _icon(AppIcons.clockCounterClockwiseFill),
                    value: prefs.recordHistory,
                    onChanged: (v) => savePrefs(prefs.copyWith(recordHistory: v)),
                  )),
          SettingEntry(
              tr('Save playback position'),
              (context) => SwitchItem(
                    title: tr('Save playback position'),
                    subtitle: tr('Used for resuming playback and progress bars on cards'),
                    leading: _icon(AppIcons.hourglassMedium),
                    value: prefs.recordProgress,
                    onChanged: (v) => savePrefs(prefs.copyWith(recordProgress: v)),
                  )),
          SettingEntry(
              tr('Watch statistics'),
              (context) => NormalItem(
                    title: tr('Watch statistics'),
                    subtitle: tr(
                        'How long you watched each day and your most watched channels, kept on this computer only'),
                    leading: _icon(AppIcons.chartLineUp),
                    page: true,
                    onTap: () => openWatchStats(context, controller),
                  ),
              subtitle: tr('Watch time')),
        ]),
        SettingSection(heading: tr('Clear'), entries: [
          SettingEntry(
              tr('Clear watch history'),
              (context) => NormalItem(
                    title: tr('Clear watch history'),
                    subtitle: tr('{0} entries', [controller.history.length]),
                    leading: _icon(AppIcons.trashSimple),
                    onTap: () async {
                      if (await confirmDialog(context,
                          title: tr('Clear watch history?'),
                          content: tr(
                              'Only deletes records on this device. Your YouTube account is not affected.'))) {
                        await controller.clearHistory();
                      }
                    },
                  )),
          SettingEntry(
              tr('Clear search history'),
              (context) => NormalItem(
                    title: tr('Clear search history'),
                    subtitle: tr('Recent searches shown below the search box'),
                    leading: _icon(AppIcons.listMagnifyingGlass),
                    onTap: () async {
                      if (await confirmDialog(context,
                          title: tr('Clear search history?'),
                          content: tr('Only deletes search terms saved on this device.'))) {
                        await controller.clearSearchHistory();
                      }
                    },
                  )),
          SettingEntry(
              tr('Clear playback progress'),
              (context) => NormalItem(
                    title: tr('Clear playback progress'),
                    subtitle: tr('Start all videos from the beginning'),
                    leading: _icon(AppIcons.arrowCounterClockwise),
                    onTap: () async {
                      if (await confirmDialog(context,
                          title: tr('Clear playback progress?'),
                          content: tr(
                              '"Continue watching" and the progress bars on cards will also be cleared.'))) {
                        controller.clearProgress();
                      }
                    },
                  )),
          SettingEntry(
              tr('Clear local data'),
              (context) => NormalItem(
                    title: tr('Clear local data'),
                    subtitle: tr(
                        'Choose what to remove from this computer; favorites, playlists and followed channels are kept'),
                    leading: _icon(AppIcons.broom),
                    onTap: () => _clearLocalData(context, controller),
                  ),
              subtitle: tr('clear delete data privacy reset uninstall')),
        ]),
        SettingSection(entries: [
          SettingEntry(
              tr('Connected servers'),
              (context) => NormalItem(
                    title: tr('Connected servers'),
                    subtitle: tr(
                        'Which servers Lumtub connects to and what each learns; whatever can be turned off can be turned off here'),
                    leading: _icon(AppIcons.network),
                    page: true,
                    onTap: () => openPrivacyConnections(context, controller),
                  ),
              subtitle: tr('privacy servers network connections telemetry third party')),
        ]),
      ];

  List<SettingSection> get storage => [
        SettingSection(heading: tr('Update'), entries: [
          SettingEntry(
              tr('Update Lumtub automatically'),
              (context) => SwitchItem(
                    title: tr('Update Lumtub automatically'),
                    subtitle: tr(
                        'Downloads new versions in the background and installs them when Lumtub closes'),
                    leading: _icon(AppIcons.monitorArrowUp),
                    value: prefs.autoUpdateApp,
                    onChanged: (v) => savePrefs(prefs.copyWith(autoUpdateApp: v)),
                  )),
          SettingEntry(
              tr('Check for component updates automatically'),
              (context) => SwitchItem(
                    title: tr('Check for component updates automatically'),
                    subtitle: tr('Check libmpv, yt-dlp and Deno once a day'),
                    leading: _icon(AppIcons.arrowLineDown),
                    value: prefs.autoCheckUpdates,
                    onChanged: (v) => savePrefs(prefs.copyWith(autoCheckUpdates: v)),
                  )),
          SettingEntry(
              tr('Components & data packs'),
              (context) => NormalItem(
                    title: tr('Components & data packs'),
                    subtitle:
                        '${controller.tools?.libmpvLabel ?? 'libmpv'} · yt-dlp ${controller.tools?.ytDlpVersion ?? tr('Not installed')}',
                    leading: _icon(AppIcons.puzzlePiece),
                    page: true,
                    onTap: () => openComponents(context, controller),
                  ),
              subtitle:
                  tr('libmpv yt-dlp Deno check for updates roll back data packs models shaders')),
        ]),
        SettingSection(heading: tr('Downloads'), entries: [
          SettingEntry(
              tr('Download location'),
              (context) => NormalItem(
                    title: tr('Download location'),
                    subtitle: _downloadLocationText(controller),
                    leading: _icon(AppIcons.arrowCircleDown),
                    onTap: _downloadLocationTap(controller),
                  ),
              subtitle: tr('downloads save location folder')),
          SettingEntry(
              tr('Simultaneous downloads'), (context) => _concurrentDownloads(context, controller),
              subtitle: tr('downloads at the same time parallel concurrent')),
        ]),
        SettingSection(entries: [
          SettingEntry(
              tr('Cache location'),
              (context) => NormalItem(
                    title: tr('Cache location'),
                    subtitle: settings.cachePath ?? controller.cacheRoot?.path ?? tr('Preparing…'),
                    leading: _icon(AppIcons.folder),
                    onTap: () => _changeCacheLocation(context, controller),
                  ),
              subtitle: tr('Cache folder')),
          SettingEntry(
              tr('Clear cache'),
              (context) => NormalItem(
                    title: tr('Clear cache'),
                    subtitle: tr(
                        'Using {0}. Only thumbnails and temporary files created by Lumtub are cleared',
                        [formatBytes(controller.cacheBytes)]),
                    leading: _icon(AppIcons.broom),
                    onTap: controller.clearCache,
                  ),
              subtitle: tr('Cache usage')),
          SettingEntry(
              tr('Data location'),
              (context) => NormalItem(
                    title: tr('Data location'),
                    subtitle: tr(
                        '{0}\nSettings, watch history, favorites and downloaded components are stored here and kept when you uninstall.',
                        [controller.directories?.root.path ?? tr('Preparing…')]),
                    leading: _icon(AppIcons.archive),
                    // Android has no file manager to hand the folder to.
                    onTap: controller.directories == null || Platform.isAndroid || Platform.isIOS
                        ? null
                        : () => unawaited(openInExplorer(controller.directories!.root.path)),
                  )),
        ]),
        SettingSection(heading: tr('Backup'), entries: [
          SettingEntry(
              tr('Export settings'),
              (context) => NormalItem(
                    title: tr('Export settings'),
                    subtitle: tr(
                        'Saves one backup file with your settings, subscriptions, favorites, Watch later, playlists and everything you learnt (vocabulary book with its pictures and sounds, reviews, known words, AI explanations), without accounts, watch history or local paths'),
                    leading: _icon(AppIcons.fileArrowUp),
                    onTap: () => _exportSettings(context, controller),
                  ),
              subtitle: tr('Backup')),
          SettingEntry(
              tr('Import settings'),
              (context) => NormalItem(
                    title: tr('Import settings'),
                    subtitle: tr(
                        'Restore from a backup file; it is merged with what is here, so nothing on this device is lost'),
                    leading: _icon(AppIcons.downloadSimple),
                    onTap: () => _importSettings(context, controller),
                  ),
              subtitle: tr('Restore')),
          SettingEntry(
              tr('Sync across devices'), (context) => LearningSyncSettings(controller: controller),
              subtitle: tr(
                  'Subscriptions, favorites, playlists, settings, vocabulary book, other devices, Google Drive, WebDAV, OneDrive, Dropbox')),
        ]),
        SettingSection(entries: [
          SettingEntry(
              tr('Reset all settings'),
              (context) => NormalItem(
                    title: tr('Reset all settings'),
                    subtitle: tr(
                        'Restores defaults; watch history, favorites, playlists and account are not affected'),
                    leading: _icon(AppIcons.clockCounterClockwise),
                    onTap: () async {
                      if (await confirmDialog(context,
                          title: tr('Reset all settings?'),
                          content: tr(
                              'Playback, appearance and privacy settings will all be reset to defaults.'),
                          confirm: tr('Reset'))) {
                        await controller.resetSettings();
                      }
                    },
                  ),
              subtitle: tr('Restore default')),
        ]),
      ];
}
