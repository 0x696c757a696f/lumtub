part of 'learning_page.dart';

/// The learning pack, offered to someone who has not bought it: what it
/// does, shown on a sample line, then the price, the trial and the ways
/// to buy, then everything in it.
class _Pitch extends StatelessWidget {
  const _Pitch({required this.learning});

  final Learning learning;

  @override
  Widget build(BuildContext context) {
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);
    return _Panel(
      child: Padding(
        padding: EdgeInsets.all(
          tv
              ? Space.xxl
              : phone
                  ? Space.l
                  : Space.xl,
        ),
        child: LayoutBuilder(
          builder: (context, constraints) {
            final width = constraints.maxWidth;
            final growth = textGrowth(context);
            final wide = width >= 820 && growth <= 1.4;
            final intro = _PitchIntro(learning: learning);
            const demo = _PitchDemo();

            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (wide)
                  Row(
                    children: [
                      Expanded(flex: 5, child: intro),
                      const SizedBox(width: Space.xxl),
                      const Expanded(flex: 4, child: demo),
                    ],
                  )
                else ...[
                  intro,
                  const SizedBox(height: Space.xl),
                  demo,
                ],
                const SizedBox(height: Space.xxl),
                Semantics(
                  header: true,
                  child: Text(tr('Everything in the pack'), style: _cardTitle(context)),
                ),
                const SizedBox(height: Space.l),
                _PitchFeatures(width: width),
                const SizedBox(height: Space.xl),
                const Divider(height: 1),
                const SizedBox(height: Space.l),
                _FreeExtras(),
                const SizedBox(height: Space.s),
                Text(
                  tr(
                    'Chinese, English, Japanese, Korean, Spanish, French, German, Italian, Russian and Portuguese. One payment, up to 5 devices, no account, no subscription. Buying it keeps Lumtub alive.',
                  ),
                  style: context.text.bodySmall?.copyWith(
                    color: context.colors.onSurfaceVariant,
                    height: 1.5,
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}

/// The promise, the price, the trial and the ways to buy.
class _PitchIntro extends StatelessWidget {
  const _PitchIntro({required this.learning});

  final Learning learning;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final phone = LearningDevice.phone(context);
    final zh = currentLanguage.isChinese;
    final muted = (tv ? context.text.titleSmall : context.text.bodyLarge)?.copyWith(
      color: colors.onSurfaceVariant,
      fontWeight: FontWeight.w400,
      height: 1.5,
    );

    Widget tick(String text) => Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(AppIcons.checkCircle, size: tv ? 20 : 16, color: LearningStyle.learning(colors)),
            const SizedBox(width: Space.xs),
            Flexible(
              child: Text(
                text,
                style: tv ? context.text.bodyLarge : context.text.bodyMedium,
              ),
            ),
          ],
        );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          tr('Learning pack'),
          style: context.text.labelLarge?.copyWith(
            color: colors.primary,
            fontWeight: FontWeight.w700,
            letterSpacing: 0.4,
          ),
        ),
        const SizedBox(height: Space.s),
        Semantics(
          header: true,
          child: Text(
            tr('Learn languages from the videos you love'),
            style: (tv ? context.text.headlineLarge : context.text.headlineMedium)?.copyWith(
              fontWeight: FontWeight.w800,
              height: 1.2,
            ),
          ),
        ),
        const SizedBox(height: Space.m),
        Text(
          tr(
            'Tap a word in the subtitles for its meaning, keep it with its line and sound, and review it just before you would forget it.',
          ),
          style: muted,
        ),
        const SizedBox(height: Space.l),
        Wrap(
          spacing: Space.l,
          runSpacing: Space.s,
          children: [
            tick(tr('Paid once, no subscription')),
            tick(tr('Up to 5 devices')),
            tick(tr('No account')),
            tick(tr('Works offline')),
          ],
        ),
        const SizedBox(height: Space.xl),
        LearningPriceTag(size: tv ? 30 : 26),
        const SizedBox(height: Space.m),
        Text(
          learningTrialLine(learning),
          style: tv ? context.text.bodyLarge : context.text.bodyMedium,
        ),
        if (learning.inTrial && learning.trialTotalLeft < learning.trialFree) ...[
          const SizedBox(height: Space.s),
          _TrialBar(used: (learning.trialFree - learning.trialTotalLeft) / learning.trialFree),
        ],
        const SizedBox(height: Space.l),
        FutureBuilder<Uri?>(
          future: cardCheckout(),
          builder: (context, snapshot) {
            final card = snapshot.data != null;
            final afdianFirst = zh || !card;
            final buttonHeight = tv ? 54.0 : Space.huge;

            final primaryButton = LearningFocusFrame(
              child: FilledButton.icon(
                style: LearningStyle.action(context).merge(
                  FilledButton.styleFrom(
                    minimumSize: Size(phone ? double.infinity : 0, buttonHeight),
                  ),
                ),
                onPressed: () =>
                    unawaited(afdianFirst ? openExternal(learningAfdianItem) : _buyByCard()),
                icon: Icon(AppIcons.sparkle, size: tv ? 22 : 18),
                label: Text(
                  afdianFirst
                      ? tr('Buy on Afdian (Alipay, WeChat)')
                      : tr('Buy on Ko-fi (card, PayPal)'),
                ),
              ),
            );

            return Wrap(
              spacing: Space.s,
              runSpacing: Space.s,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                primaryButton,
                if (card)
                  LearningFocusFrame(
                    child: OutlinedButton(
                      style: OutlinedButton.styleFrom(minimumSize: Size(0, buttonHeight)),
                      onPressed: () =>
                          unawaited(zh ? _buyByCard() : openExternal(learningAfdianItem)),
                      child: Text(
                        zh
                            ? tr('Buy on Ko-fi (card, PayPal)')
                            : tr('Buy on Afdian (Alipay, WeChat)'),
                      ),
                    ),
                  ),
                LearningFocusFrame(
                  child: OutlinedButton(
                    style: OutlinedButton.styleFrom(minimumSize: Size(0, buttonHeight)),
                    onPressed: () => unawaited(
                      openExternal(afdianFirst ? learningAfdianDuoItem : learningKofiDuoItem),
                    ),
                    child: Text(
                      tr('Two-person pack {0}', [afdianFirst ? learningDuoYuan : learningDuoEuro]),
                    ),
                  ),
                ),
              ],
            );
          },
        ),
        const SizedBox(height: Space.s),
        Wrap(
          spacing: Space.s,
          runSpacing: Space.xs,
          children: [
            LearningFocusFrame(
              child: TextButton(
                onPressed: () => unawaited(claimPurchase(context, learning, afdianFirst: zh)),
                child: Text(tr('I bought it: unlock')),
              ),
            ),
            if (learningReferralsOn && learning.friendReferral.isEmpty)
              LearningFocusFrame(
                child: TextButton(
                  onPressed: () => unawaited(enterFriendReferral(context, learning)),
                  child: Text(tr('Have a friend\'s referral code?')),
                ),
              ),
          ],
        ),
      ],
    );
  }
}

/// What a tap on a subtitle word gives, drawn as a still: a frame of a
/// video, its line with the word picked, and the word's card above it.
class _PitchDemo extends StatelessWidget {
  const _PitchDemo();

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final word = LearningStyle.learning(const ColorScheme.dark());
    // An illustration: drawn at one size and scaled to fit as a whole,
    // the text scale left out, so it never reflows or overflows.
    return ExcludeSemantics(
      child: AspectRatio(
        aspectRatio: 16 / 10,
        child: FittedBox(
          child: MediaQuery.withNoTextScaling(
            child: SizedBox(
              width: 480,
              height: 300,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(Radii.xl),
                child: DecoratedBox(
                  decoration: const BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topLeft,
                      end: Alignment.bottomRight,
                      colors: [Color(0xFF1B2A3A), Color(0xFF0E1620), Color(0xFF241A14)],
                    ),
                  ),
                  child: Stack(
                    children: [
                      Positioned(
                        right: -60,
                        top: -40,
                        child: Container(
                          width: 260,
                          height: 260,
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            gradient: RadialGradient(
                              colors: [
                                colors.primary.withValues(alpha: 0.35),
                                colors.primary.withValues(alpha: 0),
                              ],
                            ),
                          ),
                        ),
                      ),
                      Positioned(
                        left: Space.l,
                        top: Space.l,
                        child: Row(
                          children: [
                            Icon(
                              AppIcons.playCircle,
                              size: 16,
                              color: Colors.white.withValues(alpha: 0.72),
                            ),
                            const SizedBox(width: Space.xs),
                            Text(
                              'TED-Ed  ·  4:12',
                              style: TextStyle(
                                color: Colors.white.withValues(alpha: 0.72),
                                fontSize: 12,
                              ),
                            ),
                          ],
                        ),
                      ),
                      Align(
                        alignment: const Alignment(0, 0.82),
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Container(
                              width: 256,
                              padding: const EdgeInsets.all(Space.m),
                              decoration: BoxDecoration(
                                color: const Color(0xF21E1F24),
                                borderRadius: BorderRadius.circular(Radii.xl),
                                border: Border.all(color: Colors.white.withValues(alpha: 0.10)),
                                boxShadow: const [
                                  BoxShadow(
                                    color: Color(0x66000000),
                                    blurRadius: 24,
                                    offset: Offset(0, 8),
                                  ),
                                ],
                              ),
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Row(
                                    crossAxisAlignment: CrossAxisAlignment.baseline,
                                    textBaseline: TextBaseline.alphabetic,
                                    children: [
                                      const Text(
                                        'engine',
                                        style: TextStyle(
                                          color: Colors.white,
                                          fontSize: 20,
                                          fontWeight: FontWeight.w700,
                                        ),
                                      ),
                                      const SizedBox(width: Space.s),
                                      Expanded(
                                        child: Text(
                                          '/ˈendʒɪn/',
                                          maxLines: 1,
                                          overflow: TextOverflow.ellipsis,
                                          style: TextStyle(
                                            color: Colors.white.withValues(alpha: 0.65),
                                          ),
                                        ),
                                      ),
                                      Icon(
                                        AppIcons.speakerHigh,
                                        size: 16,
                                        color: Colors.white.withValues(alpha: 0.75),
                                      ),
                                    ],
                                  ),
                                  const SizedBox(height: Space.xs),
                                  Text(
                                    tr('n. engine; driving force'),
                                    style: TextStyle(
                                      color: Colors.white.withValues(alpha: 0.92),
                                      fontSize: 14,
                                    ),
                                  ),
                                  const SizedBox(height: Space.s),
                                  Container(
                                    padding: const EdgeInsets.symmetric(
                                      horizontal: Space.s + Space.xxs,
                                      vertical: Space.xs,
                                    ),
                                    decoration: BoxDecoration(
                                      color: word.withValues(alpha: 0.18),
                                      borderRadius: BorderRadius.circular(Radii.xxxl),
                                    ),
                                    child: Row(
                                      mainAxisSize: MainAxisSize.min,
                                      children: [
                                        Icon(AppIcons.plus, size: 14, color: word),
                                        const SizedBox(width: Space.xs),
                                        Flexible(
                                          child: Text(
                                            tr('Add to vocabulary book'),
                                            maxLines: 1,
                                            overflow: TextOverflow.ellipsis,
                                            style: TextStyle(
                                              color: word,
                                              fontSize: 12,
                                              fontWeight: FontWeight.w600,
                                            ),
                                          ),
                                        ),
                                      ],
                                    ),
                                  ),
                                ],
                              ),
                            ),
                            CustomPaint(
                              size: const Size(18, 9),
                              painter: _PointerPainter(const Color(0xF21E1F24)),
                            ),
                            const SizedBox(height: Space.xs),
                            Container(
                              padding: const EdgeInsets.symmetric(
                                horizontal: Space.m,
                                vertical: Space.xs + Space.xxs,
                              ),
                              decoration: BoxDecoration(
                                color: Colors.black.withValues(alpha: 0.58),
                                borderRadius: BorderRadius.circular(Radii.m),
                              ),
                              child: Text.rich(
                                TextSpan(
                                  style: const TextStyle(
                                    color: Colors.white,
                                    fontSize: 17,
                                    fontWeight: FontWeight.w600,
                                  ),
                                  children: [
                                    const TextSpan(text: 'Curiosity is the '),
                                    TextSpan(
                                      text: 'engine',
                                      style: TextStyle(
                                        color: word,
                                        decoration: TextDecoration.underline,
                                        decorationColor: word,
                                        decorationThickness: 2,
                                      ),
                                    ),
                                    const TextSpan(text: ' of discovery.'),
                                  ],
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// A small triangle pointing down, under a card.
class _PointerPainter extends CustomPainter {
  _PointerPainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) => canvas.drawPath(
        Path()
          ..moveTo(0, 0)
          ..lineTo(size.width, 0)
          ..lineTo(size.width / 2, size.height)
          ..close(),
        Paint()..color = color,
      );

  @override
  bool shouldRepaint(_PointerPainter old) => old.color != color;
}

/// The pack's features: an icon, a title and a line each, in up to three
/// columns, without heavy nested boxes.
class _PitchFeatures extends StatelessWidget {
  const _PitchFeatures({required this.width});

  final double width;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;
    final features = [
      (
        AppIcons.handTap,
        tr('Tap any word in a subtitle'),
        tr(
          'Offline dictionaries for nine languages, Chinese meanings first; conjugated and inflected forms lead to their word.',
        ),
      ),
      (
        AppIcons.textAa,
        tr('Readings above the words'),
        tr('Pinyin above Chinese, kana above Japanese, romanization above Korean.'),
      ),
      (
        AppIcons.sparkle,
        tr('Harder words stand out'),
        tr(
          'English words above your level are highlighted, from middle school and CET-4 up to TOEFL, IELTS and GRE; Korean words show their level.',
        ),
      ),
      (
        AppIcons.speakerHigh,
        tr('Hear it'),
        tr('The word read aloud, or the line once more in the speaker\'s own voice.'),
      ),
      (
        AppIcons.bookOpenText,
        tr('A vocabulary book that remembers where'),
        tr(
          'Each word keeps its line, translation, video and moment: tap it to watch that moment again.',
        ),
      ),
      (
        AppIcons.brain,
        tr('Review at the right time'),
        tr(
          'Words come back just before you would forget them, in the line they were said in, with its own sound.',
        ),
      ),
      (
        AppIcons.cards,
        tr('Anki with the real sound'),
        tr(
          'Send words to Anki in one tap with the audio of the line, or save an Anki import file or CSV.',
        ),
      ),
      (
        AppIcons.graduationCap,
        tr('Study a video in four steps'),
        tr('Listen without subtitles, read along, shadow the hard lines, listen again.'),
      ),
      (
        AppIcons.cloudSlash,
        tr('Works offline'),
        tr(
          'Dictionaries live on your computer: lookups need no internet and send nothing anywhere.',
        ),
      ),
    ];
    final growth = textGrowth(context);
    final across = growth > 1.4
        ? 1
        : tv
            ? (width > 820 ? 2 : 1)
            : (width > 780 ? 3 : (width > 480 ? 2 : 1));
    final each = (width - (across - 1) * Space.xl) / across;

    return Wrap(
      spacing: Space.xl,
      runSpacing: Space.xl,
      children: [
        for (final (i, (icon, title, detail)) in features.indexed)
          Entrance(
            duration: learningMotion(context, math.min(300, 200 + 12 * i)),
            scale: 0.98,
            child: SizedBox(
              width: each,
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  ExcludeSemantics(
                    child: Container(
                      width: tv ? 44 : 40,
                      height: tv ? 44 : 40,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        color: colors.primary.withValues(alpha: 0.12),
                        borderRadius: context.controlRadius,
                      ),
                      child: Icon(icon, size: tv ? 22 : 20, color: colors.primary),
                    ),
                  ),
                  const SizedBox(width: Space.m),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          title,
                          style: (tv ? context.text.titleMedium : context.text.titleSmall)
                              ?.copyWith(fontWeight: FontWeight.w700),
                        ),
                        const SizedBox(height: Space.xxs),
                        Text(
                          detail,
                          style: (tv ? context.text.bodyMedium : context.text.bodySmall)?.copyWith(
                            color: colors.onSurfaceVariant,
                            height: 1.5,
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}
