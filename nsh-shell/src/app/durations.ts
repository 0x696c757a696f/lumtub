// The lengths a list of videos can be narrowed to (lib/models.dart
// `SearchDuration`), by the names the Rust side reads them by.

/** Any length, under 4 minutes, 4 to 20, over 20. */
export const DURATIONS = [
  { value: "any", label: "Any duration" },
  { value: "short", label: "Under 4 minutes" },
  { value: "medium", label: "4–20 minutes" },
  { value: "long", label: "Over 20 minutes" },
];
