// What takes Back before the page is left, such as a search on the page:
// each holder says whether it used the press.

const holders = new Set<() => boolean>();

/** Adds [holder]; the returned function takes it out. */
export function holdBack(holder: () => boolean): () => void {
  holders.add(holder);
  return () => void holders.delete(holder);
}

/** Whether a holder used this Back. */
export function takeBack(): boolean {
  return [...holders].some(holder => holder());
}
