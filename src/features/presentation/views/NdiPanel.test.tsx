import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

const ndi = vi.hoisted(() => ({ status: vi.fn(), start: vi.fn(), stop: vi.fn(), configure: vi.fn(), openPage: vi.fn() }));
vi.mock("../services/ndiService", () => ({ ndiService: ndi, NDI_EVENTS: { status: "ndi:status" } }));
vi.mock("@/core/tauri/runtime", () => ({ getRuntimeKind: () => "desktop" }));
vi.mock("@/core/tauri/events", () => ({ listenEvent: () => () => {} }));

const { NdiPanel } = await import("./NdiPanel");
const { resetNdi } = await import("../viewmodels/useNdiOutput");

const status = (over: Record<string, unknown> = {}) => ({
  runtimeFound: true,
  runtimeVersion: "NDI SDK 6.2",
  runtimeMessage: null,
  downloadUrl: "http://ndi.link/NDIRedistV6Apple",
  running: false,
  config: { enabled: false, sourceName: "Voxlumeo Program", resolution: "hd1080" },
  receivers: 0,
  message: null,
  networkName: null,
  addresses: ["192.168.0.20"],
  ...over,
});

beforeEach(() => {
  Object.values(ndi).forEach((f) => f.mockReset());
  ndi.openPage.mockResolvedValue(null);
  resetNdi();
});

describe("NDI panel", () => {
  it("explains a missing runtime and links to the official download", async () => {
    ndi.status.mockResolvedValue(status({ runtimeFound: false, runtimeVersion: null, runtimeMessage: "The NDI runtime is not installed." }));
    const user = userEvent.setup();
    render(<NdiPanel />);
    expect(await screen.findByText("NDI runtime not found")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start NDI output" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Get the NDI runtime" }));
    expect(ndi.openPage).toHaveBeenCalledWith("download");
    // Trademark notice and link to ndi.video wherever NDI is offered.
    expect(screen.getByText(/NDI® is a registered trademark of Vizrt NDI AB/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "ndi.video" }));
    expect(ndi.openPage).toHaveBeenCalledWith("home");
  });

  it("is off by default, starts on request and shows receivers", async () => {
    ndi.status.mockResolvedValue(status());
    ndi.start.mockResolvedValue(
      status({
        running: true,
        receivers: 1,
        networkName: "STUDIO-MAC.LOCAL (Voxlumeo Program)",
        config: { enabled: true, sourceName: "Voxlumeo Program", resolution: "hd1080" },
      }),
    );
    const user = userEvent.setup();
    render(<NdiPanel />);
    expect(await screen.findByText("Off")).toBeInTheDocument();
    expect(ndi.start).not.toHaveBeenCalled();
    await user.click(await screen.findByRole("button", { name: "Start NDI output" }));
    expect(ndi.start).toHaveBeenCalledOnce();
    expect(await screen.findByText("Sending · 1 receiver")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Stop NDI output" })).toBeInTheDocument();
    // What to look for on the other computer, ready to copy.
    const find = screen.getByRole("group", { name: "Find it on the other computer" });
    expect(find).toHaveTextContent("STUDIO-MAC.LOCAL (Voxlumeo Program)");
    expect(find).toHaveTextContent("192.168.0.20");
    expect(find).toHaveTextContent("Connected: a receiver is showing this source.");
    expect(screen.getByRole("button", { name: "Copy this computer's address" })).toBeInTheDocument();
  });

  it("explains what to check when the other computer can't see the source", async () => {
    ndi.status.mockResolvedValue(status());
    render(<NdiPanel />);
    expect(await screen.findByText("Not showing up on the other computer?")).toBeInTheDocument();
    expect(screen.getByText(/NDI Access Manager/)).toBeInTheDocument();
  });

  it("validates and saves the source name", async () => {
    ndi.status.mockResolvedValue(status());
    ndi.configure.mockResolvedValue(status({ config: { enabled: false, sourceName: "Main Hall", resolution: "hd1080" } }));
    const user = userEvent.setup();
    render(<NdiPanel />);
    const field = await screen.findByLabelText("Source name");
    await user.clear(field);
    await user.type(field, "Bad (name)");
    expect(screen.getByRole("button", { name: "Save name" })).toBeDisabled();
    await user.clear(field);
    await user.type(field, "Main Hall");
    await user.click(screen.getByRole("button", { name: "Save name" }));
    expect(ndi.configure).toHaveBeenCalledWith("Main Hall", "hd1080");
  });
});
