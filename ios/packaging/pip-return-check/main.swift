// Checks PipReturn (vendor/media_kit_video/ios/Classes/plugin): a
// picture-in-picture window closes when the app comes back from the
// background, in either order of the app's and the scene's notifications,
// and a window opened with the app on screen stays.
//
// swiftc vendor/media_kit_video/ios/Classes/plugin/PipReturn.swift \
//   ios/packaging/pip-return-check/main.swift -o pip-return-check && ./pip-return-check

import Foundation

var failures = 0

func expect(_ what: String, _ got: Bool, _ wanted: Bool) {
  if got != wanted {
    print("FAIL: \(what): \(got), wanted \(wanted)")
    failures += 1
  }
}

// The app's order: background, will enter foreground (still inactive),
// then active.
do {
  var state = PipReturn()
  state.leftApp()
  expect("inactive on the way back", state.enteringForeground(active: false), false)
  expect("active after the way back", state.becameActive(), true)
  expect("a second activation", state.becameActive(), false)
}

// A scene app whose activation comes before the app's will-enter-foreground.
do {
  var state = PipReturn()
  state.leftApp()
  expect("scene activated first", state.becameActive(), true)
  expect("late will-enter-foreground, already active", state.enteringForeground(active: true), true)
  expect("then the app's activation", state.becameActive(), false)
}

// No background notification at all: will-enter-foreground alone is enough.
do {
  var state = PipReturn()
  expect("only will-enter-foreground", state.enteringForeground(active: false), false)
  expect("then active", state.becameActive(), true)
}

// A window opened in the app: activations without a trip away leave it.
do {
  var state = PipReturn()
  expect("activation in the app", state.becameActive(), false)
  expect("another activation in the app", state.becameActive(), false)
}

// A trip away before the window was opened is used up on the return.
do {
  var state = PipReturn()
  state.leftApp()
  _ = state.enteringForeground(active: false)
  _ = state.becameActive()
  expect("window opened later, app activated again", state.becameActive(), false)
}

if failures > 0 {
  print("\(failures) failed")
  exit(1)
}
print("picture in picture closes on return: all checks passed")
