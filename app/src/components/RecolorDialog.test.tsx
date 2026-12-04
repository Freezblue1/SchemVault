import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { RecolorPlan, Scheme } from "../api/vault";

const schemes: Scheme[] = [
  { key: "builtin:white", name: "White", builtin: true, lines: [] },
  { key: "builtin:gray", name: "Gray", builtin: true, lines: [] },
  { key: "u1", name: "My teal", builtin: false, lines: [] },
];

const grayPlan: RecolorPlan = {
  tableVersion: "1.21",
  tableNote: null,
  changes: [
    { source: "glass", count: 12, outcome: { kind: "replaced", target: "gray_stained_glass" }, warnings: [] },
    {
      source: "smooth_stone",
      count: 40,
      outcome: { kind: "replaced", target: "gray_concrete" },
      warnings: [{ kind: "changes", what: "blastResistance", from: "6", to: "1.8" }],
    },
    { source: "smooth_stone_slab", count: 8, outcome: { kind: "fallback", target: "deepslate_brick_slab" }, warnings: [] },
    { source: "stone_brick_wall", count: 0, outcome: { kind: "notPresent" }, warnings: [] },
  ],
  before: { "minecraft:glass": 12, "minecraft:smooth_stone": 40, "minecraft:observer": 3 },
  after: { "minecraft:gray_stained_glass": 12, "minecraft:gray_concrete": 40, "minecraft:observer": 3 },
};

let protectedBlocks: string[] = [];

vi.mock("../api/vault", () => ({
  listColorSchemes: vi.fn(async () => schemes),
  getProtectedBlocks: vi.fn(async () => protectedBlocks),
  setProtectedBlocks: vi.fn(async (_id: string, blocks: string[]) => {
    protectedBlocks = blocks;
  }),
  planRecolor: vi.fn(async () => grayPlan),
  saveRecolor: vi.fn(async () => grayPlan),
  saveRecolorParts: vi.fn(async () => ({
    plan: grayPlan,
    files: ["C:\\Out\\Gold - Overworld (Gray).litematic", "C:\\Out\\Gold - Nether (Gray).litematic"],
  })),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => "C:\\Out\\Iron farm (Gray).litematic"),
  open: vi.fn(async () => "C:\\Out"),
}));

import * as api from "../api/vault";
import * as dialog from "@tauri-apps/plugin-dialog";
import { RecolorDialog } from "./RecolorDialog";

function renderIt(onClose = vi.fn()) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <RecolorDialog schematicId="s1" schematicName="Iron farm: v2" onClose={onClose} />
    </QueryClientProvider>,
  );
  return onClose;
}

describe("RecolorDialog", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    protectedBlocks = [];
    localStorage.clear();
  });

  it("picks a color and shows the plan", async () => {
    const user = userEvent.setup();
    renderIt();
    expect(await screen.findByText("Pick a color to see what changes.")).toBeInTheDocument();
    await user.click(await screen.findByRole("button", { name: "Gray" }));
    expect(screen.getByRole("button", { name: "Gray" })).toHaveAttribute("aria-pressed", "true");
    expect(api.planRecolor).toHaveBeenCalledWith("s1", "builtin:gray");
    const blocks = await screen.findByRole("table", { name: "Blocks to change" });
    expect(within(blocks).getByText("Smooth stone")).toBeInTheDocument();
    expect(within(blocks).getByText("→ Gray concrete")).toBeInTheDocument();
    expect(within(blocks).getByText("→ Deepslate brick slab, the fallback for this version")).toBeInTheDocument();
    expect(within(blocks).queryByText("Stone brick wall")).not.toBeInTheDocument();
    const materials = screen.getByRole("table", { name: "Materials" });
    expect(within(materials).getByText("Gray concrete").closest("tr")).toHaveClass("changed");
    expect(within(materials).getByText("Observer").closest("tr")).not.toHaveClass("changed");
    expect(screen.getByRole("button", { name: "My teal" })).toBeInTheDocument();
  });

  it("keep for this farm protects and re-plans", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Gray" }));
    await user.click(await screen.findByRole("checkbox", { name: "Keep Smooth stone for this farm" }));
    expect(api.setProtectedBlocks).toHaveBeenCalledWith("s1", ["smooth_stone"]);
    await vi.waitFor(() => expect(vi.mocked(api.planRecolor).mock.calls.length).toBeGreaterThan(1));
  });

  it("shows warnings and table note", async () => {
    vi.mocked(api.planRecolor).mockResolvedValueOnce({ ...grayPlan, tableNote: "unknownVersion" });
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Gray" }));
    expect(await screen.findByText(/Smooth stone: blast resistance goes from 6 to 1.8/)).toBeInTheDocument();
    expect(screen.getByText(/doesn't record its Minecraft version/)).toBeInTheDocument();
    expect(screen.getByText(/keeps the old preview picture/)).toBeInTheDocument();
  });

  it("save uses the default name and reports the path", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Gray" }));
    await screen.findByRole("table", { name: "Blocks to change" });
    await user.click(screen.getByRole("button", { name: "Save…" }));
    expect(vi.mocked(dialog.save).mock.calls[0][0]).toMatchObject({ defaultPath: "Iron farm_ v2 (Gray).litematic" });
    expect(api.saveRecolor).toHaveBeenCalledWith("s1", "builtin:gray", "C:\\Out\\Iron farm (Gray).litematic");
    expect(await screen.findByText("Saved to C:\\Out\\Iron farm (Gray).litematic")).toBeInTheDocument();
    // The folder is remembered for next time.
    await user.click(screen.getByRole("button", { name: "Save…" }));
    expect(vi.mocked(dialog.save).mock.calls[1][0]).toMatchObject({ defaultPath: "C:\\Out\\Iron farm_ v2 (Gray).litematic" });
  });

  it("cancelled save does nothing", async () => {
    vi.mocked(dialog.save).mockResolvedValueOnce(null);
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Gray" }));
    await screen.findByRole("table", { name: "Blocks to change" });
    await user.click(screen.getByRole("button", { name: "Save…" }));
    expect(api.saveRecolor).not.toHaveBeenCalled();
    expect(screen.queryByText(/Saved to/)).not.toBeInTheDocument();
  });

  it("save is disabled until a color is picked", async () => {
    renderIt();
    expect(await screen.findByRole("button", { name: "Save…" })).toBeDisabled();
  });

  it("recolor saves parts into a folder", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <RecolorDialog schematicId="s1" schematicName="Gold" partCount={2} onClose={vi.fn()} />
      </QueryClientProvider>,
    );
    await user.click(await screen.findByRole("button", { name: "Gray" }));
    await screen.findByRole("table", { name: "Blocks to change" });
    await user.click(screen.getByRole("button", { name: "Save…" }));
    expect(vi.mocked(dialog.open).mock.calls[0][0]).toMatchObject({ directory: true });
    expect(dialog.save).not.toHaveBeenCalled();
    expect(api.saveRecolorParts).toHaveBeenCalledWith("s1", "builtin:gray", "C:\\Out");
    expect(await screen.findByText("Saved 2 files to C:\\Out")).toBeInTheDocument();
  });
});
