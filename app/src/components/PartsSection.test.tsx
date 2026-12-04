import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Part, SchematicDetail, SchematicSummary } from "../api/vault";

const part = (id: string, name: string, over: Partial<Part> = {}): Part => ({
  id,
  name,
  sortOrder: 0,
  mcVersion: "1.21",
  mcDataVersion: 3953,
  size: [10, 20, 30],
  blockCount: 1234,
  regionCount: 1,
  originalFilename: `${name}.litematic`,
  ...over,
});

const detail = (parts: Part[]): SchematicDetail => ({
  id: "farm",
  name: "Gold Farm",
  author: "",
  mcVersion: "1.21",
  size: [10, 20, 30],
  blockCount: 1334,
  hasPreview: false,
  partCount: parts.length,
  createdAt: "2026-12-01T00:00:00Z",
  categoryId: null,
  categoryName: null,
  favorite: false,
  fieldValues: [],
  updatedAt: "2026-12-01T00:00:00Z",
  description: "",
  notes: "",
  sourceUrl: "",
  litematicVersion: 7,
  mcDataVersion: 3953,
  regionCount: 2,
  originalFilename: "gold.litematic",
  fileCreatedAt: null,
  fileModifiedAt: null,
  sha256: "x",
  materials: [],
  previewPngBase64: null,
  parts,
});

const summary = (id: string, name: string): SchematicSummary => ({
  id,
  name,
  author: "",
  mcVersion: "1.21",
  size: [1, 1, 1],
  blockCount: 1,
  hasPreview: false,
  partCount: 1,
  createdAt: "",
  categoryId: null,
  categoryName: null,
  favorite: false,
  fieldValues: [],
});

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(async () => "C:\\Farms\\nether.litematic") }));
vi.mock("../api/vault", () => ({
  addPart: vi.fn(async () => ({})),
  joinSchematics: vi.fn(async () => ({})),
  renamePart: vi.fn(async () => {}),
  removePart: vi.fn(async () => {}),
  splitPart: vi.fn(async () => "new-id"),
  querySchematics: vi.fn(async (f: { search: string }) => ({
    items: [summary("farm", "Gold Farm"), summary("other", "Gold Farm Nether"), summary("x", "Iron Farm")].filter((s) =>
      s.name.toLowerCase().includes(f.search.toLowerCase()),
    ),
    droppedConditions: [],
  })),
}));

import * as api from "../api/vault";
import * as dialog from "@tauri-apps/plugin-dialog";
import { PartsSection } from "./PartsSection";

function renderIt(parts: Part[]) {
  const onChanged = vi.fn(async () => {});
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <PartsSection detail={detail(parts)} onChanged={onChanged} />
    </QueryClientProvider>,
  );
  return onChanged;
}

const two = () => [part("p1", "Overworld"), part("p2", "Nether", { size: [40, 12, 60], blockCount: 100, mcVersion: "26.2" })];

describe("PartsSection", () => {
  beforeEach(() => vi.clearAllMocks());

  it("shows one row per part", () => {
    renderIt(two());
    const rows = screen.getAllByRole("listitem");
    expect(rows).toHaveLength(2);
    expect(within(rows[0]).getByRole("textbox", { name: "Name of part 1" })).toHaveValue("Overworld");
    expect(within(rows[1]).getByText("40 × 12 × 60")).toBeInTheDocument();
    expect(within(rows[1]).getByText("100 blocks")).toBeInTheDocument();
    // The version only shows where it differs from the first part's.
    expect(within(rows[1]).getByText("26.2")).toBeInTheDocument();
    expect(within(rows[0]).queryByText("1.21")).toBeNull();
    expect(screen.getByRole("heading", { name: /Parts/ })).toHaveTextContent("2 parts");
  });

  it("rename calls renamePart", async () => {
    const user = userEvent.setup();
    const onChanged = renderIt(two());
    const box = screen.getByRole("textbox", { name: "Name of part 2" });
    await user.clear(box);
    await user.type(box, "Nether roof{Enter}");
    expect(api.renamePart).toHaveBeenCalledWith("p2", "Nether roof");
    expect(onChanged).toHaveBeenCalled();
  });

  it("remove asks first and is hidden for one part", async () => {
    const user = userEvent.setup();
    const onChanged = renderIt(two());
    await user.click(screen.getByRole("button", { name: "Remove Nether" }));
    expect(api.removePart).not.toHaveBeenCalled();
    const confirm = screen.getByRole("alertdialog");
    expect(confirm).toHaveTextContent("Remove “Nether” from this farm?");
    await user.click(within(confirm).getByRole("button", { name: "Remove part" }));
    expect(api.removePart).toHaveBeenCalledWith("p2");
    expect(onChanged).toHaveBeenCalled();
  });

  it("one part has no remove or split", () => {
    renderIt([part("p1", "Gold Farm")]);
    expect(screen.queryByRole("button", { name: /Remove|Split/ })).toBeNull();
    expect(screen.getByRole("heading", { name: /Parts/ })).toHaveTextContent("1 part");
  });

  it("split calls splitPart", async () => {
    const user = userEvent.setup();
    const onChanged = renderIt(two());
    await user.click(screen.getByRole("button", { name: "Split Nether into its own schematic" }));
    expect(api.splitPart).toHaveBeenCalledWith("p2");
    expect(onChanged).toHaveBeenCalled();
  });

  it("add part opens the file dialog and calls addPart", async () => {
    const user = userEvent.setup();
    const onChanged = renderIt(two());
    await user.click(screen.getByRole("button", { name: "Add part from file…" }));
    expect(vi.mocked(dialog.open).mock.calls[0][0]).toMatchObject({
      filters: [{ name: "Litematica schematic", extensions: ["litematic"] }],
    });
    expect(api.addPart).toHaveBeenCalledWith("farm", "C:\\Farms\\nether.litematic");
    expect(onChanged).toHaveBeenCalled();
  });

  it("shows why a part couldn't be added", async () => {
    vi.mocked(api.addPart).mockRejectedValueOnce("That file is already in your library as Iron Farm. Use Join instead.");
    const user = userEvent.setup();
    renderIt(two());
    await user.click(screen.getByRole("button", { name: "Add part from file…" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Use Join instead.");
  });

  it("join searches, confirms and calls joinSchematics", async () => {
    const user = userEvent.setup();
    const onChanged = renderIt(two());
    await user.click(screen.getByRole("button", { name: "Join with another schematic…" }));
    await user.type(screen.getByRole("searchbox", { name: "Find a schematic to join" }), "gold");
    // The farm itself isn't offered.
    const pick = await screen.findByRole("button", { name: "Gold Farm Nether" });
    expect(screen.queryByRole("button", { name: "Gold Farm" })).toBeNull();
    await user.click(pick);
    expect(api.joinSchematics).not.toHaveBeenCalled();
    const confirm = screen.getByRole("alertdialog");
    expect(confirm).toHaveTextContent(
      "“Gold Farm Nether” becomes a part of “Gold Farm”. Its own name, category, tags, fields, notes and kept blocks are removed.",
    );
    await user.click(within(confirm).getByRole("button", { name: "Join" }));
    expect(api.joinSchematics).toHaveBeenCalledWith("farm", "other");
    expect(onChanged).toHaveBeenCalled();
    expect(screen.queryByRole("searchbox")).toBeNull();
  });
});
