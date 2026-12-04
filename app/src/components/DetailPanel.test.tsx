import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Field, SchematicDetail } from "../api/vault";

const detail: SchematicDetail = {
  id: "s1",
  name: "Iron farm",
  author: "someone",
  mcVersion: "1.21",
  size: [10, 20, 30],
  blockCount: 100,
  hasPreview: false, partCount: 1,
  createdAt: "2026-11-28T00:00:00.000Z",
  categoryId: "farm",
  categoryName: "Farm",
  favorite: true,
  updatedAt: "2026-11-28T00:00:00.000Z",
  description: "",
  notes: "",
  sourceUrl: "",
  litematicVersion: 7,
  mcDataVersion: 3953,
  regionCount: 1,
  originalFilename: "iron.litematic",
  fileCreatedAt: null,
  fileModifiedAt: null,
  sha256: "x",
  materials: [{ itemId: "minecraft:hopper", count: 4 }],
  previewPngBase64: null,
  parts: [{ id: "p1", name: "Iron Farm", sortOrder: 0, mcVersion: "1.21", mcDataVersion: 3953, size: [10, 20, 30], blockCount: 100, regionCount: 1, originalFilename: "iron.litematic" }],
  fieldValues: [
    { fieldId: "biome", value: { kind: "tags", value: ["p"] } },
    { fieldId: "out", value: { kind: "items_with_rates", value: [{ itemId: "minecraft:iron_ingot", rate: 12000 }] } },
    { fieldId: "ver", value: { kind: "version_range", value: { from: "1.20", to: null } } },
  ],
};

const fields: Field[] = [
  { id: "biome", categoryId: "farm", name: "Biome", kind: "tags", sortOrder: 1, config: {}, options: [{ id: "p", label: "plains", color: "#5b8c3a", iconItem: null, sortOrder: 1 }] },
  { id: "out", categoryId: "farm", name: "Output items", kind: "items_with_rates", sortOrder: 2, config: {}, options: [] },
  { id: "ver", categoryId: "farm", name: "Supported versions", kind: "version_range", sortOrder: 3, config: {}, options: [] },
];

vi.mock("../api/vault", () => ({
  getSchematic: vi.fn(async () => detail),
  listFields: vi.fn(async () => fields),
  listAllFields: vi.fn(async () => fields),
  listCategories: vi.fn(async () => []),
  listVersionChoices: vi.fn(async () => []),
  searchItems: vi.fn(async () => []),
  deleteSchematic: vi.fn(async () => {}),
  setFavorite: vi.fn(async () => {}),
  updateSchematic: vi.fn(async () => {}),
  setFieldValue: vi.fn(async () => {}),
  addOption: vi.fn(),
  listColorSchemes: vi.fn(async () => [{ key: "builtin:gray", name: "Gray", builtin: true, lines: [] }]),
  getProtectedBlocks: vi.fn(async () => []),
  setProtectedBlocks: vi.fn(async () => {}),
  planRecolor: vi.fn(),
  saveRecolor: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ save: vi.fn() }));

import * as api from "../api/vault";
import { DetailPanel } from "./DetailPanel";

function renderIt(onClose = vi.fn(), startEditing = false) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <DetailPanel id="s1" onClose={onClose} startEditing={startEditing} />
    </QueryClientProvider>,
  );
  return onClose;
}

describe("DetailPanel", () => {
  beforeEach(() => vi.clearAllMocks());

  it("shows category and field values in readable form", async () => {
    renderIt();
    expect(await screen.findByText("plains")).toBeInTheDocument();
    expect(screen.getByText("Farm")).toBeInTheDocument();
    expect(screen.getByText(`Iron ingot — ${(12000).toLocaleString()}/h`)).toBeInTheDocument();
    expect(screen.getByText("1.20 and newer")).toBeInTheDocument();
  });

  it("materials show icons", async () => {
    renderIt();
    const row = (await screen.findByText("Hopper")).closest("tr")!;
    expect(row.querySelector("img")).toHaveAttribute("src", "icon://localhost/minecraft%3Ahopper");
  });

  it("item values and tag chips show icons", async () => {
    renderIt();
    const item = (await screen.findByText(`Iron ingot — ${(12000).toLocaleString()}/h`)).closest("li")!;
    expect(item.querySelector("img")).toHaveAttribute("src", "icon://localhost/minecraft%3Airon_ingot");
  });

  it("asks before deleting, then deletes and closes", async () => {
    const user = userEvent.setup();
    const onClose = renderIt();
    await user.click(await screen.findByRole("button", { name: "Delete" }));
    expect(api.deleteSchematic).not.toHaveBeenCalled();
    expect(screen.getByText("Delete “Iron farm” from your library?")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete schematic" }));
    expect(api.deleteSchematic).toHaveBeenCalledWith("s1");
    expect(onClose).toHaveBeenCalled();
  });

  it("startEditing opens the form", async () => {
    renderIt(vi.fn(), true);
    expect(await screen.findByRole("heading", { name: "Edit details" })).toBeInTheDocument();
    expect(await screen.findByLabelText("Name")).toHaveValue("Iron farm");
  });

  it("Recolor opens the dialog", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Recolor…" }));
    expect(await screen.findByRole("heading", { name: "Recolor “Iron farm”" })).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Gray" })).toBeInTheDocument();
  });

  it("Edit opens the form", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    expect(await screen.findByLabelText("Name")).toHaveValue("Iron farm");
  });
});
