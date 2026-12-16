"use client";

import { useHashSelection } from "@/core/utils/useHashSelection";
import { parseGuideHash, type GuideId } from "../models/guides";

/** Selected guide from the URL hash (`/guide#obs-overlay`), or null (list / default). */
export function useGuideTopic() {
  return useHashSelection<GuideId>(parseGuideHash);
}
