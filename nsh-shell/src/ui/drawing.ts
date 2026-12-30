import type {ImageAsset} from 'nsh';

const SIZE = /^<svg[^>]* width="([\d.]+)" height="([\d.]+)"/;

/** [svg], drawn by the app, as a picture for `Image`, until [forgetDrawing];
 * null when empty. It is an address with its size beside it: a view that
 * shows a document written into the address, or one of unknown size, reads
 * all of it once more, and a page has dozens of them. */
export function drawing(svg: string): ImageAsset | null {
  if (!svg) return null;
  const [, width, height] = SIZE.exec(svg) ?? [];
  return {
    url: URL.createObjectURL(new Blob([svg], {type: 'image/svg+xml'})),
    size: {width: Number(width), height: Number(height)},
  };
}

/** Lets go of [picture]; a view that shows it keeps it. */
export function forgetDrawing(picture: ImageAsset | null): void {
  if (picture) URL.revokeObjectURL(picture.url);
}
