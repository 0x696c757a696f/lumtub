part of 'learning_page.dart';

/// Referral codes are built but not offered yet: they wait until there
/// are enough buyers for them to matter.
const learningReferralsOn = false;

/// The pack's referral page link, shared with a referral code.
const learningReferralLink = 'https://lumtub.app/learn';

/// The text a buyer shares with their referral code.
String referralShareText(String code) => tr(
      'I learn languages with Lumtub: tap any word in a video\'s subtitles for its meaning, save it with the line, and review it later. With my referral code {0} your free trial grows from {1} to {2} word lookups: {3}',
      [code, Learning.trialTotal, Learning.trialReferred, learningReferralLink],
    );

/// Asks for a friend's referral code and checks it with the server: the
/// trial grows, and the purchase claimed later counts for the friend.
Future<void> enterFriendReferral(BuildContext context, Learning learning) async {
  final messenger = ScaffoldMessenger.maybeOf(context);
  var busy = false;
  String? error;
  final ok = await showPanel<bool>(
    context,
    (context) => DialogTextFields(
      initial: const [''],
      builder: (context, fields) => StatefulBuilder(
        builder: (context, setState) {
          final [field] = fields;
          Future<void> check() async {
            if (busy || field.text.trim().isEmpty) return;
            setState(() {
              busy = true;
              error = null;
            });
            final result = await learning.useReferral(field.text);
            if (!context.mounted) return;
            if (result == ReferralCheck.ok) {
              Navigator.pop(context, true);
              return;
            }
            setState(() {
              busy = false;
              error = result == ReferralCheck.offline
                  ? tr('Could not reach the license server. Check your connection and try again.')
                  : tr('This is not a referral code. It has six letters and digits, like 7KQ2MX.');
            });
          }

          return PanelDialog(
            title: Text(tr('A friend\'s referral code')),
            scrollable: true,
            content: ConstrainedBox(
              constraints: BoxConstraints(maxWidth: dialogWidth(context, 420)),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    tr(
                      'With a friend\'s code your free trial grows from {0} to {1} word lookups. If you buy the pack later, your friend is thanked for it.',
                      [Learning.trialTotal, Learning.trialReferred],
                    ),
                    style: context.text.bodyMedium?.copyWith(
                      color: context.colors.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: Space.m),
                  TextField(
                    controller: field,
                    autofocus: true,
                    enabled: !busy,
                    textCapitalization: TextCapitalization.characters,
                    maxLength: 8,
                    onSubmitted: (_) => unawaited(check()),
                    decoration: InputDecoration(
                      labelText: tr('Referral code'),
                      errorText: error,
                      errorMaxLines: 3,
                    ),
                  ),
                ],
              ),
            ),
            actions: [
              LearningFocusFrame(
                child: TextButton(
                  onPressed: busy ? null : () => Navigator.pop(context, false),
                  child: Text(tr('Cancel')),
                ),
              ),
              LearningFocusFrame(
                child: FilledButton(
                  style: LearningStyle.action(context),
                  onPressed: busy ? null : () => unawaited(check()),
                  child: busy
                      ? const SizedBox(
                          width: 16,
                          height: 16,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : Text(tr('Use the code')),
                ),
              ),
            ],
          );
        },
      ),
    ),
  );
  if (ok ?? false) {
    messenger?.showSnackBar(
      SnackBar(
        content: Text(
          tr(
            'Referral code saved: {0} free word lookups with everything on.',
            [Learning.trialReferred],
          ),
        ),
      ),
    );
  }
}

/// 推荐好友: the buyer's referral code, how to share it, and what it has
/// brought so far. Asked from the server each time the page opens.
class _ReferralCard extends StatefulWidget {
  const _ReferralCard({required this.learning});

  final Learning learning;

  @override
  State<_ReferralCard> createState() => _ReferralCardState();
}

class _ReferralCardState extends State<_ReferralCard> {
  late Future<ReferralStatus?> _status = widget.learning.referralStatus();

  void _copy(String text, String done) {
    Haptics.select();
    unawaited(Clipboard.setData(ClipboardData(text: text)));
    ScaffoldMessenger.maybeOf(context)?.showSnackBar(SnackBar(content: Text(done)));
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final tv = LearningDevice.tv;

    return _Panel(
      child: Padding(
        padding: EdgeInsets.all(tv ? Space.xl : Space.l),
        child: FutureBuilder<ReferralStatus?>(
          future: _status,
          builder: (context, snapshot) {
            final status = snapshot.data;
            final title = _CardTitle(
              icon: AppIcons.usersThree,
              title: tr('Recommend it to friends'),
              subtitle: tr(
                'Friends who use your code get {0} free word lookups instead of {1}.',
                [Learning.trialReferred, Learning.trialTotal],
              ),
            );
            if (snapshot.connectionState != ConnectionState.done) {
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  title,
                  const SizedBox(height: Space.l),
                  const LinearProgressIndicator(),
                ],
              );
            }
            if (status == null) {
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  title,
                  const SizedBox(height: Space.m),
                  Text(
                    tr('Could not reach the license server. Check your connection and try again.'),
                    style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                  ),
                  const SizedBox(height: Space.s),
                  LearningFocusFrame(
                    child: OutlinedButton(
                      onPressed: () => setState(() => _status = widget.learning.referralStatus()),
                      child: Text(tr('Try again')),
                    ),
                  ),
                ],
              );
            }

            Widget stat(String value, String label) => Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      value,
                      style: context.text.headlineSmall?.copyWith(
                        fontWeight: FontWeight.w700,
                        color: colors.primary,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                    Text(
                      label,
                      style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant),
                    ),
                  ],
                );

            return Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                title,
                const SizedBox(height: Space.l),
                Wrap(
                  spacing: Space.m,
                  runSpacing: Space.s,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    DecoratedBox(
                      decoration: BoxDecoration(
                        color: colors.surfaceContainer,
                        borderRadius: context.controlRadius,
                        border: Border.all(color: colors.outlineVariant),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: Space.l,
                          vertical: Space.s,
                        ),
                        child: SelectableText(
                          status.code,
                          style: context.text.headlineSmall?.copyWith(
                            fontWeight: FontWeight.w700,
                            letterSpacing: 4,
                            fontFeatures: const [FontFeature.tabularFigures()],
                          ),
                        ),
                      ),
                    ),
                    LearningFocusFrame(
                      child: OutlinedButton.icon(
                        style: tv ? OutlinedButton.styleFrom(minimumSize: const Size(0, 48)) : null,
                        onPressed: () => _copy(status.code, tr('Referral code copied')),
                        icon: Icon(AppIcons.copy, size: 16),
                        label: Text(tr('Copy code')),
                      ),
                    ),
                    LearningFocusFrame(
                      child: FilledButton.icon(
                        style: LearningStyle.action(context).copyWith(
                          minimumSize: tv ? const WidgetStatePropertyAll(Size(0, 48)) : null,
                        ),
                        onPressed: () => _copy(
                          referralShareText(status.code),
                          tr('Message copied: paste it to a friend'),
                        ),
                        icon: Icon(AppIcons.share, size: 16),
                        label: Text(tr('Copy a message to share')),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: Space.l),
                Wrap(
                  spacing: Space.xxl,
                  runSpacing: Space.m,
                  children: [
                    stat('${status.confirmed}', tr('Orders that count')),
                    stat('${status.pending}', tr('Orders waiting')),
                  ],
                ),
                const SizedBox(height: Space.m),
                Text(
                  tr(
                    'An order counts {0} days after it was paid, if it was not refunded. Orders by the same email or from your own devices do not count. Your friends\' names and emails are never shown or kept for this.',
                    [status.holdDays],
                  ),
                  style: context.text.bodySmall?.copyWith(
                    color: colors.onSurfaceVariant,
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

/// The other codes of a two-person pack, each with a copy button and the
/// line to send with it.
class ShareCodesBox extends StatelessWidget {
  const ShareCodesBox({super.key, required this.codes});

  final List<String> codes;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final stack = textGrowth(context) > 1.35 || LearningDevice.phone(context);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: Text(
            tr('Code for the person sharing your pack'),
            style: context.text.titleSmall?.copyWith(fontWeight: FontWeight.w700),
          ),
        ),
        const SizedBox(height: Space.xs),
        Text(
          tr(
            'Your two-person pack has a second code. It is a license of its own, on up to 5 devices: send it to the friend you share with. They enter it under Learning › I bought it: unlock › Have a license code?',
          ),
          style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant, height: 1.5),
        ),
        for (final code in codes) ...[
          const SizedBox(height: Space.m),
          DecoratedBox(
            decoration: BoxDecoration(
              color: colors.surfaceContainer,
              borderRadius: context.controlRadius,
              border: Border.all(color: colors.outlineVariant),
            ),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: Space.s),
              child: stack
                  ? Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        SelectableText(
                          code,
                          style: context.text.bodySmall?.copyWith(fontFamily: 'monospace'),
                        ),
                        const SizedBox(height: Space.s),
                        Align(
                          alignment: AlignmentDirectional.centerStart,
                          child: _copyCodeButton(context, code),
                        ),
                      ],
                    )
                  : Row(
                      children: [
                        Expanded(
                          child: SelectableText(
                            code,
                            maxLines: 1,
                            style: context.text.bodySmall?.copyWith(fontFamily: 'monospace'),
                          ),
                        ),
                        const SizedBox(width: Space.s),
                        _copyCodeButton(context, code),
                      ],
                    ),
            ),
          ),
        ],
      ],
    );
  }

  Widget _copyCodeButton(BuildContext context, String code) => LearningFocusFrame(
        child: OutlinedButton.icon(
          onPressed: () {
            Haptics.select();
            unawaited(
              Clipboard.setData(
                ClipboardData(
                  text: tr(
                    'Here is your Lumtub learning pack code. In Lumtub, open Learning › I bought it: unlock › Have a license code? and paste it:\n{0}',
                    [code],
                  ),
                ),
              ),
            );
            ScaffoldMessenger.maybeOf(context)?.showSnackBar(
              SnackBar(content: Text(tr('Code copied: send it to your friend'))),
            );
          },
          icon: Icon(AppIcons.copy, size: 16),
          label: Text(tr('Copy')),
        ),
      );
}
