/**
 * A user-selected file sent to a native import command as bytes (never a
 * path). The native side re-validates type, size and rights confirmation.
 */
export interface UploadInput {
  fileName: string;
  bytes: Uint8Array;
  title?: string;
  author?: string;
  rightsConfirmed: boolean;
}

export const MAX_UPLOAD_BYTES = 20 * 1024 * 1024;

export function uploadHeaders(input: UploadInput): Record<string, string> {
  const headers: Record<string, string> = {
    "x-voxlumeo-file-name": input.fileName,
    "x-voxlumeo-rights-confirmed": input.rightsConfirmed ? "true" : "false",
  };
  if (input.title?.trim()) headers["x-voxlumeo-title"] = input.title.trim();
  if (input.author?.trim()) headers["x-voxlumeo-author"] = input.author.trim();
  return headers;
}
