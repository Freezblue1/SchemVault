import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Field, FilterDefinition, Sort } from "./api/vault";

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

const emptyBuiltins = { favorite: null, sizeX: { min: null, max: null }, sizeY: { min: null, max: null }, sizeZ: { min: null, max: null }, blockCount: { min: null, max: null }, madeIn: null };
const staleFilter: FilterDefinition = { category: "deleted-category", search: "", compatibleWith: null, builtins: emptyBuiltins, conditions: [] };

const querySchematics = vi.fn(async (_f: FilterDefinition, _s?: Sort, _include?: string[]) => ({
  items: [{ id: "a", name: "Iron Farm", author: "", mcVersion: "1.21", size: [1, 2, 3], blockCount: 1, hasPreview: false, createdAt: "2026-11-28T00:00:00Z", categoryId: "farm", categoryName: "Farm", favorite: false, fieldValues: [] }],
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
  setFavorite: vi.fn(),
  saveFilter: vi.fn(),
  renameSavedFilter: vi.fn(),
  deleteSavedFilter: vi.fn(),
}));

import App from "./App";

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
});
