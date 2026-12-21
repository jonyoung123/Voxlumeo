import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AudienceView } from "@/features/presentation/views/AudienceView";
import { BibleView } from "@/features/bible-reader/views/BibleView";
import { MusicView } from "@/features/music/views/MusicView";
import { PresentationView } from "@/features/presentation/views/PresentationView";
import { outputsStore, resetPresentationState } from "@/features/presentation/viewmodels/presentationStore";
import { readerStore } from "@/features/bible-reader/viewmodels/useBibleReader";

const FILES: Record<string, unknown> = {
  "/data/bibles/editions.json": {
    version: 1,
    editions: [
      { id: "web", name: "World English Bible", abbreviation: "WEB", language: "en", year: 2020, license: "PD", rightsNotice: "WEB is in the public domain.", source: "eBible.org", sourceUrl: "https://ebible.org", verseCount: 3 },
    ],
  },
  "/data/bibles/books.json": {
    version: 1,
    books: [
      { code: "GEN", name: "Genesis", testament: "ot", chapters: 1 },
      { code: "EXO", name: "Exodus", testament: "ot", chapters: 1 },
    ],
  },
  "/data/bibles/web/GEN.json": { c: [["In the beginning, God created the heavens and the earth.", "The earth was formless and empty.", "God said, “Let there be light.”"]] },
  "/data/bibles/web/EXO.json": { c: [["Now these are the names of the sons of Israel."]] },
  "/data/hymns/hymns.json": {
    version: 1,
    notice: "Check the wording against your hymnal.",
    songs: [
      {
        id: "amazing-grace",
        title: "Amazing Grace",
        authors: ["John Newton"],
        rights: "Public domain",
        sections: [{ id: "v1", label: "Verse 1", kind: "verse", lines: ["Amazing grace! How sweet the sound", "That saved a wretch like me!"] }],
      },
    ],
  },
};

beforeEach(() => {
  resetPresentationState();
  outputsStore.setState((s) => ({ ...s, runtime: "browser" }));
  readerStore.setState({ book: "GEN", chapter: 1, selection: null, focusVerse: null });
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => {
      const body = FILES[url];
      return body ? new Response(JSON.stringify(body), { status: 200 }) : new Response("", { status: 404 });
    }),
  );
});

afterEach(() => vi.unstubAllGlobals());

describe("Bible reader (browser preview, no microphone or model)", () => {
  it("reads offline, crosses book boundaries and shows the rights notice", async () => {
    const user = userEvent.setup();
    render(<BibleView />);
    expect(await screen.findByText(/In the beginning, God created/)).toBeInTheDocument();
    expect(screen.getByText("WEB is in the public domain.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Next chapter" }));
    expect(await screen.findByText(/names of the sons of Israel/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Next chapter" })).toBeDisabled();
  });

  it("selects a range and offers output actions that need the desktop app", async () => {
    const user = userEvent.setup();
    render(<BibleView />);
    await user.click(await screen.findByRole("button", { name: /In the beginning/ }));
    await user.keyboard("{Shift>}");
    await user.click(screen.getByRole("button", { name: /Let there be light/ }));
    await user.keyboard("{/Shift}");
    const bar = screen.getByRole("region", { name: "Selected passage" });
    expect(within(bar).getByText("Genesis 1:1–3")).toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: /Go live/ })).toBeDisabled();
    expect(within(bar).getByText(/needs the Voxlumeo desktop app/)).toBeInTheDocument();
  });

  it("says search needs the desktop app instead of faking results", async () => {
    const user = userEvent.setup();
    render(<BibleView />);
    await user.type(screen.getByRole("searchbox", { name: "Search Scripture" }), "John 3 16");
    await user.click(screen.getByRole("button", { name: "Search" }));
    expect(screen.getByText("Search needs the desktop app")).toBeInTheDocument();
  });
});

describe("Music (browser preview)", () => {
  it("lists bundled hymns and opens one with its notice", async () => {
    const user = userEvent.setup();
    render(<MusicView />);
    await user.click(await screen.findByRole("button", { name: /Amazing Grace/ }));
    expect(await screen.findByText("That saved a wretch like me!")).toBeInTheDocument();
    expect(screen.getByText("Check the wording against your hymnal.")).toBeInTheDocument();
    // Adding lyrics needs the desktop app: paste and file import are disabled.
    expect(screen.getByRole("button", { name: "Add song" })).toBeDisabled();
    await user.click(screen.getByRole("radio", { name: "File" }));
    expect(screen.getByRole("button", { name: "Import" })).toBeDisabled();
  });
});

describe("Presentation and audience isolation", () => {
  it("explains that outputs need the desktop app", () => {
    render(<PresentationView />);
    expect(screen.getByText("Browser preview")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start overlay" })).toBeDisabled();
    expect(screen.getByRole("button", { name: /Open projector/ })).toBeDisabled();
  });

  it("renders the audience window blank with no operator text", () => {
    const { container } = render(<AudienceView />);
    expect(container.textContent).toBe("");
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });
});
