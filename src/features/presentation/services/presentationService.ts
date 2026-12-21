import { z } from "zod";
import { invokeCommand } from "@/core/tauri/invoke";
import {
  audienceStatusSchema,
  monitorSchema,
  overlayStatusSchema,
  presentableContentSchema,
  programSnapshotSchema,
  renderPayloadSchema,
  type ContentRef,
  type Navigation,
  type OutputStyle,
  type OutputTarget,
} from "../models/program";
import { followStatusSchema } from "../models/follow";

/**
 * Typed wrappers for the native program, projector and overlay commands
 * (docs/architecture/ipc-contracts.md). Content-changing calls carry the
 * revision the operator acted on; the native side rejects stale ones.
 */
export const presentationService = {
  resolve: (contentRef: ContentRef) => invokeCommand("resolve_content", presentableContentSchema, { contentRef }),
  snapshot: () => invokeCommand("get_program_snapshot", programSnapshotSchema),
  takeLive: (contentRef: ContentRef, blockIndex: number, expectedRevision: number) =>
    invokeCommand("take_live", programSnapshotSchema, { contentRef, blockIndex, expectedRevision }),
  /** `automatic`: a Follow timing move, not the operator taking control. */
  navigate: (navigation: Navigation, expectedRevision: number, automatic = false) =>
    invokeCommand("navigate_program", programSnapshotSchema, { navigation, expectedRevision, automatic }),
  setLock: (locked: boolean) => invokeCommand("set_program_lock", programSnapshotSchema, { locked }),
  blank: () => invokeCommand("blank_program", programSnapshotSchema),
  restore: () => invokeCommand("restore_program", programSnapshotSchema),
  clear: (expectedRevision: number) => invokeCommand("clear_program", programSnapshotSchema, { expectedRevision }),
  setStyle: (target: OutputTarget, style: OutputStyle, expectedRevision: number) =>
    invokeCommand("set_output_style", programSnapshotSchema, { target, style, expectedRevision }),

  monitors: () => invokeCommand("get_display_monitors", z.array(monitorSchema)),
  audienceStatus: () => invokeCommand("get_audience_status", audienceStatusSchema),
  openAudience: (monitorId: string | null, fullscreen: boolean) =>
    invokeCommand("open_audience_window", audienceStatusSchema, { monitorId, fullscreen }),
  closeAudience: () => invokeCommand("close_audience_window", audienceStatusSchema),
  audienceSnapshot: () => invokeCommand("get_audience_snapshot", renderPayloadSchema),
  /** Audience window only: Esc leaves fullscreen. */
  leaveAudienceFullscreen: () => invokeCommand("leave_audience_fullscreen", audienceStatusSchema),

  overlayStatus: () => invokeCommand("get_overlay_status", overlayStatusSchema),
  startOverlay: (anyPort = false) => invokeCommand("start_overlay_service", overlayStatusSchema, { anyPort }),
  stopOverlay: () => invokeCommand("stop_overlay_service", overlayStatusSchema),
  rotateOverlayToken: () => invokeCommand("rotate_overlay_token", overlayStatusSchema),
  setOverlayPort: (port: number) => invokeCommand("set_overlay_port", overlayStatusSchema, { port }),

  followStatus: () => invokeCommand("get_follow_status", followStatusSchema),
  setFollowMode: (enabled: boolean) => invokeCommand("set_follow_mode", followStatusSchema, { enabled }),
};

export type PresentationService = typeof presentationService;

export const PRESENTATION_EVENTS = {
  programUpdated: "presentation:program-updated",
  displayStatus: "presentation:display-status",
  audienceRender: "audience:render",
  broadcastStatus: "broadcast:status",
  broadcastClients: "broadcast:clients",
  followStatus: "follow:status",
  followMoved: "follow:moved",
} as const;
