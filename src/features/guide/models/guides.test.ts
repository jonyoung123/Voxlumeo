import { describe, expect, it } from "vitest";
import { NAV_ITEMS } from "@/core/config/navigation";
import { parseSettingsHash } from "@/features/settings/models/settingsCategories";
import {
  GUIDES,
  GUIDE_IDS,
  availabilityLabel,
  getGuide,
  guideAvailability,
  nextGuide,
  parseGuideHash,
  type Guide,
} from "./guides";

const ROUTES = new Set(NAV_ITEMS.map((item) => item.href));
// Highest planned phase in docs/architecture/implementation-plan.md.
const LAST_PHASE = 12;

describe("guide content", () => {
  it("defines every guide id once, in list order", () => {
    expect(GUIDES.map((guide) => guide.id)).toEqual([...GUIDE_IDS]);
  });

  it("gives every guide at least three uniquely titled steps", () => {
    for (const guide of GUIDES) {
      expect(guide.steps.length, guide.id).toBeGreaterThanOrEqual(3);
      const titles = guide.steps.map((step) => step.title);
      expect(new Set(titles).size, guide.id).toBe(titles.length);
    }
  });

  it("only links to real routes and real Settings/Guide sections", () => {
    for (const guide of GUIDES) {
      for (const step of guide.steps) {
        if (!step.link) continue;
        const [path, hash] = step.link.href.split("#");
        expect(ROUTES.has(path), `${guide.id}: ${step.link.href}`).toBe(true);
        if (hash !== undefined) {
          const valid = path === "/settings" ? parseSettingsHash(`#${hash}`) : path === "/guide" ? parseGuideHash(`#${hash}`) : null;
          expect(valid, `${guide.id}: ${step.link.href}`).not.toBeNull();
        }
      }
    }
  });

  it("marks unbuilt steps with a plausible future phase", () => {
    for (const guide of GUIDES) {
      for (const step of guide.steps) {
        if (step.availableInPhase === undefined) continue;
        expect(step.availableInPhase, `${guide.id}: ${step.title}`).toBeGreaterThanOrEqual(2);
        expect(step.availableInPhase, `${guide.id}: ${step.title}`).toBeLessThanOrEqual(LAST_PHASE);
      }
    }
  });

  it("describes the real workspace shortcut range", () => {
    const shortcutStep = getGuide("shortcuts").steps[0];
    expect(shortcutStep.body).toContain(`1 to ${NAV_ITEMS.length}`);
    for (const item of NAV_ITEMS) expect(shortcutStep.body).toContain(item.label);
  });

  it("never promises history or saved recordings", () => {
    const text = GUIDES.flatMap((guide) => guide.steps.map((step) => `${step.title} ${step.body} ${step.tip ?? ""}`)).join(" ");
    expect(text).not.toMatch(/\b(recent(ly)? (identified|presented)|saved transcripts?|view history|export history)\b/i);
  });
});

describe("guide availability", () => {
  const guide = (phases: (number | undefined)[]): Guide => ({
    ...getGuide("getting-started"),
    steps: phases.map((availableInPhase, i) => ({ title: `s${i}`, body: "", availableInPhase })),
  });

  it("is available when every step is", () => {
    expect(guideAvailability(guide([undefined, undefined]))).toEqual({ status: "available" });
    expect(availabilityLabel({ status: "available" })).toBe("Available now");
  });

  it("is partial with the earliest upcoming phase", () => {
    const availability = guideAvailability(guide([undefined, 5, 3]));
    expect(availability).toEqual({ status: "partial", nextPhase: 3 });
    expect(availabilityLabel(availability)).toBe("Partly available · more in Phase 3");
  });

  it("is planned when no step is available yet", () => {
    const availability = guideAvailability(guide([3, 2, 6]));
    expect(availability).toEqual({ status: "planned", phase: 2 });
    expect(availabilityLabel(availability)).toBe("Coming in Phase 2");
  });

  it("reflects the current build", () => {
    expect(guideAvailability(getGuide("getting-started")).status).toBe("available");
    expect(guideAvailability(getGuide("live-workspace")).status).toBe("available");
    expect(guideAvailability(getGuide("obs-overlay")).status).toBe("available");
    expect(guideAvailability(getGuide("bible")).status).toBe("available");
    expect(guideAvailability(getGuide("music")).status).toBe("available");
  });
});

describe("guide navigation helpers", () => {
  it("parses hashes and finds the next guide", () => {
    expect(parseGuideHash("#OBS-Overlay")).toBe("obs-overlay");
    expect(parseGuideHash("#nope")).toBeNull();
    expect(nextGuide("getting-started")?.id).toBe("live-workspace");
    expect(nextGuide(GUIDE_IDS[GUIDE_IDS.length - 1])).toBeUndefined();
  });
});
