import { z } from "zod";
import { invokeCommand } from "@/core/tauri/invoke";
import { onlineBibleSnapshotSchema, onlineChapterSchema, onlineVersionSchema } from "../models/onlineBible";

/** API.Bible (desktop only). Consent and the key are checked natively. */
export const onlineBibleService = {
  status: () => invokeCommand("get_online_bible_status", onlineBibleSnapshotSchema),
  saveKey: (key: string) => invokeCommand("save_online_bible_key", onlineBibleSnapshotSchema, { key }),
  removeKey: () => invokeCommand("remove_online_bible_key", onlineBibleSnapshotSchema),
  versions: (refresh: boolean) => invokeCommand("list_online_bible_versions", z.array(onlineVersionSchema), { refresh }),
  chapter: (edition: string, book: string, chapter: number) =>
    invokeCommand("get_online_bible_chapter", onlineChapterSchema, { edition, book, chapter }),
  openPage: (page: "home" | "keys") => invokeCommand("open_api_bible_page", z.null(), { page }),
};
