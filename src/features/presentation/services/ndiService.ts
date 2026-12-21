import { z } from "zod";
import { invokeCommand } from "@/core/tauri/invoke";
import { ndiStatusSchema, type NdiResolution } from "../models/ndi";

export type NdiPage = "home" | "download" | "tools";

/** NDI output commands (desktop only; checked natively). */
export const ndiService = {
  status: () => invokeCommand("get_ndi_status", ndiStatusSchema),
  start: () => invokeCommand("start_ndi_output", ndiStatusSchema),
  stop: () => invokeCommand("stop_ndi_output", ndiStatusSchema),
  configure: (sourceName: string, resolution: NdiResolution) =>
    invokeCommand("set_ndi_config", ndiStatusSchema, { sourceName, resolution }),
  openPage: (page: NdiPage) => invokeCommand("open_ndi_page", z.null(), { page }),
};

export const NDI_EVENTS = { status: "ndi:status" } as const;
