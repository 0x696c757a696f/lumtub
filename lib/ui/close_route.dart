import 'package:material_ui/material_ui.dart';

import '../app_log.dart';

/// Closes the dialog, sheet or page that [context] is in, and nothing
/// else. A plain [Navigator.pop] closes whatever is on top: after an
/// await, a second tap, or from a panel that lives in the overlay rather
/// than in a route of its own, that can be the window's only page, which
/// leaves the window empty.
void closeRoute<T extends Object?>(BuildContext context, [T? result]) {
  if (!context.mounted) return;
  final route = ModalRoute.of(context);
  final navigator = route?.navigator;
  if (route == null || navigator == null || !route.isActive || route.isFirst) return;
  if (route.isCurrent) {
    navigator.pop<T>(result);
  } else {
    navigator.removeRoute(route, result);
  }
}

/// The window's first page. It never leaves: popping it would leave the
/// window empty, with only the backdrop drawn behind the pages.
class HomeRoute<T> extends MaterialPageRoute<T> {
  HomeRoute({required super.builder, super.settings});

  @override
  // ignore: must_call_super, the page stays, so it isn't completed.
  bool didPop(T? result) {
    logError('Kept the first page from closing', null, StackTrace.current);
    return false;
  }
}
