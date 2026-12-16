import { z } from "zod";
import { invokeCommand } from "./invoke";

/** Contract for the native `get_app_info` command (src-tauri/src/commands/app.rs). */
export const appInfoSchema = z.object({
  contractVersion: z.literal(1),
  name: z.string(),
  version: z.string(),
  tauriVersion: z.string(),
  os: z.string(),
  arch: z.string(),
  debug: z.boolean(),
});

export type AppInfo = z.infer<typeof appInfoSchema>;

export function getAppInfo(): Promise<AppInfo> {
  return invokeCommand("get_app_info", appInfoSchema);
}
