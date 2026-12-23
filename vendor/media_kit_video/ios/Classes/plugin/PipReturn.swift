// Lumtub: when picture in picture closes as the app comes back
// (PlayerLayer.swift). Plain Swift, so ios/packaging/pip-return-check can
// run it on a Mac.

/// Whether a picture-in-picture window open now belongs back in the app:
/// only after a trip to the background, whichever order the app's and its
/// scene's notifications come in. A window opened with the app on screen
/// stays.
struct PipReturn {
  /// Set when the app leaves for the background, until it is back and
  /// active.
  private(set) var away = false

  /// The app (or its scene) went to the background.
  mutating func leftApp() {
    away = true
  }

  /// The app (or its scene) is about to come to the foreground; [active]:
  /// whether the app is active already. True when the window closes now.
  mutating func enteringForeground(active: Bool) -> Bool {
    away = true
    return becameActive(active)
  }

  /// The app (or its scene) became active. True when the window closes now.
  mutating func becameActive(_ active: Bool = true) -> Bool {
    guard away, active else { return false }
    away = false
    return true
  }
}
