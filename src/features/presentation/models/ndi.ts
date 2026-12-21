import { z } from "zod";

/** NDI® output (ADR-0010). NDI® is a registered trademark of Vizrt NDI AB. */
export const NDI_RESOLUTIONS = [
  { value: "hd720", label: "1280 × 720" },
  { value: "hd1080", label: "1920 × 1080" },
  { value: "uhd2160", label: "3840 × 2160" },
  { value: "vertical1080", label: "1080 × 1920 (vertical)" },
] as const;

export const ndiResolutionSchema = z.enum(["hd720", "hd1080", "uhd2160", "vertical1080"]);
export type NdiResolution = z.infer<typeof ndiResolutionSchema>;

export const ndiConfigSchema = z.object({
  enabled: z.boolean(),
  sourceName: z.string(),
  resolution: ndiResolutionSchema,
});
export type NdiConfig = z.infer<typeof ndiConfigSchema>;

export const ndiStatusSchema = z.object({
  runtimeFound: z.boolean(),
  runtimeVersion: z.string().nullable(),
  runtimeMessage: z.string().nullable(),
  downloadUrl: z.string(),
  running: z.boolean(),
  config: ndiConfigSchema,
  receivers: z.number().int().nonnegative(),
  message: z.string().nullable(),
  /** While sending: the name receivers list, e.g. "STUDIO-MAC.LOCAL (Voxlumeo Program)". */
  networkName: z.string().nullable().catch(null),
  /** This computer's network address(es), to add by hand on a receiver. */
  addresses: z.array(z.string()).catch([]),
});
export type NdiStatus = z.infer<typeof ndiStatusSchema>;

export const NDI_TRADEMARK = "NDI® is a registered trademark of Vizrt NDI AB.";
export const NDI_SOURCE_NAME_MAX = 48;

/** Mirrors the native rule: NDI adds "COMPUTER (…)" itself, so no brackets. */
export function isValidNdiSourceName(name: string): boolean {
  const trimmed = name.trim();
  return trimmed.length > 0 && [...trimmed].length <= NDI_SOURCE_NAME_MAX && /^[\p{L}\p{N} ._-]+$/u.test(trimmed);
}
