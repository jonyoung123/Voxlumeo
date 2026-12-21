import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ResizeHandle } from "./ResizeHandle";

function setup(direction: 1 | -1 = 1) {
  const props = { onResize: vi.fn(), onCommit: vi.fn(), onReset: vi.fn() };
  render(<ResizeHandle label="Resize Live input" value={20} min={15} max={36} direction={direction} {...props} />);
  return { handle: screen.getByRole("separator", { name: "Resize Live input" }), ...props };
}

describe("ResizeHandle", () => {
  it("is a focusable separator that reports its width", () => {
    const { handle } = setup();
    expect(handle).toHaveAttribute("aria-orientation", "vertical");
    expect(handle).toHaveAttribute("aria-valuenow", "20");
    expect(handle).toHaveAttribute("tabindex", "0");
  });

  it("resizes with the arrow keys (Shift for bigger steps) and saves each step", () => {
    const { handle, onResize, onCommit } = setup();
    fireEvent.keyDown(handle, { key: "ArrowRight" });
    expect(onResize).toHaveBeenLastCalledWith(21);
    fireEvent.keyDown(handle, { key: "ArrowLeft", shiftKey: true });
    expect(onResize).toHaveBeenLastCalledWith(16);
    fireEvent.keyDown(handle, { key: "End" });
    expect(onResize).toHaveBeenLastCalledWith(36);
    expect(onCommit).toHaveBeenCalledTimes(3);
  });

  it("a handle on a column's left edge widens it when moved left", () => {
    const { handle, onResize } = setup(-1);
    fireEvent.keyDown(handle, { key: "ArrowLeft" });
    expect(onResize).toHaveBeenLastCalledWith(21);
  });

  it("drags by pointer, saves on release, and resets on double-click", () => {
    const { handle, onResize, onCommit, onReset } = setup();
    handle.setPointerCapture = vi.fn();
    handle.hasPointerCapture = vi.fn(() => true);
    handle.releasePointerCapture = vi.fn();
    fireEvent.pointerDown(handle, { button: 0, clientX: 100, pointerId: 1 });
    fireEvent.pointerMove(handle, { clientX: 132, pointerId: 1 });
    expect(onResize).toHaveBeenLastCalledWith(22); // 32 px = 2 rem at 16 px
    expect(onCommit).not.toHaveBeenCalled();
    fireEvent.pointerUp(handle, { clientX: 132, pointerId: 1 });
    expect(onCommit).toHaveBeenCalledOnce();
    fireEvent.doubleClick(handle);
    expect(onReset).toHaveBeenCalledOnce();
  });
});
