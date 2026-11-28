import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { SavedFilters } from "./SavedFilters";
import { emptyFilter } from "../filters";
import type { FilterDefinition, SavedFilter } from "../api/vault";

const store: { filters: SavedFilter[] } = { filters: [] };

vi.mock("../api/vault", () => ({
  listSavedFilters: vi.fn(async () => store.filters),
  saveFilter: vi.fn(async (name: string, definition: FilterDefinition) => {
    const f = { id: `id-${name}`, name, definition, sortOrder: store.filters.length + 1 };
    store.filters = [...store.filters, f];
    return f;
  }),
  renameSavedFilter: vi.fn(async (id: string, name: string) => {
    store.filters = store.filters.map((f) => (f.id === id ? { ...f, name } : f));
  }),
  deleteSavedFilter: vi.fn(async (id: string) => {
    store.filters = store.filters.filter((f) => f.id !== id);
  }),
}));

import * as api from "../api/vault";

function renderIt(current: FilterDefinition, onApply = vi.fn()) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <SavedFilters current={current} onApply={onApply} />
    </QueryClientProvider>,
  );
  return onApply;
}

const plainsFilter: FilterDefinition = { ...emptyFilter(), category: "farm", search: "iron" };

describe("SavedFilters", () => {
  beforeEach(() => {
    store.filters = [];
    vi.clearAllMocks();
  });

  it("saves the current filter under a name", async () => {
    const user = userEvent.setup();
    renderIt(plainsFilter);
    await user.click(screen.getByRole("button", { name: "Saved filters" }));
    await user.click(screen.getByRole("button", { name: "Save current filters…" }));
    await user.type(screen.getByLabelText("Name"), "Plains farms");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(api.saveFilter).toHaveBeenCalledWith("Plains farms", plainsFilter);
    expect(await screen.findByRole("button", { name: "Apply Plains farms" })).toBeInTheDocument();
  });

  it("applies a saved filter", async () => {
    const user = userEvent.setup();
    store.filters = [{ id: "1", name: "Plains farms", definition: plainsFilter, sortOrder: 1 }];
    const onApply = renderIt(emptyFilter());
    await user.click(screen.getByRole("button", { name: "Saved filters" }));
    await user.click(await screen.findByRole("button", { name: "Apply Plains farms" }));
    expect(onApply).toHaveBeenCalledWith(plainsFilter);
  });

  it("asks before deleting, then removes it", async () => {
    const user = userEvent.setup();
    store.filters = [{ id: "1", name: "Plains farms", definition: plainsFilter, sortOrder: 1 }];
    renderIt(emptyFilter());
    await user.click(screen.getByRole("button", { name: "Saved filters" }));
    await user.click(await screen.findByRole("button", { name: "Delete Plains farms" }));
    expect(api.deleteSavedFilter).not.toHaveBeenCalled();
    expect(screen.getByText("Delete “Plains farms”?")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(api.deleteSavedFilter).toHaveBeenCalledWith("1");
    expect(await screen.findByText("No saved filters yet.")).toBeInTheDocument();
  });

  it("renames a saved filter", async () => {
    const user = userEvent.setup();
    store.filters = [{ id: "1", name: "Plains farms", definition: plainsFilter, sortOrder: 1 }];
    renderIt(emptyFilter());
    await user.click(screen.getByRole("button", { name: "Saved filters" }));
    await user.click(await screen.findByRole("button", { name: "Rename Plains farms" }));
    const input = screen.getByLabelText("New name");
    await user.clear(input);
    await user.type(input, "Plains{Enter}");
    expect(api.renameSavedFilter).toHaveBeenCalledWith("1", "Plains");
  });
});
