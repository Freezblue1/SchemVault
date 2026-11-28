import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { FilterDefinition } from "./api/vault";

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

const emptyBuiltins = { favorite: null, sizeX: { min: null, max: null }, sizeY: { min: null, max: null }, sizeZ: { min: null, max: null }, blockCount: { min: null, max: null }, madeIn: null };
const staleFilter: FilterDefinition = { category: "deleted-category", search: "", compatibleWith: null, builtins: emptyBuiltins, conditions: [] };

const querySchematics = vi.fn(async (_f: FilterDefinition) => ({ items: [], droppedConditions: [] }));

vi.mock("./api/vault", () => ({
  querySchematics: (f: FilterDefinition) => querySchematics(f),
  listCategories: vi.fn(async () => [{ id: "farm", name: "Farm", sortOrder: 1, schematicCount: 0 }]),
  listFields: vi.fn(async () => []),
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

describe("App", () => {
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
