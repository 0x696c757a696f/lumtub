part of 'settings_sections.dart';

/// The rows of the groups under Player.
extension _PlayerRows on _Rows {
  List<SettingSection> get play => [
        SettingSection(entries: [
          SettingEntry(
              tr('Speed settings'),
              (context) => NormalItem(
                    title: tr('Speed settings'),
                    subtitle: tr('Default {0}x, {1} presets available',
                        [trimSpeed(settings.defaultSpeed), settings.speeds.length]),
                    leading: _icon(AppIcons.gauge),
                    page: true,
                    onTap: () => openPlaySpeed(context, controller),
                  ),
              subtitle: tr('Playback speed')),
          SettingEntry(
              tr('Autoplay'),
              (context) => SwitchItem(
                    title: tr('Autoplay'),
                    subtitle: tr('Start playing as soon as a video opens'),
                    leading: _icon(AppIcons.playFill),
                    value: prefs.autoPlay,
                    onChanged: (v) => savePrefs(prefs.copyWith(autoPlay: v)),
                  )),
          SettingEntry(
              tr('Playback order'),
              (context) => PopupItem<PlayOrder>(
                    title: tr('Playback order'),
                    leading: _icon(AppIcons.repeat),
                    value: settings.playOrder,
                    values: _enumValues(PlayOrder.values, (o) => o.label),
                    onSelected: controller.setPlayOrder,
                  ),
              subtitle: tr('Autoplay next, loop')),
          SettingEntry(
              tr('Resume from last position'),
              (context) => SwitchItem(
                    title: tr('Resume from last position'),
                    subtitle: prefs.recordProgress
                        ? tr('Jump to where you left off when reopening an unfinished video')
                        : tr('Needs Save playback position in Privacy settings'),
                    leading: _icon(AppIcons.clockCounterClockwiseFill),
                    value: prefs.resumePlayback,
                    enabled: prefs.recordProgress,
                    onChanged: (v) => savePrefs(prefs.copyWith(resumePlayback: v)),
                  ),
              subtitle: tr('Resume progress')),
          SettingEntry(
              tr('Remember speed and volume per channel'),
              (context) => SwitchItem(
                    title: tr('Remember speed and volume per channel'),
                    subtitle: tr(
                        "The speed and volume you set on a channel's videos are used again the next time that channel plays"),
                    leading: _icon(AppIcons.slidersHorizontal),
                    value: prefs.rememberChannelPlayback,
                    onChanged: (v) {
                      // Off forgets what was kept, so it does not come back later.
                      if (!v) controller.channelPlayback?.clear();
                      savePrefs(prefs.copyWith(rememberChannelPlayback: v));
                    },
                  ),
              subtitle: tr('channel speed volume')),
          SettingEntry(
              tr('Remove from Watch later when finished'),
              (context) => SwitchItem(
                    title: tr('Remove from Watch later when finished'),
                    subtitle: tr('Videos in Watch later leave the list once played to the end'),
                    leading: _icon(AppIcons.clock),
                    value: prefs.watchLaterAutoRemove,
                    onChanged: (v) => savePrefs(prefs.copyWith(watchLaterAutoRemove: v)),
                  ),
              subtitle: tr('watch later auto remove')),
        ]),
        SettingSection(heading: tr('Mini player'), entries: [
          SettingEntry(
              tr('In-app mini player'),
              (context) => SwitchItem(
                    title: tr('In-app mini player'),
                    subtitle: tr(
                        'Keep the video playing in the mini player when leaving the watch page; off stops playback'),
                    leading: _icon(AppIcons.pictureInpicture),
                    value: prefs.miniPlayer,
                    onChanged: (v) => savePrefs(prefs.copyWith(miniPlayer: v)),
                  ),
              subtitle: tr('mini player leave watch page floating')),
          if ((Platform.isAndroid || Platform.isIOS) && !Device.tv)
            SettingEntry(
                tr('Picture in picture when leaving the app'),
                (context) => SwitchItem(
                      title: tr('Picture in picture when leaving the app'),
                      subtitle: tr(
                          'Keeps the playing video in a small window when you switch to another app; when off, its sound plays on in the background'),
                      leading: _icon(AppIcons.pictureInpicture),
                      value: prefs.pipOnLeave,
                      onChanged: (v) => savePrefs(prefs.copyWith(pipOnLeave: v)),
                    ),
                subtitle: tr('Background playback')),
        ]),
        SettingSection(heading: tr('Fullscreen'), entries: [
          SettingEntry(
              tr('Auto fullscreen'),
              (context) => SwitchItem(
                    title: tr('Auto fullscreen'),
                    subtitle: tr('Go fullscreen when a video starts playing'),
                    leading: _icon(AppIcons.cornersOut),
                    value: prefs.autoFullscreen,
                    onChanged: (v) => savePrefs(prefs.copyWith(autoFullscreen: v)),
                  )),
          SettingEntry(
              tr('Exit fullscreen automatically'),
              (context) => SwitchItem(
                    title: tr('Exit fullscreen automatically'),
                    subtitle: tr('Exit fullscreen when a video ends and nothing is next'),
                    leading: _icon(AppIcons.cornersIn),
                    value: prefs.exitFullscreenOnEnd,
                    onChanged: (v) => savePrefs(prefs.copyWith(exitFullscreenOnEnd: v)),
                  )),
        ]),
        SettingSection(heading: tr('Lights off'), entries: [
          SettingEntry(
              tr('Lights off while playing'),
              (context) => SwitchItem(
                    title: tr('Lights off while playing'),
                    subtitle: tr('Dims everything but the video while it plays, back when paused'),
                    leading: _icon(AppIcons.lightbulb),
                    value: prefs.autoLightsOff,
                    onChanged: (v) => savePrefs(prefs.copyWith(autoLightsOff: v)),
                  ),
              subtitle: tr('Cinema mode')),
          SettingEntry(
              tr('Lights-off darkness'),
              (context) => NormalItem(
                    title: tr('Lights-off darkness'),
                    subtitle: tr('Everything but the video goes {0}% dark', [prefs.lightsOffDim]),
                    leading: _icon(AppIcons.moon),
                    onTap: () => pickWithSlider(context,
                        title: tr('Lights-off darkness'),
                        value: prefs.lightsOffDim.toDouble(),
                        min: 50,
                        max: 98,
                        divisions: 48,
                        suffix: '%',
                        onSelected: (v) => savePrefs(prefs.copyWith(lightsOffDim: v.round()))),
                  ),
              subtitle: tr('Cinema mode')),
        ]),
        SettingSection(heading: tr('Background playback'), entries: [
          SettingEntry(
              tr('Pause when minimized'),
              (context) => SwitchItem(
                    title: tr('Pause when minimized / play when restored'),
                    leading: _icon(AppIcons.minus),
                    value: prefs.pauseOnMinimize,
                    onChanged: (v) => savePrefs(prefs.copyWith(pauseOnMinimize: v)),
                  ),
              subtitle: tr('Background playback')),
          if (!Platform.isAndroid && !Platform.isIOS)
            SettingEntry(
                tr('Audio only when minimized'),
                (context) => SwitchItem(
                      title: tr('Audio only when minimized'),
                      subtitle: prefs.pauseOnMinimize
                          ? tr('Not needed while Pause when minimized is on')
                          : tr(
                              'Decode no picture while the window is minimized or in the tray; restored with the window'),
                      leading: _icon(AppIcons.headphones),
                      value: prefs.audioOnlyInBackground,
                      enabled: !prefs.pauseOnMinimize,
                      onChanged: (v) => savePrefs(prefs.copyWith(audioOnlyInBackground: v)),
                    ),
                subtitle: tr('Background playback')),
          if (Platform.isAndroid && !Device.tv)
            SettingEntry(
                tr('Keep playing in the background'),
                (context) => NormalItem(
                      title: tr('Keep playing in the background'),
                      subtitle: tr(
                          'Some phones close apps playing in the background to save battery. Let Lumtub run without battery limits so playback is not cut off.'),
                      leading: _icon(AppIcons.lightning),
                      onTap: () => unawaited(controller.askBatteryUnrestricted()),
                    ),
                subtitle: 'battery'),
        ]),
        SettingSection(heading: tr('Related videos'), entries: [
          SettingEntry(
              tr('Show related videos on the video page'),
              (context) => SwitchItem(
                    title: tr('Show related videos on the video page'),
                    subtitle: tr('Found by title search; when off, autoplay plays only the queue'),
                    leading: _icon(AppIcons.filmReel),
                    value: prefs.showRelated,
                    onChanged: (v) => savePrefs(prefs.copyWith(showRelated: v)),
                  )),
          SettingEntry(
              tr('Expand video description by default'),
              (context) => SwitchItem(
                    title: tr('Expand video description by default'),
                    leading: _icon(AppIcons.notepad),
                    value: prefs.expandDescription,
                    onChanged: (v) => savePrefs(prefs.copyWith(expandDescription: v)),
                  )),
        ]),
      ];

  List<SettingSection> get quality => [
        SettingSection(heading: tr('Quality'), entries: [
          SettingEntry(
              tr('Default quality'),
              (context) => NormalItem(
                    title: tr('Default quality'),
                    subtitle: tr('Current: {0}', [qualityLabel(settings.maxHeight)]),
                    leading: _icon(AppIcons.sealCheck),
                    onTap: () => pickFromDialog<int>(context,
                        title: tr('Default quality'),
                        value: settings.maxHeight,
                        values: [for (final h in qualityHeights) (h, qualityLabel(h))],
                        onSelected: (h) => controller.setMaxHeight(h, asDefault: true)),
                  ),
              subtitle: tr('Quality resolution')),
          SettingEntry(
              tr('Playback strategy'),
              (context) => NormalItem(
                    title: tr('Playback strategy'),
                    subtitle:
                        tr('{0}: {1}', [settings.strategy.label, settings.strategy.description]),
                    leading: _icon(AppIcons.filmStrip),
                    onTap: () => pickPlaybackStrategy(
                        context, settings.strategy, (v) => save(settings.copyWith(strategy: v))),
                  ),
              subtitle:
                  tr('video format codec H.264 VP9 AV1 smart auto quality first low resource')),
          if (Power.hasBattery)
            SettingEntry(
                tr('Playback strategy on battery'),
                (context) => NormalItem(
                      title: tr('Playback strategy on battery'),
                      subtitle: tr(
                          '{0}. Also with battery saver on; the picture follows at once, streams from the next video',
                          [settings.batteryStrategy.label]),
                      leading: _icon(AppIcons.lightning),
                      onTap: () => pickBatteryStrategy(context, settings.batteryStrategy,
                          (v) => save(settings.copyWith(batteryStrategy: v))),
                    ),
                subtitle: tr('battery power saving laptop unplugged playback strategy')),
          SettingEntry(
              tr('HDR videos'),
              (context) => NormalItem(
                    title: tr('HDR videos'),
                    subtitle: tr('{0}: {1}', [settings.hdr.label, settings.hdr.description]),
                    leading: _icon(AppIcons.sun),
                    onTap: () => pickDescribed<HdrPreference>(context,
                        title: tr('HDR videos'),
                        current: settings.hdr,
                        values: [for (final h in HdrPreference.values) (h, h.label, h.description)],
                        onSelected: (v) => save(settings.copyWith(hdr: v))),
                  ),
              subtitle: tr('HDR tone mapping standard range SDR')),
        ]),
        SettingSection(heading: tr('Video format'), entries: [
          for (final codec in VideoCodec.values)
            SettingEntry(
                tr('Disable {0}', [codec.label]),
                (context) => SwitchItem(
                      title: tr('Disable {0}', [codec.label]),
                      subtitle: codec == VideoCodec.h264 && !FormatPolicy.canDisableH264(settings)
                          ? h264NeededNote
                          : codec == VideoCodec.values.first
                              ? disabledCodecsNote
                              : null,
                      leading: _icon(AppIcons.prohibit),
                      value: settings.disabledCodecs.contains(codec),
                      enabled: codec != VideoCodec.h264 ||
                          FormatPolicy.canDisableH264(settings) ||
                          settings.disabledCodecs.contains(codec),
                      onChanged: (v) => toggleCodec(context, settings, codec, v, save),
                    ),
                subtitle: tr('video format disable video codecs')),
          SettingEntry(
              tr('Current rule'),
              (context) => ListTile(
                    dense: true,
                    leading: _icon(AppIcons.checkSquare),
                    title: Text(FormatPolicy.summary(settings), style: _note(context)),
                  ),
              subtitle: tr('Video format')),
          SettingEntry(
              tr('AV1 on this device'),
              (context) => ListTile(
                    dense: true,
                    leading: _icon(AppIcons.cpu),
                    title: Text(tr('AV1 on this device')),
                    subtitle: Text(av1Note(settings), style: _note(context)),
                  ),
              subtitle: tr('AV1 hardware decoding')),
        ]),
        SettingSection(heading: tr('Decoding'), entries: [
          SettingEntry(
              tr('Enable hardware decoding'),
              (context) => SwitchItem(
                    title: tr('Enable hardware decoding'),
                    subtitle: tr('Plays video with lower power use. Turn off if playback freezes.'),
                    leading: _icon(AppIcons.cpu),
                    value: hardware,
                    onChanged: (value) =>
                        save(settings.copyWith(hwdec: value ? 'auto-safe' : 'no')),
                  ),
              subtitle: tr('Hardware decoding hwdec')),
          SettingEntry(
              tr('Hardware decoding mode'),
              (context) => NormalItem(
                    title: tr('Hardware decoding mode'),
                    subtitle: hardware
                        ? tr("Current: {0} (this is mpv's --hwdec, tried in order)",
                            [settings.hwdec])
                        : tr('Hardware decoding off'),
                    leading: _icon(AppIcons.circuitry),
                    enabled: hardware,
                    onTap: () async {
                      // Only this graphics card's decoders; a chosen one of
                      // another maker's is dropped when the list is saved.
                      final choices = hwdecChoicesFor(Platform.operatingSystem, Abi.current(),
                          adapter: settings.decoderAdapter);
                      final shown = {for (final (name, _) in choices) name};
                      final result = await showAppDialog<List<String>>(
                        context: context,
                        builder: (context) => OrderedMultiSelectDialog<String>(
                          title: tr('Hardware decoding mode'),
                          initValues: settings.hwdec.split(',').where(shown.contains),
                          values: [for (final (name, label) in choices) (name, name, label)],
                        ),
                      );
                      if (result != null && result.isNotEmpty) {
                        save(controller.settings.copyWith(hwdec: result.join(',')));
                      }
                    },
                  ),
              subtitle: 'hwdec D3D11VA D3D12VA DXVA2 NVDEC Vulkan AMF QSV'),
          SettingEntry(
              tr('Decode directly to video memory'),
              (context) => PopupItem<String>(
                    title: tr('Decode directly to video memory (vd-lavc-dr)'),
                    leading: _icon(AppIcons.cpuFill),
                    value: settings.directRendering,
                    values: [('auto', tr('auto (default)')), ('yes', 'yes'), ('no', 'no')],
                    onSelected: (v) => save(settings.copyWith(directRendering: v)),
                  ),
              subtitle: 'vd-lavc-dr direct rendering'),
          SettingEntry(tr('Decoding status'), (context) => _DecoderStatus(controller: controller),
              subtitle: tr('GPU current decoding mode VP9 AV1 video extensions')),
          if (Platform.isAndroid)
            SettingEntry(
                tr('Match the frame rate'),
                (context) => SwitchItem(
                      title: tr('Match the frame rate'),
                      subtitle: tr(
                          'While a video plays, the screen switches to a refresh rate that fits it, so motion is even; TVs may go dark for a moment'),
                      leading: _icon(AppIcons.monitorPlay),
                      value: prefs.matchFrameRate,
                      onChanged: (v) => savePrefs(prefs.copyWith(matchFrameRate: v)),
                    ),
                subtitle: tr('refresh rate fps TV')),
          if (Platform.isWindows)
            SettingEntry(
                tr('Graphics card'),
                (context) => PopupItem<String>(
                      title: tr('Graphics card'),
                      leading: _icon(AppIcons.monitorPlay),
                      value: prefs.gpuPreference,
                      values: [
                        ('system', tr('As Windows decides (default)')),
                        ('low-power', tr('Power saving (integrated graphics)')),
                        ('high-performance', tr('High performance (dedicated graphics)')),
                      ],
                      onSelected: (v) async {
                        if (v == prefs.gpuPreference) return;
                        await controller.savePreferences(prefs.copyWith(gpuPreference: v));
                        if (!context.mounted) return;
                        final restart = await confirmDialog(context,
                            title: tr('Graphics card'),
                            content: tr(
                                'Lumtub uses the new graphics card after a restart. Restart now?'),
                            confirm: tr('Restart now'));
                        if (restart) await controller.restart();
                      },
                    ),
                subtitle: tr('GPU integrated dedicated battery power saving laptop')),
        ]),
        SettingSection(heading: tr('Diagnostics'), entries: [
          SettingEntry(
              tr('Playback test'),
              (context) => NormalItem(
                    title: tr('Playback test'),
                    subtitle: tr(
                        'Plays a test video as H.264, VP9 and AV1 and measures processor use, memory, dropped frames and the decoder used'),
                    leading: _icon(AppIcons.speedometer),
                    onTap: () => showDiagnostics(context, controller, playback: true),
                  ),
              subtitle: tr('benchmark performance CPU hardware decoding diagnostics')),
        ]),
      ];

  List<SettingSection> get sound => [
        SettingSection(heading: tr('Audio'), entries: [
          SettingEntry(
              tr('Default audio quality'),
              (context) => NormalItem(
                    title: tr('Default audio quality'),
                    subtitle: tr('Current: {0}', [settings.audioQuality.label]),
                    leading: _icon(AppIcons.musicNote),
                    onTap: () => pickFromDialog<AudioQuality>(
                      context,
                      title: tr('Default audio quality'),
                      value: settings.audioQuality,
                      values: _enumValues(AudioQuality.values, (q) => q.label),
                      onSelected: (v) => save(settings.copyWith(audioQuality: v)),
                    ),
                  )),
          SettingEntry(
              tr('Dubbed audio'),
              (context) => NormalItem(
                    title: tr('Dubbed audio'),
                    subtitle: tr('Current: {0}', [settings.dubbedAudio.label]),
                    leading: _icon(AppIcons.musicNotes),
                    onTap: () => pickFromDialog<DubbedAudio>(
                      context,
                      title: tr('Dubbed audio'),
                      value: settings.dubbedAudio,
                      values: _enumValues(DubbedAudio.values, (d) => d.label),
                      onSelected: (v) => save(settings.copyWith(dubbedAudio: v)),
                    ),
                  )),
          SettingEntry(tr('Audio output device'), (context) {
            final devices = controller.audioDevices;
            String describe(String name) => name == 'auto'
                ? tr('Auto (system default)')
                : devices
                        .where((d) => d.name == name)
                        .map((d) => d.description.isEmpty ? d.name : d.description)
                        .firstOrNull ??
                    name;
            return NormalItem(
              title: tr('Audio output device'),
              subtitle: tr('Current: {0}', [describe(settings.audioDevice)]),
              leading: _icon(AppIcons.speakerHifi),
              onTap: () => pickFromDialog<String>(
                context,
                title: tr('Audio output device'),
                value: settings.audioDevice,
                values: [
                  ('auto', tr('Auto (system default)')),
                  for (final d in devices)
                    if (d.name != 'auto') (d.name, describe(d.name))
                ],
                onSelected: (v) => save(settings.copyWith(audioDevice: v)),
              ),
            );
          }, subtitle: tr('Sound card headphones speakers')),
          if (Platform.isIOS)
            SettingEntry(
                tr('Mix with other apps'),
                (context) => SwitchItem(
                      title: tr('Mix with other apps'),
                      subtitle: tr(
                          "Other apps' sound keeps playing with the video. iOS then leaves Lumtub off the Lock Screen and the Dynamic Island"),
                      leading: _icon(AppIcons.equalizer),
                      value: settings.mixWithOthers,
                      onChanged: (v) => save(settings.copyWith(mixWithOthers: v)),
                    ),
                subtitle: tr('mix audio other apps music')),
        ]),
        SettingSection(heading: tr('Volume'), entries: [
          SettingEntry(
              tr('Player volume'),
              (context) => NormalItem(
                    title: tr('Player volume'),
                    subtitle: tr('Startup volume: {0}%', [settings.defaultVolume]),
                    leading: _icon(AppIcons.speakerHigh),
                    onTap: () => pickWithSlider(context,
                        title: tr('Player volume'),
                        value: settings.defaultVolume.toDouble(),
                        min: 0,
                        max: 100,
                        divisions: 20,
                        suffix: '%',
                        onSelected: (v) => save(settings.copyWith(defaultVolume: v.round()))),
                  )),
          SettingEntry(
              tr('Max volume'),
              (context) => NormalItem(
                    title: tr('Max volume'),
                    subtitle: tr('Current: {0}. Above 100% boosts quiet videos',
                        [labelOf(_volumeMaxes, settings.volumeMax)]),
                    leading: _icon(AppIcons.megaphone),
                    onTap: () => pickFromDialog<int>(context,
                        title: tr('Max volume'),
                        value: settings.volumeMax,
                        values: _volumeMaxes,
                        onSelected: (v) => save(settings.copyWith(volumeMax: v))),
                  ),
              subtitle: tr('Volume boost')),
          SettingEntry(
              tr('Volume normalization'),
              (context) => NormalItem(
                    title: tr('Volume normalization'),
                    subtitle: tr('Current: {0}', [
                      audioFilterPresets
                              .where((p) => p.$1 == settings.audioFilter)
                              .map((p) => p.$2)
                              .firstOrNull ??
                          tr('Custom {0}', [settings.audioFilter])
                    ]),
                    leading: _icon(AppIcons.equalizer),
                    onTap: () => _pickAudioFilter(context, controller),
                  ),
              subtitle: tr('loudnorm dynaudnorm af loudness')),
          SettingEntry(
              tr('Volume balance'),
              (context) => NormalItem(
                    title: tr('Volume balance'),
                    subtitle:
                        '${settings.volumeBalance == 0 ? tr('Off') : '${settings.volumeBalance}%'} · ${tr('Evens out loudness between videos and within one; 0% turns it off')}',
                    leading: _icon(AppIcons.waveform),
                    onTap: () => pickWithSlider(context,
                        title: tr('Volume balance'),
                        value: settings.volumeBalance.toDouble(),
                        min: 0,
                        max: 100,
                        divisions: 10,
                        suffix: '%',
                        onSelected: (v) => save(settings.copyWith(volumeBalance: v.round()))),
                  ),
              subtitle: tr('Evens out loudness between videos and within one; 0% turns it off')),
          SettingEntry(
              tr('Skip silence'),
              (context) => SwitchItem(
                    title: tr('Skip silence'),
                    subtitle: tr(
                        'Plays silent stretches of a video faster. Not used for livestreams; the speed menu may show 4X while it skips'),
                    leading: _icon(AppIcons.gauge),
                    value: settings.skipSilence,
                    onChanged: (v) => save(settings.copyWith(skipSilence: v)),
                  ),
              subtitle: tr('Silence skip silent pauses faster')),
        ]),
      ];

  List<SettingSection> get picture => [
        SettingSection(entries: [
          SettingEntry(
              tr('Video scaling algorithm'),
              (context) => NormalItem(
                    title: tr('Video scaling algorithm'),
                    subtitle: tr('Current: {0}', [labelOf(_scaleModes, settings.scale)]),
                    leading: _icon(AppIcons.imagesSquare),
                    onTap: () => pickFromDialog<String>(context,
                        title: tr('Video scaling algorithm'),
                        value: settings.scale,
                        values: _scaleModes,
                        onSelected: (value) => save(settings.copyWith(scale: value))),
                  ),
              subtitle: tr('scale upscaling')),
          if (UpscaleShaders.offered.length > 1)
            SettingEntry(
                tr('Picture enhancement'),
                (context) => NormalItem(
                      title: tr('Picture enhancement'),
                      subtitle: tr(
                          '{0}: {1}. Only when the picture is drawn larger than it is; left out with Low resource use first, and on battery with Smart auto',
                          [
                            UpscaleShaders.usable(settings.upscaling).label,
                            UpscaleShaders.usable(settings.upscaling).description
                          ]),
                      leading: _icon(AppIcons.sparkle),
                      onTap: () => pickDescribed<Upscaling>(context,
                          title: tr('Picture enhancement'),
                          current: UpscaleShaders.usable(settings.upscaling),
                          values: [
                            for (final u in UpscaleShaders.offered) (u, u.label, u.description)
                          ],
                          onSelected: (v) => save(settings.copyWith(upscaling: v))),
                    ),
                subtitle: tr('upscaling super resolution shaders Anime4K FSRCNNX RAVU')),
          SettingEntry(
              tr('Debanding'),
              (context) => SwitchItem(
                    title: tr('Debanding'),
                    subtitle: tr('Reduces banding in gradients; slightly increases GPU load'),
                    leading: _icon(AppIcons.gradient),
                    value: settings.deband,
                    onChanged: (value) => save(settings.copyWith(deband: value)),
                  ),
              subtitle: 'deband'),
          SettingEntry(
              tr('Frame interpolation'),
              (context) => SwitchItem(
                    title: tr('Frame interpolation'),
                    subtitle: tr(
                        'Makes motion smoother but increases GPU load. Takes effect on the next video. It needs video sync to the display, so with video sync set to audio it uses display-resample.'),
                    leading: _icon(AppIcons.spiralFill),
                    value: settings.interpolation,
                    onChanged: (value) => save(settings.copyWith(interpolation: value)),
                  ),
              subtitle: 'interpolation'),
        ]),
        SettingSection(heading: tr('Advanced'), entries: [
          SettingEntry(
              tr('Video sync'),
              (context) => NormalItem(
                    title: tr('Video sync'),
                    subtitle: tr("Current: {0}, {1} (this is mpv's --video-sync)",
                        [settings.videoSync.mpvValue, settings.videoSync.label]),
                    leading: _icon(AppIcons.arrowsLeftRight),
                    onTap: () => pickFromDialog<VideoSync>(
                      context,
                      title: tr('Video sync'),
                      value: settings.videoSync,
                      values: _enumValues(VideoSync.values, (v) => v.label),
                      onSelected: (v) => save(settings.copyWith(videoSync: v)),
                    ),
                  ),
              subtitle: 'video-sync display-resample'),
          SettingEntry(
              tr('Auto sync'),
              (context) => NormalItem(
                    title: tr('Auto sync'),
                    subtitle: tr("Current: {0} (this is mpv's --autosync; 0 is off)",
                        [settings.autosync == 0 ? tr('Close') : settings.autosync]),
                    leading: _icon(AppIcons.arrowsCounterClockwise),
                    onTap: () => pickWithSlider(context,
                        title: tr('Auto sync'),
                        value: settings.autosync.toDouble(),
                        min: 0,
                        max: 30,
                        divisions: 30,
                        onSelected: (v) => save(controller.settings.copyWith(autosync: v.round()))),
                  ),
              subtitle: 'autosync'),
          SettingEntry(
              tr('Video and A/V sync adjustments'),
              (context) => NormalItem(
                    title: tr('Video and A/V sync adjustments'),
                    subtitle: settings.picture.isEmpty && settings.audioDelayMs == 0
                        ? tr('Brightness, contrast, saturation, gamma, hue, audio delay')
                        : tr('Adjusted'),
                    leading: _icon(AppIcons.slidersHorizontal),
                    page: true,
                    onTap: () => openPictureSettings(context, controller),
                  ),
              subtitle: tr('brightness contrast saturation gamma hue audio delay audio-delay')),
          SettingEntry(tr('Custom mpv options'), (context) {
            final (options, rejected) = parseMpvConf(settings.mpvConf);
            return NormalItem(
              title: tr('Custom mpv options'),
              subtitle: options.isEmpty
                  ? tr('Use mpv.conf format, e.g. demuxer-readahead-secs=20')
                  : tr('{0} options set{1}', [
                      options.length,
                      rejected.isEmpty ? '' : tr(", {0} lines couldn't be used", [rejected.length])
                    ]),
              leading: _icon(AppIcons.code),
              onTap: () => _editMpvConf(context, controller),
            );
          }, subtitle: tr('Custom mpv.conf options')),
          SettingEntry(
              tr('Advanced libmpv options'),
              (context) => _AdvancedOptions(
                  settings: settings,
                  onReset: () => save(PlayerSettings(
                      cachePath: settings.cachePath, decoderResults: settings.decoderResults))),
              subtitle: tr('Restore default settings')),
        ]),
      ];

  List<SettingSection> get subtitles => [
        SettingSection(entries: [
          SettingEntry(
              tr('Subtitle settings'),
              (context) => NormalItem(
                    title: tr('Subtitle settings'),
                    subtitle:
                        '${settings.subtitleMode.label} · ${settings.subtitleOriginal ? tr("Video's own language") : settings.subtitleLanguage.label} · ${settings.subtitleScale.toStringAsFixed(1)}×',
                    leading: _icon(AppIcons.subtitles),
                    page: true,
                    onTap: () => openSubtitleSettings(context, controller),
                  ),
              subtitle: tr('Turn on subtitles automatically, subtitle language, subtitle size')),
          SettingEntry(
              tr('Read subtitles aloud'),
              (context) => SwitchItem(
                    title: tr('Read subtitles aloud'),
                    subtitle: tr(
                        'A running screen reader says each new subtitle line; subtitles drawn on the video are pictures it cannot read'),
                    leading: _icon(AppIcons.speakerHigh),
                    value: prefs.speakSubtitles,
                    onChanged: (v) => savePrefs(prefs.copyWith(speakSubtitles: v)),
                  ),
              subtitle: tr('screen reader accessibility blind')),
          SettingEntry(
              tr('Audio description'),
              (context) => SwitchItem(
                    title: tr('Audio description'),
                    subtitle: tr(
                        'Play the described sound track when a video has one, which tells what happens on screen'),
                    leading: _icon(AppIcons.ear),
                    value: prefs.audioDescription,
                    onChanged: (v) => savePrefs(prefs.copyWith(audioDescription: v)),
                  ),
              subtitle: tr('screen reader accessibility blind')),
          SettingEntry(
              tr('Translation & AI'),
              (context) => NormalItem(
                    title: tr('Translation & AI'),
                    subtitle: tr('Translation: {0} · AI: {1}', [
                      prefs.translation.service.label,
                      controller.canSummarize ? prefs.translation.effectiveAiModel : tr('Not set')
                    ]),
                    leading: _icon(AppIcons.translate),
                    page: true,
                    onTap: () => openTranslationSettings(context, controller),
                  ),
              subtitle:
                  '翻译目标语言 沉浸式翻译 双语对照 译文 翻译服务 AI 总结 接口 模型 语音识别 Whisper Groq 没有字幕 DeepL 微软 LibreTranslate AI OpenAI DeepSeek Claude Gemini 通义千问 Ollama prompt 提示词 API 密钥'),
        ]),
      ];

  List<SettingSection> get learning {
    final learningRows = controller.learningOn
        ? [
            for (final (title, words, builder) in learningSettingRows(controller))
              SettingEntry(title, builder, subtitle: words),
          ]
        : const <SettingEntry>[];
    // The learning pack's rows about words and levels; its other rows are
    // about the subtitles.
    final learningWordRows = {
      tr('Import known words'),
      tr('Voice for reading words'),
      tr('Meanings in'),
      tr('My English level'),
      tr('Find your level in 2 minutes'),
      tr('My level in other languages'),
    };
    return [
      SettingSection(entries: [
        SettingEntry(
            tr('Learning mode'),
            (context) => SwitchItem(
                  title: tr('Learning mode'),
                  subtitle: controller.learningOn
                      ? tr(
                          'Word lookup, readings, the vocabulary book, review and the Learning page')
                      : tr(
                          'Off: nothing of the learning features shows or runs. Your words and license are kept.'),
                  leading: _icon(AppIcons.graduationCap),
                  value: controller.learningOn,
                  onChanged: (v) => unawaited(controller.setLearningMode(v)),
                ),
            subtitle: '学习模式 关闭学习 learning mode off'),
        for (final row in learningRows)
          if (row.title == tr('Learning pack')) row,
      ]),
      SettingSection(heading: tr('Subtitles'), entries: [
        for (final row in learningRows)
          if (row.title != tr('Learning pack') && !learningWordRows.contains(row.title)) row,
        SettingEntry(
            tr('Pause after each line'),
            (context) => SwitchItem(
                  title: tr('Pause after each line'),
                  subtitle: tr('Playback pauses as each subtitle line ends.'),
                  leading: _icon(AppIcons.pauseCircle),
                  value: settings.pauseEachLine,
                  onChanged: (v) => save(settings.copyWith(pauseEachLine: v)),
                ),
            subtitle: '逐句暂停 line pause'),
        SettingEntry(
            tr('Blur the translation'),
            (context) => SwitchItem(
                  title: tr('Blur the translation'),
                  subtitle: tr('Hover over the second subtitle or tap it to see it.'),
                  leading: _icon(AppIcons.eyeSlash),
                  value: settings.blurSecondary,
                  onChanged: (v) => unawaited(controller.setBlurSecondary(v)),
                ),
            subtitle: '模糊译文 blur translation'),
      ]),
      if (learningRows.any((row) => learningWordRows.contains(row.title)))
        SettingSection(heading: tr('Words'), entries: [
          for (final row in learningRows)
            if (learningWordRows.contains(row.title)) row,
        ]),
      SettingSection(heading: tr('About'), entries: [
        SettingEntry(
            tr('Data sources and licenses'),
            (context) => NormalItem(
                  title: tr('Data sources and licenses'),
                  subtitle:
                      tr('The dictionaries are open data: who made them and under which license'),
                  leading: _icon(AppIcons.info),
                  onTap: () => unawaited(showLearningSources(context)),
                ),
            subtitle: '词典来源 许可 licenses'),
        SettingEntry(
            tr('Activation and privacy'),
            (context) => NormalItem(
                  title: tr('Activation and privacy'),
                  subtitle:
                      tr('What the license server keeps, for how long, and how to have it deleted'),
                  leading: _icon(AppIcons.shieldWarning),
                  onTap: () => unawaited(showLearningPrivacy(context)),
                ),
            subtitle: '激活 隐私 GDPR privacy'),
      ]),
    ];
  }

  List<SettingSection> get controls => [
        SettingSection(heading: tr('Player'), entries: [
          SettingEntry(
              tr('Show playback controls longer'),
              (context) => NormalItem(
                    title: tr('Playback controls display time'),
                    subtitle: prefs.controlsHideSeconds == 0
                        ? tr('Never hide')
                        : tr('Hide after {0} without mouse movement',
                            [labelOf(_hideTimes, prefs.controlsHideSeconds)]),
                    leading: _icon(AppIcons.handTap),
                    onTap: () => pickFromDialog<int>(context,
                        title: tr('Playback controls display time'),
                        value: prefs.controlsHideSeconds,
                        values: _hideTimes,
                        onSelected: (v) => savePrefs(prefs.copyWith(controlsHideSeconds: v))),
                  ),
              subtitle: tr('Controls hide')),
          SettingEntry(
              tr('Most replayed curve'),
              (context) => SwitchItem(
                    title: tr('Show the "Most replayed" curve above the progress bar'),
                    subtitle:
                        tr('Only popular videos have it; shows which parts are replayed most'),
                    leading: _icon(AppIcons.chartBar),
                    value: prefs.showHeatmap,
                    onChanged: (v) => savePrefs(prefs.copyWith(showHeatmap: v)),
                  ),
              subtitle: tr('heatmap progress bar most replayed')),
          SettingEntry(
              tr('Thin progress line'),
              (context) => NormalItem(
                    title: tr('Thin progress line'),
                    subtitle: tr(
                        'Now: {0}; a thin line at the bottom of the picture while the controls are hidden',
                        [prefs.progressLine.label]),
                    leading: _icon(AppIcons.lineSegment),
                    onTap: () => pickFromDialog<ProgressLine>(context,
                        title: tr('Thin progress line'),
                        value: prefs.progressLine,
                        values: [for (final v in ProgressLine.values) (v, v.label)],
                        onSelected: (v) => savePrefs(prefs.copyWith(progressLine: v))),
                  ),
              subtitle: tr('progress bar mini hidden')),
        ]),
        SettingSection(heading: tr('Keyboard shortcuts'), entries: [
          SettingEntry(
              tr('Enable keyboard controls'),
              (context) => SwitchItem(
                    title: tr('Enable keyboard controls'),
                    subtitle: tr(
                        'Space to pause, arrow keys to seek and change volume, F for full screen and more'),
                    leading: _icon(AppIcons.keyboard),
                    value: prefs.keyboardShortcuts,
                    onChanged: (v) => savePrefs(prefs.copyWith(keyboardShortcuts: v)),
                  ),
              subtitle: tr('Keyboard shortcuts')),
          SettingEntry(
              tr('Seek duration'),
              (context) => NormalItem(
                    title: tr('Seek duration'),
                    subtitle: tr('{0}: {1} s', [
                      _keysOf(prefs, PlayerAction.seekBack, PlayerAction.seekForward),
                      prefs.seekSeconds
                    ]),
                    leading: _icon(AppIcons.fastForward),
                    enabled: prefs.keyboardShortcuts,
                    onTap: () => pickWithSlider(context,
                        title: tr('Seek duration'),
                        value: prefs.seekSeconds.toDouble(),
                        min: 1,
                        max: 30,
                        divisions: 29,
                        suffix: tr(' s'),
                        onSelected: (v) => savePrefs(prefs.copyWith(seekSeconds: v.round()))),
                  ),
              subtitle: tr('Arrow keys')),
          SettingEntry(
              tr('Long seek duration'),
              (context) => NormalItem(
                    title: tr('Long seek duration'),
                    subtitle: tr('{0}: {1} s', [
                      _keysOf(prefs, PlayerAction.longSeekBack, PlayerAction.longSeekForward),
                      prefs.longSeekSeconds
                    ]),
                    leading: _icon(AppIcons.caretDoubleRight),
                    enabled: prefs.keyboardShortcuts,
                    onTap: () => pickWithSlider(context,
                        title: tr('Long seek duration'),
                        value: prefs.longSeekSeconds.toDouble(),
                        min: 5,
                        max: 120,
                        divisions: 23,
                        suffix: tr(' s'),
                        onSelected: (v) => savePrefs(prefs.copyWith(longSeekSeconds: v.round()))),
                  )),
          SettingEntry(
              tr('Volume step'),
              (context) => NormalItem(
                    title: tr('Volume step'),
                    subtitle: tr('{0} and scroll wheel: {1}% per step', [
                      _keysOf(prefs, PlayerAction.volumeUp, PlayerAction.volumeDown),
                      prefs.volumeStep
                    ]),
                    leading: _icon(AppIcons.speakerLow),
                    onTap: () => pickWithSlider(context,
                        title: tr('Volume step'),
                        value: prefs.volumeStep.toDouble(),
                        min: 1,
                        max: 20,
                        divisions: 19,
                        suffix: '%',
                        onSelected: (v) => savePrefs(prefs.copyWith(volumeStep: v.round()))),
                  )),
          SettingEntry(
              tr('Customize shortcuts'),
              (context) => NormalItem(
                    title: tr('Customize shortcuts'),
                    subtitle: tr('Choose the keys for seeking, volume, fullscreen and more'),
                    leading: _icon(AppIcons.keyboard),
                    enabled: prefs.keyboardShortcuts,
                    onTap: () => showShortcutSettings(context, controller),
                  ),
              subtitle: tr('Keyboard shortcuts')),
          SettingEntry(
              tr('Keyboard shortcuts help'),
              (context) => NormalItem(
                    title: tr('Keyboard shortcuts help'),
                    subtitle: tr('View all player shortcuts'),
                    leading: _icon(AppIcons.question),
                    onTap: () => showShortcutHelp(context, controller.preferences),
                  )),
        ]),
        SettingSection(heading: tr('Gestures'), entries: [
          SettingEntry(
              tr('Scroll wheel over the video'),
              (context) => NormalItem(
                    title: tr('Scroll wheel over the video'),
                    subtitle: tr('Now: {0}. Ctrl + wheel always changes the speed',
                        [prefs.wheelGesture.label]),
                    leading: _icon(AppIcons.arrowsDownUp),
                    onTap: () => pickFromDialog<WheelGesture>(context,
                        title: tr('Scroll wheel over the video'),
                        value: prefs.wheelGesture,
                        values: [for (final v in WheelGesture.values) (v, v.label)],
                        onSelected: (v) => savePrefs(prefs.copyWith(wheelGesture: v))),
                  ),
              subtitle: tr('mouse wheel volume brightness')),
          if (!touchFirst && !Device.tv)
            SettingEntry(
                tr('Mouse and touch on the video'),
                (context) => NormalItem(
                      title: tr('Mouse and touch on the video'),
                      subtitle:
                          tr('What clicks, the scroll wheel and a touch screen do on the video'),
                      leading: _icon(AppIcons.handTap),
                      onTap: () => unawaited(showMouseHelp(context, prefs)),
                    ),
                subtitle: '手势 鼠标 mouse click double click wheel touch gesture'),
          if (touchFirst && !Device.tv) ...[
            SettingEntry(
                tr('Touch gestures on the video'),
                (context) => NormalItem(
                      title: tr('Touch gestures on the video'),
                      subtitle:
                          tr('What each tap, swipe and pinch does, in and outside fullscreen'),
                      leading: _icon(AppIcons.handTap),
                      onTap: () => unawaited(showGestureHelp(context, prefs)),
                    ),
                subtitle: '手势 gesture swipe pinch hold double tap'),
            SettingEntry(
                tr('Swipe up or down outside fullscreen'),
                (context) => NormalItem(
                      title: tr('Swipe up or down outside fullscreen'),
                      subtitle: tr(
                          'Now: {0}. On phones, when the video is not fullscreen; in fullscreen it always changes brightness and volume',
                          [prefs.smallPlayerSwipe.label]),
                      leading: _icon(AppIcons.arrowsDownUp),
                      onTap: () => pickFromDialog<SmallPlayerSwipe>(context,
                          title: tr('Swipe up or down outside fullscreen'),
                          value: prefs.smallPlayerSwipe,
                          values: [for (final v in SmallPlayerSwipe.values) (v, v.label)],
                          onSelected: (v) => savePrefs(prefs.copyWith(smallPlayerSwipe: v))),
                    ),
                subtitle: '手势 竖滑 gesture swipe brightness volume fullscreen'),
          ],
          SettingEntry(
              tr('Right click on the video'),
              (context) => NormalItem(
                    title: tr('Right click on the video'),
                    subtitle: prefs.rightClick.label,
                    leading: _icon(AppIcons.handTap),
                    onTap: () => pickFromDialog<RightClick>(context,
                        title: tr('Right click on the video'),
                        value: prefs.rightClick,
                        values: [for (final v in RightClick.values) (v, v.label)],
                        onSelected: (v) => savePrefs(prefs.copyWith(rightClick: v))),
                  ),
              subtitle: '${tr('mouse back')} ${tr('Fill the window')}'),
          SettingEntry(
              tr('Middle click on the video'),
              (context) => NormalItem(
                    title: tr('Middle click on the video'),
                    subtitle: prefs.middleClick.label,
                    leading: _icon(AppIcons.handTap),
                    onTap: () => pickFromDialog<MiddleClick>(context,
                        title: tr('Middle click on the video'),
                        value: prefs.middleClick,
                        values: [for (final v in MiddleClick.values) (v, v.label)],
                        onSelected: (v) => savePrefs(prefs.copyWith(middleClick: v))),
                  ),
              subtitle:
                  '${tr('Play or pause')} ${tr('Mute or unmute')} ${tr('Picture in picture')}'),
        ]),
      ];
}
