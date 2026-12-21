import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

const providers = vi.hoisted(() => ({ get: vi.fn(), setConsent: vi.fn() }));
const online = vi.hoisted(() => ({ status: vi.fn(), saveKey: vi.fn(), removeKey: vi.fn(), versions: vi.fn(), chapter: vi.fn(), openPage: vi.fn() }));
vi.mock("@/features/music/services/providerService", () => ({ providerService: providers }));
vi.mock("../services/onlineBibleService", () => ({ onlineBibleService: online }));
vi.mock("@/core/tauri/runtime", () => ({ getRuntimeKind: () => "desktop" }));

const { OnlineBibleSettings } = await import("./OnlineBibleSettings");
const { resetProviders } = await import("@/features/music/viewmodels/useProviders");
const { resetOnlineBible } = await import("../viewmodels/useOnlineBible");

const consent = { lyricsOnline: false, musicFingerprint: false, autoIdentify: false, onlineBible: false };
const snapshot = (onlineBible: boolean) => ({ consent: { ...consent, onlineBible }, songrec: { installed: false, location: null } });

beforeEach(() => {
  Object.values(providers).forEach((f) => f.mockReset());
  Object.values(online).forEach((f) => f.mockReset());
  resetProviders();
  resetOnlineBible();
});

describe("Online Bible settings", () => {
  it("is off by default and asks for nothing until turned on", async () => {
    providers.get.mockResolvedValue(snapshot(false));
    providers.setConsent.mockResolvedValue(snapshot(true));
    online.status.mockResolvedValue({ enabled: false, keySaved: false, callsThisSession: 0 });
    const user = userEvent.setup();
    render(<OnlineBibleSettings />);
    const toggle = await screen.findByRole("switch", { name: /Show licensed versions from API.Bible/ });
    expect(screen.queryByLabelText("Your API.Bible key")).not.toBeInTheDocument();
    expect(online.versions).not.toHaveBeenCalled();
    await user.click(toggle);
    expect(providers.setConsent).toHaveBeenCalledWith({ ...consent, onlineBible: true });
    expect(await screen.findByLabelText("Your API.Bible key")).toBeInTheDocument();
  });

  it("saves a key, then lists the versions it can use", async () => {
    providers.get.mockResolvedValue(snapshot(true));
    online.status.mockResolvedValue({ enabled: true, keySaved: false, callsThisSession: 0 });
    online.saveKey.mockResolvedValue({ enabled: true, keySaved: true, callsThisSession: 1 });
    online.versions.mockResolvedValue([{ editionId: "ab-1", abbreviation: "NLT", name: "New Living Translation", description: "", language: "English" }]);
    const user = userEvent.setup();
    render(<OnlineBibleSettings />);
    await user.type(await screen.findByLabelText("Your API.Bible key"), "my-key");
    await user.click(screen.getByRole("button", { name: "Save key" }));
    expect(online.saveKey).toHaveBeenCalledWith("my-key");
    expect(await screen.findByText(/NLT\. Pick one/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Remove key" })).toBeInTheDocument();
  });
});
