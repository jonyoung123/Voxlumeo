import { z } from "zod";
import { invokeCommand } from "@/core/tauri/invoke";

export const libraryUsageSchema = z.object({
  importedSongs: z.number().int(),
  importedBooks: z.number().int(),
  importedBytes: z.number().int(),
});
export type LibraryUsage = z.infer<typeof libraryUsageSchema>;

/** Disk used by the user's imported songs and books (desktop only). */
export const getLibraryUsage = () => invokeCommand("get_library_usage", libraryUsageSchema);
