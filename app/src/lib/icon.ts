/** An icon image on its way to the core, or already stored: base64 text and its media type. */
export interface IconImage {
  base64: string;
  mime: string;
}

/** The most an upload may be; the core refuses more before it reads the file. */
export const MAX_ICON_INPUT_BYTES = 8 * 1024 * 1024;

/** A stored icon is always the pipeline's PNG; an upload may still be a JPEG. */
export const STORED_ICON_MIME = "image/png";

export function iconDataUri(image: IconImage): string {
  return `data:${image.mime};base64,${image.base64}`;
}