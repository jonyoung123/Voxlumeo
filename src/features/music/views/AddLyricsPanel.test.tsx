import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SongLibraryViewModel } from "../viewmodels/useSongLibrary";

const providers = vi.hoisted(() => ({ openLyricsPage: vi.fn() }));
vi.mock("../services/providerService", () => ({ providerService: providers }));
vi.mock("@/core/tauri/runtime", () => ({ getRuntimeKind: () => "desktop" }));

const { AddLyricsPanel, FindLyricsElsewhere } = await import("./AddLyricsPanel");
const { requestLyricsPaste } = await import("../viewmodels/lyricsPaste");

function fakeLibrary(submit = vi.fn().mockResolvedValue(true)) {
  return { desktop: true, importer: { status: { state: "idle" }, submit, reset: vi.fn() } } as unknown as SongLibraryViewModel;
}

beforeEach(() => {
  providers.openLyricsPage.mockReset();
  providers.openLyricsPage.mockResolvedValue(null);
});

describe("Add lyrics", () => {
  it("adds pasted lyrics as a plain-text import, only after rights are confirmed", async () => {
    const submit = vi.fn().mockResolvedValue(true);
    const user = userEvent.setup();
    render(<AddLyricsPanel library={fakeLibrary(submit)} />);
    await user.type(screen.getByLabelText("Title"), "Morning Light");
    await user.type(screen.getByLabelText(/^Lyrics/), "Verse 1{enter}Morning light is rising");
    const add = screen.getByRole("button", { name: "Add song" });
    expect(add).toBeDisabled();
    await user.click(screen.getByRole("checkbox"));
    await user.click(add);
    expect(submit).toHaveBeenCalledOnce();
    const request = submit.mock.calls[0][0];
    expect(request.file.name).toBe("pasted-lyrics.txt");
    expect(await request.file.text()).toBe("Verse 1\nMorning light is rising");
    expect(request).toMatchObject({ title: "Morning Light", author: "", rightsConfirmed: true });
    // The form clears after a successful add.
    expect(screen.getByLabelText("Title")).toHaveValue("");
  });

  it("opens a web search for the title and artist, and warns to check the words", async () => {
    const user = userEvent.setup();
    render(<AddLyricsPanel library={fakeLibrary()} />);
    const search = screen.getByRole("button", { name: "Search the web for these lyrics" });
    expect(search).toBeDisabled();
    await user.type(screen.getByLabelText("Title"), "Morning Light");
    await user.type(screen.getByLabelText(/Artist or writer/), "Anna Example");
    await user.click(search);
    expect(providers.openLyricsPage).toHaveBeenCalledWith({ kind: "webSearch", title: "Morning Light", artist: "Anna Example" });
    expect(await screen.findByText(/Check every line/)).toBeInTheDocument();
  });

  it("offers SongSelect files under File", async () => {
    const user = userEvent.setup();
    render(<AddLyricsPanel library={fakeLibrary()} />);
    await user.click(screen.getByRole("radio", { name: "File" }));
    expect(screen.getByText(/TXT, LRC or SongSelect \.usr/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Open SongSelect" }));
    expect(providers.openLyricsPage).toHaveBeenCalledWith({ kind: "songSelect" });
  });

  it("a not-found search can search the web and prefill the paste form", async () => {
    const user = userEvent.setup();
    render(
      <>
        <FindLyricsElsewhere title="Morning Light" artist="Anna Example" />
        <AddLyricsPanel library={fakeLibrary()} />
      </>,
    );
    await user.click(screen.getByRole("radio", { name: "File" }));
    await user.click(screen.getByRole("button", { name: "Search the web" }));
    expect(providers.openLyricsPage).toHaveBeenCalledWith({ kind: "webSearch", title: "Morning Light", artist: "Anna Example" });
    expect(screen.getByLabelText("Title")).toHaveValue("Morning Light");
    expect(screen.getByLabelText(/Artist or writer/)).toHaveValue("Anna Example");
    expect(screen.getByLabelText(/^Lyrics/)).toHaveFocus();
    act(() => requestLyricsPaste("Another Song"));
    expect(screen.getByLabelText("Title")).toHaveValue("Another Song");
  });
});
