import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { ChoiceCards } from "./ChoiceCards";

const OPTIONS = [
  { value: "a", label: "Alpha", preview: <span>preview a</span> },
  { value: "b", label: "Beta", preview: <span>preview b</span> },
  { value: "c", label: "Gamma", preview: <span>preview c</span> },
] as const;

function Harness() {
  const [value, setValue] = useState<"a" | "b" | "c">("b");
  return <ChoiceCards label="Pick" options={OPTIONS} value={value} onChange={setValue} />;
}

describe("ChoiceCards", () => {
  it("is a labelled radio group named by option labels, not previews", () => {
    render(<Harness />);
    const group = screen.getByRole("radiogroup", { name: "Pick" });
    expect(group).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Beta" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("radio", { name: "Alpha" })).toHaveAttribute("tabindex", "-1");
  });

  it("supports roving focus with arrows, Home and End", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    screen.getByRole("radio", { name: "Beta" }).focus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "Gamma" })).toHaveFocus();
    expect(screen.getByRole("radio", { name: "Gamma" })).toHaveAttribute("aria-checked", "true");
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "Alpha" })).toHaveFocus();
    await user.keyboard("{End}");
    expect(screen.getByRole("radio", { name: "Gamma" })).toHaveAttribute("aria-checked", "true");
    await user.keyboard("{Home}");
    expect(screen.getByRole("radio", { name: "Alpha" })).toHaveAttribute("aria-checked", "true");
  });
});
