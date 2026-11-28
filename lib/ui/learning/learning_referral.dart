part of 'learning_page.dart';

/// The pack's referral page link, shared with a referral code.
const learningReferralLink = 'https://lumtub.app/learn';

/// [amount] in [currency] (ISO code) as people write it.
String referralMoney(String currency, double amount) {
  final whole = amount == amount.roundToDouble();
  final number = whole ? amount.toStringAsFixed(0) : amount.toStringAsFixed(2);
  return switch (currency) {
    'CNY' => '¥$number',
    'EUR' => '€$number',
    'USD' => '\$$number',
    _ => '$number $currency',
  };
}

/// Each currency's sum, joined: "¥59.40 + €3.60"; '' when there is none.
String referralSums(Map<String, double> sums) => [
      for (final e in sums.entries)
        if (e.value > 0) referralMoney(e.key, e.value)
    ].join(' + ');

/// The text a buyer shares with their referral code.
String referralShareText(String code) => tr(
    'I learn languages with Lumtub: tap any word in a video\'s subtitles for its meaning, save it with the line, and review it later. With my referral code {0} your free trial grows from {1} to {2} word lookups: {3}',
    [code, Learning.trialTotal, Learning.trialReferred, learningReferralLink]);

/// Asks for a friend's referral code and checks it with the server: the
/// trial grows, and the purchase claimed later counts for the friend.
Future<void> enterFriendReferral(BuildContext context, Learning learning) async {
  final messenger = ScaffoldMessenger.maybeOf(context);
  var busy = false;
  String? error;
  final ok = await showDialog<bool>(
    context: context,
    builder: (context) => DialogTextFields(
      initial: const [''],
      builder: (context, fields) => StatefulBuilder(builder: (context, setState) {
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

        return AlertDialog(
          title: Text(tr('A friend\'s referral code')),
          content: SizedBox(
            width: 400,
            child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(tr(
                      'With a friend\'s code your free trial grows from {0} to {1} word lookups. If you buy the pack later, your friend is thanked for it.',
                      [Learning.trialTotal, Learning.trialReferred])),
                  const SizedBox(height: 12),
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
                      border: const OutlineInputBorder(),
                    ),
                  ),
                ]),
          ),
          actions: [
            TextButton(
                onPressed: busy ? null : () => Navigator.pop(context, false),
                child: Text(tr('Cancel'))),
            FilledButton(
              onPressed: busy ? null : () => unawaited(check()),
              child: busy
                  ? const SizedBox(
                      width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2))
                  : Text(tr('Use the code')),
            ),
          ],
        );
      }),
    ),
  );
  if (ok ?? false) {
    messenger?.showSnackBar(SnackBar(
        content: Text(tr('Referral code saved: {0} free word lookups with everything on.',
            [Learning.trialReferred]))));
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
    unawaited(Clipboard.setData(ClipboardData(text: text)));
    ScaffoldMessenger.maybeOf(context)?.showSnackBar(SnackBar(content: Text(done)));
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(Space.l),
        child: FutureBuilder<ReferralStatus?>(
          future: _status,
          builder: (context, snapshot) {
            final status = snapshot.data;
            final percent = ((status?.share ?? 0.3) * 100).round();
            final title = _CardTitle(
              icon: AppIcons.usersThree,
              title: tr('Recommend it to friends'),
              subtitle: tr(
                  'Friends get {0} free lookups instead of {1}; you get {2}% of each order they place.',
                  [Learning.trialReferred, Learning.trialTotal, percent]),
            );
            if (snapshot.connectionState != ConnectionState.done) {
              return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                title,
                const SizedBox(height: Space.l),
                const LinearProgressIndicator(),
              ]);
            }
            if (status == null) {
              return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                title,
                const SizedBox(height: Space.m),
                Text(tr('Could not reach the license server. Check your connection and try again.'),
                    style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                TextButton(
                    onPressed: () => setState(() => _status = widget.learning.referralStatus()),
                    child: Text(tr('Try again'))),
              ]);
            }
            Widget stat(String value, String label) =>
                Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text(value,
                      style: context.text.headlineSmall
                          ?.copyWith(fontWeight: FontWeight.w700, color: colors.primary)),
                  Text(label,
                      style: context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                ]);
            final earned = referralSums(status.earned);
            final waiting = referralSums(status.waiting);
            return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              title,
              const SizedBox(height: Space.l),
              Wrap(
                  spacing: Space.m,
                  runSpacing: Space.s,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    SelectableText(status.code,
                        style: context.text.headlineMedium?.copyWith(
                            fontWeight: FontWeight.w700,
                            letterSpacing: 4,
                            fontFeatures: const [FontFeature.tabularFigures()])),
                    OutlinedButton.icon(
                      onPressed: () => _copy(status.code, tr('Referral code copied')),
                      icon: Icon(AppIcons.copy, size: 16),
                      label: Text(tr('Copy code')),
                    ),
                    FilledButton.icon(
                      onPressed: () => _copy(referralShareText(status.code),
                          tr('Message copied: paste it to a friend')),
                      icon: Icon(AppIcons.share, size: 16),
                      label: Text(tr('Copy a message to share')),
                    ),
                  ]),
              const SizedBox(height: Space.l),
              Wrap(spacing: Space.xxl, runSpacing: Space.m, children: [
                stat('${status.confirmed}', tr('Orders that count')),
                stat(earned.isEmpty ? referralMoney('CNY', 0) : earned, tr('Earned')),
                if (status.pending > 0) stat('${status.pending}', tr('Waiting ({0})', [waiting])),
              ]),
              const SizedBox(height: Space.m),
              Text(
                tr('An order counts {0} days after it was paid, if it was not refunded. Orders by the same email or from your own devices do not count. Your friends\' names and emails are never shown or kept for this.',
                    [status.holdDays]),
                style:
                    context.text.bodySmall?.copyWith(color: colors.onSurfaceVariant, height: 1.5),
              ),
            ]);
          },
        ),
      ),
    );
  }
}
