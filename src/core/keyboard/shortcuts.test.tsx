import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { formatChord, isEditableTarget, matchesChord, type ShortcutDefinition } from "./shortcuts";
import { useShortcuts } from "./useShortcuts";

const ALT_1: ShortcutDefinition = {
  id: "test",
  label: "Test",
  chord: { code: "Digit1", alt: true },
  affectsAudience: false,
};

function keyEvent(init: KeyboardEventInit) {
  return new KeyboardEvent("keydown", init);
}

describe("matchesChord", () => {
  it("matches physical keys even when Option changes the character", () => {
    expect(matchesChord(keyEvent({ code: "Digit1", key: "¡", altKey: true }), ALT_1.chord, true)).toBe(true);
  });
  it("requires exact modifiers", () => {
    expect(matchesChord(keyEvent({ code: "Digit1" }), ALT_1.chord, true)).toBe(false);
    expect(matchesChord(keyEvent({ code: "Digit1", altKey: true, shiftKey: true }), ALT_1.chord, true)).toBe(false);
    expect(matchesChord(keyEvent({ code: "Digit1", altKey: true, metaKey: true }), ALT_1.chord, true)).toBe(false);
  });
  it("maps mod to Cmd on macOS and Ctrl elsewhere", () => {
    const chord = { code: "KeyK", mod: true };
    expect(matchesChord(keyEvent({ code: "KeyK", metaKey: true }), chord, true)).toBe(true);
    expect(matchesChord(keyEvent({ code: "KeyK", ctrlKey: true }), chord, true)).toBe(false);
    expect(matchesChord(keyEvent({ code: "KeyK", ctrlKey: true }), chord, false)).toBe(true);
  });
});

describe("formatChord", () => {
  it("uses platform symbols", () => {
    expect(formatChord(ALT_1.chord, true)).toEqual(["⌥", "1"]);
    expect(formatChord(ALT_1.chord, false)).toEqual(["Alt", "1"]);
    expect(formatChord({ code: "ArrowRight" }, true)).toEqual(["→"]);
  });
});

describe("isEditableTarget", () => {
  it("detects typing contexts", () => {
    const text = document.createElement("input");
    const checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    const area = document.createElement("textarea");
    const editable = document.createElement("div");
    editable.setAttribute("contenteditable", "true");
    const child = document.createElement("span");
    editable.append(child);
    document.body.append(editable);
    expect(isEditableTarget(text)).toBe(true);
    expect(isEditableTarget(area)).toBe(true);
    expect(isEditableTarget(child)).toBe(true);
    expect(isEditableTarget(checkbox)).toBe(false);
    expect(isEditableTarget(document.createElement("button"))).toBe(false);
    expect(isEditableTarget(null)).toBe(false);
    editable.remove();
  });
});

function Harness({ run }: { run: () => void }) {
  useShortcuts([{ definition: ALT_1, run }]);
  return <input aria-label="Search" />;
}

describe("useShortcuts", () => {
  it("runs on the chord but is suppressed while typing", () => {
    const run = vi.fn();
    render(<Harness run={run} />);
    fireEvent.keyDown(document.body, { code: "Digit1", altKey: true });
    expect(run).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Search" }), { code: "Digit1", altKey: true });
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("ignores key repeat", () => {
    const run = vi.fn();
    render(<Harness run={run} />);
    fireEvent.keyDown(document.body, { code: "Digit1", altKey: true, repeat: true });
    expect(run).not.toHaveBeenCalled();
  });
});
