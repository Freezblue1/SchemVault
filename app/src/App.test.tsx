import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Field, FilterDefinition, Sort } from "./api/vault";

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(async () => ["C:/drop"]) }));

const emptyBuiltins = { favorite: null, sizeX: { min: null, max: null }, sizeY: { min: null, max: null }, sizeZ: { min: null, max: null }, blockCount: { min: null, max: null }, madeIn: null };
const staleFilter: FilterDefinition = { category: "deleted-category", search: "", compatibleWith: null, builtins: emptyBuiltins, conditions: [] };

const querySchematics = vi.fn(async (_f: FilterDefinition, _s?: Sort, _include?: string[]) => ({
  items: [{ id: "a", name: "Iron Farm", author: "", mcVersion: "1.21", size: [1, 2, 3], blockCount: 1, hasPreview: false, partCount: 1, createdAt: "2026-11-28T00:00:00Z", categoryId: "farm", categoryName: "Farm", favorite: false, fieldValues: [] }],
  droppedConditions: [],
}));
const lastQuery = () => querySchematics.mock.calls[querySchematics.mock.calls.length - 1];

const allFields: Field[] = [
  { id: "biome", categoryId: "farm", name: "Biome", kind: "tags", sortOrder: 1, config: {}, options: [] },
  { id: "diff", categoryId: "farm", name: "Difficulty", kind: "number", sortOrder: 2, config: {}, options: [] },
];

vi.mock("./api/vault", () => ({
  querySchematics: (f: FilterDefinition, s: Sort, include: string[]) => querySchematics(f, s, include),
  listAllFields: vi.fn(async () => allFields),
  listCategories: vi.fn(async () => [{ id: "farm", name: "Farm", sortOrder: 1, schematicCount: 0 }]),
  listFields: vi.fn(async (c: string | null) => (c === "farm" ? allFields : [])),
  listVersionChoices: vi.fn(async () => []),
  listSavedFilters: vi.fn(async () => [{ id: "s1", name: "Old filter", definition: staleFilter, sortOrder: 1 }]),
  searchItems: vi.fn(async () => []),
  onImportProgress: vi.fn(async () => () => {}),
  importPaths: vi.fn(),
  getSchematic: vi.fn(async (id: string) => ({
    id, name: "New farm", author: "", mcVersion: "1.21", size: [1, 2, 3], blockCount: 1, hasPreview: false, partCount: 1,
    createdAt: "2026-11-28T00:00:00Z", categoryId: null, categoryName: null, favorite: false,
    updatedAt: "2026-11-28T00:00:00Z", description: "", notes: "", sourceUrl: "", litematicVersion: 7,
    mcDataVersion: 3953, regionCount: 1, originalFilename: "new.litematic", fileCreatedAt: null, fileModifiedAt: null,
    sha256: "x", materials: [], previewPngBase64: null, fieldValues: [],
  })),
  setFavorite: vi.fn(),
  saveFilter: vi.fn(),
  renameSavedFilter: vi.fn(),
  deleteSavedFilter: vi.fn(),
  listInstances: vi.fn(async () => ({ dir: "C:/cf/Instances", exists: true, bundledVersion: "1.0.0", instances: [] })),
  installMod: vi.fn(),
  openPath: vi.fn(),
  getSettings: vi.fn(async () => ({ instancesDir: null, defaultInstancesDir: "C:/cf/Instances", apiEnabled: true, apiRunning: true })),
  appInfo: vi.fn(async () => ({ version: "1.0.0", dataDir: "C:/data", backupsDir: "C:/data/backups" })),
  setInstancesDir: vi.fn(),
  setApiEnabled: vi.fn(),
  exportBackup: vi.fn(),
  inspectBackup: vi.fn(),
  restoreBackup: vi.fn(),
  cancelRestore: vi.fn(),
}));

import * as api from "./api/vault";
import App from "./App";

const imported = (ids: string[]) => ({ imported: ids.map((id) => ({ id, name: id })), duplicates: [], skipped: 0, failed: [] });

function renderApp() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>,
  );
}

describe("App", () => {
  beforeEach(() => {
    localStorage.clear();
    querySchematics.mockClear();
  });

  it("one imported file opens in the edit form", async () => {
    vi.mocked(api.importPaths).mockResolvedValueOnce(imported(["n1"]));
    const user = userEvent.setup();
    renderApp();
    await user.click(screen.getByRole("button", { name: "Import files" }));
    expect(await screen.findByRole("heading", { name: "Edit details" })).toBeInTheDocument();
    expect(api.getSchematic).toHaveBeenCalledWith("n1");
  });

  it("review filter restricts and clears on other change", async () => {
    vi.mocked(api.importPaths).mockResolvedValueOnce(imported(["n1", "n2"]));
    const user = userEvent.setup();
    renderApp();
    await user.click(screen.getByRole("button", { name: "Import files" }));
    await user.click(await screen.findByRole("button", { name: "Review the 2 new schematics" }));
    expect(await screen.findByText("Showing the 2 schematics you just imported")).toBeInTheDocument();
    await vi.waitFor(() => expect(lastQuery()[0].ids).toEqual(["n1", "n2"]));

    await user.type(screen.getByLabelText("Search the library"), "iron");
    await vi.waitFor(() => expect(lastQuery()[0].search).toBe("iron"));
    expect(lastQuery()[0].ids ?? null).toBeNull();
    expect(screen.queryByText("Showing the 2 schematics you just imported")).not.toBeInTheDocument();
  });

  it("Show all ends the review", async () => {
    vi.mocked(api.importPaths).mockResolvedValueOnce(imported(["n1", "n2"]));
    const user = userEvent.setup();
    renderApp();
    await user.click(screen.getByRole("button", { name: "Import files" }));
    await user.click(await screen.findByRole("button", { name: "Review the 2 new schematics" }));
    await user.click(await screen.findByRole("button", { name: "Show all" }));
    await vi.waitFor(() => expect(lastQuery()[0].ids ?? null).toBeNull());
    expect(screen.queryByText("Showing the 2 schematics you just imported")).not.toBeInTheDocument();
  });

  it("deleted field column disappears", async () => {
    localStorage.setItem("schematic-vault.columns.farm", JSON.stringify(["diff", "gone"]));
    const user = userEvent.setup();
    renderApp();
    await screen.findByRole("option", { name: "Farm" });
    await user.selectOptions(screen.getByLabelText("Category"), "Farm");
    expect(await screen.findByRole("columnheader", { name: /difficulty/i })).toBeInTheDocument();
    await vi.waitFor(() => expect(lastQuery()[2]).toEqual(["diff"]));
    expect(screen.queryByRole("columnheader", { name: /biome/i })).not.toBeInTheDocument();
  });

  it("column picker shows only with a category and remembers the choice", async () => {
    const user = userEvent.setup();
    renderApp();
    expect(await screen.findByRole("table")).toBeInTheDocument();
    expect(screen.queryByText("Columns")).not.toBeInTheDocument();
    await screen.findByRole("option", { name: "Farm" });
    await user.selectOptions(screen.getByLabelText("Category"), "Farm");
    await user.click(await screen.findByText("Columns"));
    await user.click(screen.getByRole("checkbox", { name: "Biome" }));
    expect(await screen.findByRole("columnheader", { name: /biome/i })).toBeInTheDocument();
    expect(JSON.parse(localStorage.getItem("schematic-vault.columns.farm")!)).toEqual(["biome"]);
  });

  it("grid view asks for tag values, shows cards and is remembered", async () => {
    const user = userEvent.setup();
    renderApp();
    expect(await screen.findByRole("table")).toBeInTheDocument();
    expect(lastQuery()[2]).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Grid" }));
    expect(screen.getByRole("button", { name: "Grid" })).toHaveAttribute("aria-pressed", "true");
    expect(await screen.findByRole("button", { name: /^Iron Farm/ })).toBeInTheDocument();
    expect(screen.queryByRole("table")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Sort by")).toBeInTheDocument();
    await vi.waitFor(() => expect(lastQuery()[2]).toEqual(["biome"]));
    expect(localStorage.getItem("schematic-vault.view")).toBe("grid");
  });

  it("falls back to all categories with a notice when the filter's category no longer exists", async () => {
    const user = userEvent.setup();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <App />
      </QueryClientProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Saved filters" }));
    await user.click(await screen.findByRole("button", { name: "Apply Old filter" }));
    expect(await screen.findByText("The category this filter used was deleted, so all categories are shown.")).toBeInTheDocument();
    expect(screen.getByLabelText("Category")).toHaveValue("");
    const lastFilter = querySchematics.mock.calls[querySchematics.mock.calls.length - 1][0];
    expect(lastFilter.category).toBeNull();
  });

  it("the Instances button opens the instances screen and Back returns", async () => {
    const user = userEvent.setup();
    renderApp();
    await user.click(await screen.findByRole("button", { name: "Instances" }));
    expect(await screen.findByRole("heading", { name: "CurseForge instances" })).toBeInTheDocument();
    expect(await screen.findByText("No CurseForge instances found in C:/cf/Instances.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to library" }));
    expect(await screen.findByRole("button", { name: "Instances" })).toBeInTheDocument();
  });

  it("the Settings button opens settings, and Change folder in Instances goes there too", async () => {
    const user = userEvent.setup();
    renderApp();
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    expect(await screen.findByRole("heading", { name: "Settings" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to library" }));
    await user.click(await screen.findByRole("button", { name: "Instances" }));
    await user.click(await screen.findByRole("button", { name: "Change folder in Settings" }));
    expect(await screen.findByRole("heading", { name: "Settings" })).toBeInTheDocument();
  });
});
