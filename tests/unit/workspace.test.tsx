import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ThemeProvider } from "next-themes";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { recognitionFocusStore } from "@/features/recognition/viewmodels/useRecognitionFocus";
import { AUTO_FOCUS } from "@/features/recognition/models/contentType";
import { preferencesStore, usePreferencesSync } from "@/features/settings/viewmodels/preferencesStore";
import { PREFERENCES_STORAGE_KEY } from "@/features/settings/models/preferences";

const push = vi.fn();
let pathname = "/";
vi.mock("next/navigation", () => ({
  useRouter: () => ({ push, replace: vi.fn(), prefetch: vi.fn(), back: vi.fn() }),
  usePathname: () => pathname,
}));

const { AppShell } = await import("@/features/shell/views/AppShell");
const { LiveWorkspaceView } = await import("@/features/live-workspace/views/LiveWorkspaceView");
const { SettingsView } = await import("@/features/settings/views/SettingsView");
const { GuideView } = await import("@/features/guide/views/GuideView");

function Sync() {
  usePreferencesSync();
  return null;
}

function renderApp(ui: ReactNode) {
  return render(
    <ThemeProvider attribute="class" storageKey="voxlumeo.theme" defaultTheme="system" enableSystem>
      <Sync />
      <AppShell>{ui}</AppShell>
    </ThemeProvider>,
  );
}

beforeEach(() => {
  push.mockReset();
  pathname = "/";
  recognitionFocusStore.setState(AUTO_FOCUS);
  preferencesStore.setState({ hydrated: false, preferences: preferencesStore.getState().preferences });
  window.history.replaceState(null, "", "/");
});

describe("AppShell", () => {
  it("marks the current workspace and exposes persistent status", () => {
    pathname = "/bible";
    renderApp(<p>content</p>);
    const current = screen.getAllByRole("link", { current: "page" });
    expect(current.length).toBeGreaterThan(0);
    current.forEach((link) => expect(link).toHaveAccessibleName(/Bible/));
    const status = screen.getByRole("list", { name: "Session status" });
    expect(within(status).getByText(/microphone is off/i)).toBeInTheDocument();
    expect(within(status).getByText(/audience output is blank/i)).toBeInTheDocument();
  });

  it("navigates with Alt+number but not while typing", () => {
    renderApp(<input aria-label="Search" />);
    fireEvent.keyDown(document.body, { code: "Digit3", altKey: true });
    expect(push).toHaveBeenCalledWith("/bible");
    push.mockReset();
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Search" }), { code: "Digit3", altKey: true });
    expect(push).not.toHaveBeenCalled();
  });
});

describe("Guide navigation", () => {
  it("keeps the Guide out of the compact tab bar but reachable from the header", () => {
    renderApp(<p>content</p>);
    const navs = screen.getAllByRole("navigation", { name: "Workspaces" });
    const bottom = navs[navs.length - 1];
    expect(within(bottom).queryByRole("link", { name: "Guide" })).not.toBeInTheDocument();
    expect(within(navs[0]).getByRole("link", { name: "Guide" })).toBeInTheDocument();
    expect(screen.getByRole("banner")).toContainElement(screen.getAllByRole("link", { name: "Guide" }).find((l) => !navs[0].contains(l))!);
  });

  it("opens the Guide with Alt+7", () => {
    renderApp(<p>content</p>);
    fireEvent.keyDown(document.body, { code: "Digit7", altKey: true });
    expect(push).toHaveBeenCalledWith("/guide");
  });
});

describe("Live Workspace", () => {
  it("renders the three regions with honest, non-simulated states", () => {
    renderApp(<LiveWorkspaceView />);
    expect(screen.getByRole("heading", { level: 1, name: "Live Workspace" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Live input" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Suggestions" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Preview & program" })).toBeInTheDocument();

    expect(screen.getByRole("button", { name: "Start listening" })).toBeDisabled();
    expect(screen.getByText(/isn't available in this build yet/i)).toBeInTheDocument();
    expect(screen.getByRole("meter", { name: "Input level" })).toHaveAttribute("aria-valuenow", "0");
    // Nothing can reach the audience without content in preview.
    expect(screen.getByRole("button", { name: "Go live" })).toBeDisabled();
    expect(screen.getByText("The audience sees nothing.")).toBeInTheDocument();
  });

  it("keeps the recognition focus in a global store that survives remounts", async () => {
    const user = userEvent.setup();
    const { unmount } = renderApp(<LiveWorkspaceView />);
    await user.click(screen.getByRole("button", { name: "Music" }));
    expect(screen.getByRole("button", { name: "Music" })).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByRole("button", { name: "Auto" })).toHaveAttribute("aria-pressed", "false");
    unmount();

    renderApp(<LiveWorkspaceView />);
    expect(screen.getByRole("button", { name: "Music" })).toHaveAttribute("aria-pressed", "false");
    await user.click(screen.getByRole("button", { name: "Auto" }));
    expect(screen.getByRole("button", { name: "Music" })).toHaveAttribute("aria-pressed", "true");
  });

  it("uses accessible tabs for regions in the compact layout", async () => {
    localStorage.setItem(
      PREFERENCES_STORAGE_KEY,
      JSON.stringify({ version: 1, appearance: { layout: "mobile" }, onboarding: { welcomeDismissed: true } }),
    );
    const user = userEvent.setup();
    renderApp(<LiveWorkspaceView />);
    await vi.waitFor(() => expect(document.documentElement.dataset.layout).toBe("mobile"));
    const tablist = screen.getByRole("tablist", { name: "Workspace regions" });
    const inputTab = within(tablist).getByRole("tab", { name: "Input" });
    expect(inputTab).toHaveAttribute("aria-selected", "true");
    inputTab.focus();
    await user.keyboard("{ArrowRight}");
    const suggestionsTab = within(tablist).getByRole("tab", { name: "Suggestions" });
    expect(suggestionsTab).toHaveAttribute("aria-selected", "true");
    expect(suggestionsTab).toHaveFocus();
    expect(screen.getByRole("tabpanel", { name: "Suggestions" })).toBeInTheDocument();
  });

  it("shows the welcome card until dismissed, then remembers it", async () => {
    const user = userEvent.setup();
    const { unmount } = renderApp(<LiveWorkspaceView />);
    const dismiss = await screen.findByRole("button", { name: "Dismiss welcome" });
    await user.click(dismiss);
    expect(screen.queryByRole("button", { name: "Dismiss welcome" })).not.toBeInTheDocument();
    expect(JSON.parse(localStorage.getItem(PREFERENCES_STORAGE_KEY)!).onboarding.welcomeDismissed).toBe(true);
    unmount();
    renderApp(<LiveWorkspaceView />);
    await act(async () => {});
    expect(screen.queryByRole("button", { name: "Dismiss welcome" })).not.toBeInTheDocument();
  });
});

describe("Settings", () => {
  it("persists layout and text size and applies them to the document", async () => {
    const user = userEvent.setup();
    pathname = "/settings";
    renderApp(<SettingsView />);
    const layout = screen.getByRole("radiogroup", { name: "Layout" });
    await vi.waitFor(() => expect(within(layout).getByRole("radio", { name: /Compact/ })).toBeEnabled());
    await user.click(within(layout).getByRole("radio", { name: /Compact/ }));
    expect(document.documentElement.dataset.layout).toBe("mobile");

    await user.click(within(screen.getByRole("radiogroup", { name: "Text size" })).getByRole("radio", { name: "Larger" }));
    expect(document.documentElement.dataset.textScale).toBe("larger");

    const stored = JSON.parse(localStorage.getItem(PREFERENCES_STORAGE_KEY)!);
    expect(stored.appearance).toMatchObject({ layout: "mobile", textScale: "larger" });
  });

  it("switches theme via next-themes and stores it locally", async () => {
    const user = userEvent.setup();
    renderApp(<SettingsView />);
    const theme = screen.getByRole("radiogroup", { name: "Theme" });
    await vi.waitFor(() => expect(within(theme).getByRole("radio", { name: "Dark" })).toBeEnabled());
    await user.click(within(theme).getByRole("radio", { name: "Dark" }));
    expect(document.documentElement).toHaveClass("dark");
    expect(localStorage.getItem("voxlumeo.theme")).toBe("dark");
  });

  it("reports the browser preview runtime honestly", async () => {
    window.history.replaceState(null, "", "/settings#about");
    renderApp(<SettingsView />);
    expect(await screen.findByRole("heading", { level: 2, name: "About" })).toBeInTheDocument();
    expect(await screen.findByText(/Browser preview \(native features unavailable\)/)).toBeInTheDocument();
  });

  it("switches categories from the list, updates the hash and moves focus to the panel", async () => {
    const user = userEvent.setup();
    pathname = "/settings";
    renderApp(<SettingsView />);
    const list = screen.getByRole("navigation", { name: "Settings categories" });
    // No explicit choice yet: Appearance is the default panel.
    expect(screen.getByRole("heading", { level: 2, name: "Appearance" })).toBeInTheDocument();

    await user.click(within(list).getByRole("link", { name: /Privacy/ }));
    expect(window.location.hash).toBe("#privacy");
    const heading = screen.getByRole("heading", { level: 2, name: "Privacy" });
    expect(heading).toHaveFocus();
    expect(within(list).getByRole("link", { name: /Privacy/ })).toHaveAttribute("aria-current", "true");
    expect(screen.queryByRole("heading", { level: 2, name: "Appearance" })).not.toBeInTheDocument();

    // Compact back button returns to the list and restores focus to the item.
    await user.click(screen.getByRole("link", { name: "All settings" }));
    expect(window.location.hash).toBe("");
    expect(within(list).getByRole("link", { name: /Privacy/ })).toHaveFocus();
  });

  it("follows browser back/forward between categories", async () => {
    window.history.replaceState(null, "", "/settings#shortcuts");
    renderApp(<SettingsView />);
    expect(screen.getByRole("heading", { level: 2, name: "Keyboard shortcuts" })).toBeInTheDocument();
    act(() => {
      window.history.replaceState(null, "", "/settings#content");
      window.dispatchEvent(new PopStateEvent("popstate"));
    });
    expect(screen.getByRole("heading", { level: 2, name: "Content & storage" })).toBeInTheDocument();
  });

  it("shows planned sections as disabled previews that do nothing", () => {
    for (const id of ["audio", "recognition", "presentation"]) {
      window.history.replaceState(null, "", `/settings#${id}`);
      const { unmount } = renderApp(<SettingsView />);
      const panel = screen.getByRole("region", { name: /Audio input|Recognition|Presentation/ });
      expect(within(panel).getByText(/Coming in Phase \d/)).toBeInTheDocument();
      within(panel).queryAllByRole("combobox").forEach((el) => expect(el).toBeDisabled());
      within(panel).queryAllByRole("switch").forEach((el) => expect(el).toBeDisabled());
      within(panel).queryAllByRole("slider").forEach((el) => expect(el).toBeDisabled());
      within(panel)
        .queryAllByRole("button")
        .forEach((el) => expect(el).toBeDisabled());
      unmount();
    }
  });

  it("resets display preferences after confirmation", async () => {
    localStorage.setItem(
      PREFERENCES_STORAGE_KEY,
      JSON.stringify({ version: 1, appearance: { layout: "mobile", textScale: "larger" }, onboarding: { welcomeDismissed: true } }),
    );
    window.history.replaceState(null, "", "/settings#content");
    const user = userEvent.setup();
    renderApp(<SettingsView />);
    await vi.waitFor(() => expect(document.documentElement.dataset.textScale).toBe("larger"));
    await vi.waitFor(() => expect(screen.getByRole("button", { name: "Reset…" })).toBeEnabled());
    await user.click(screen.getByRole("button", { name: "Reset…" }));
    await user.click(screen.getByRole("button", { name: "Reset now" }));
    expect(document.documentElement.dataset.textScale).toBe("default");
    expect(document.documentElement.dataset.layout).toBe("auto");
    const stored = JSON.parse(localStorage.getItem(PREFERENCES_STORAGE_KEY)!);
    expect(stored.appearance).toMatchObject({ layout: "auto", textScale: "default", motion: "system" });
    // Onboarding state is not part of the display reset.
    expect(stored.onboarding.welcomeDismissed).toBe(true);
    expect(screen.getByRole("status")).toHaveTextContent("Display preferences were reset.");
  });

  it("has no history settings in any category", () => {
    for (const id of ["appearance", "audio", "recognition", "presentation", "content", "shortcuts", "privacy", "about"]) {
      window.history.replaceState(null, "", `/settings#${id}`);
      const { unmount } = renderApp(<SettingsView />);
      expect(screen.queryByRole("switch", { name: /history/i })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /history/i })).not.toBeInTheDocument();
      unmount();
    }
    window.history.replaceState(null, "", "/settings#privacy");
    renderApp(<SettingsView />);
    expect(screen.getByText(/keeps no history/i)).toBeInTheDocument();
  });
});

describe("Guide", () => {
  it("opens on Getting started with numbered, available steps", () => {
    pathname = "/guide";
    renderApp(<GuideView />);
    expect(screen.getByRole("heading", { level: 1, name: "Guide" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 2, name: "Getting started" })).toBeInTheDocument();
    expect(screen.getByText("Available now")).toBeInTheDocument();
    const steps = screen.getByRole("list", { name: /Getting started: \d+ steps/ });
    expect(within(steps).getAllByRole("listitem").length).toBeGreaterThanOrEqual(3);
    expect(within(steps).getByRole("heading", { level: 3, name: /^Step 1:\s*Find your way around$/ })).toBeInTheDocument();
    expect(within(steps).queryByText(/Coming in Phase/)).not.toBeInTheDocument();
  });

  it("marks unbuilt steps honestly and moves on with Continue", async () => {
    const user = userEvent.setup();
    pathname = "/guide";
    renderApp(<GuideView />);
    await user.click(within(screen.getByRole("navigation", { name: "Guides" })).getByRole("link", { name: /Add the overlay to OBS/ }));
    expect(window.location.hash).toBe("#obs-overlay");
    const heading = screen.getByRole("heading", { level: 2, name: "Add the overlay to OBS" });
    expect(heading).toHaveFocus();
    const steps = screen.getByRole("list", { name: /Add the overlay to OBS/ });
    // Every step of a planned guide is labelled as not in this build.
    expect(within(steps).getAllByText("Coming in Phase 3")).toHaveLength(within(steps).getAllByRole("listitem").length);
    expect(screen.getByText(/A look ahead/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(window.location.hash).toBe("#projector");
    expect(screen.getByRole("heading", { level: 2, name: "Use a projector or second screen" })).toBeInTheDocument();
  });

  it("deep-links to a guide from its hash", () => {
    window.history.replaceState(null, "", "/guide#live-workspace");
    renderApp(<GuideView />);
    expect(screen.getByRole("heading", { level: 2, name: "Run a live session" })).toBeInTheDocument();
    expect(screen.getByText(/Partly available/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Open Live Workspace" })).toHaveAttribute("href", "/");
  });
});
