import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LibraryTable } from "./LibraryTable";
import type { Field, SchematicSummary, Sort } from "../api/vault";

const base = { hasPreview: false, partCount: 1, categoryId: null, categoryName: null, favorite: false, fieldValues: [] };
const items: SchematicSummary[] = [
  { ...base, id: "a", name: "Iron Farm", author: "FreshMelon43", mcVersion: "1.21", size: [99, 138, 173], blockCount: 84400, createdAt: "2026-11-27T10:00:00.000Z", categoryId: "farm", categoryName: "Farm" },
  { ...base, id: "b", name: "Cobble Farm", author: "justlukie", mcVersion: "1.17.1", size: [21, 25, 21], blockCount: 4752, createdAt: "2026-11-27T10:00:01.000Z", favorite: true },
  { ...base, id: "c", name: "Lava Farm", author: "acaciachan", mcVersion: "1.20.4", size: [77, 121, 77], blockCount: 203702, createdAt: "2026-11-27T10:00:02.000Z" },
];

const defaultSort: Sort = { key: "createdAt", desc: false };

const biome: Field = {
  id: "biome", categoryId: "farm", name: "Biome", kind: "tags", sortOrder: 1, config: {},
  options: [{ id: "p", label: "plains", color: null, iconItem: null, sortOrder: 1 }, { id: "d", label: "desert", color: null, iconItem: null, sortOrder: 2 }],
};
const diff: Field = { id: "diff", categoryId: "farm", name: "Difficulty", kind: "number", sortOrder: 2, config: {}, options: [] };
const withValues: SchematicSummary[] = [
  { ...items[0], fieldValues: [{ fieldId: "biome", value: { kind: "tags", value: ["p", "d"] } }, { fieldId: "diff", value: { kind: "number", value: 3 } }] },
  items[1],
];

function setup(overrides: Partial<Parameters<typeof LibraryTable>[0]> = {}) {
  const props = {
    items,
    selectedId: null,
    onSelect: vi.fn(),
    sort: defaultSort,
    onSortChange: vi.fn(),
    onToggleFavorite: vi.fn(),
    ...overrides,
  };
  render(<LibraryTable {...props} />);
  return props;
}

describe("LibraryTable", () => {
  it("badge shows for multi-part farms", () => {
    setup({ items: [{ ...items[0], partCount: 3 }, items[1]] });
    const rows = screen.getAllByRole("row").slice(1);
    expect(within(rows[0]).getByText("3 parts")).toBeInTheDocument();
    expect(within(rows[1]).queryByText(/parts/)).toBeNull();
  });

  it("renders one row per schematic, in the order given, with formatted values", () => {
    setup();
    const rows = screen.getAllByRole("row").slice(1);
    expect(rows).toHaveLength(3);
    expect(within(rows[0]).getByText("Iron Farm")).toBeInTheDocument();
    expect(screen.getByText("99 × 138 × 173")).toBeInTheDocument();
    expect(screen.getByText((203702).toLocaleString())).toBeInTheDocument();
  });

  it("shows the category name or No category", () => {
    setup();
    expect(screen.getByText("Farm")).toBeInTheDocument();
    expect(screen.getAllByText("No category")).toHaveLength(2);
  });

  it("asks for an ascending sort on a new column", async () => {
    const user = userEvent.setup();
    const p = setup();
    await user.click(screen.getByRole("button", { name: /blocks/i }));
    expect(p.onSortChange).toHaveBeenCalledWith({ key: "blockCount", desc: false });
  });

  it("flips the direction when the active column is clicked again", async () => {
    const user = userEvent.setup();
    const p = setup({ sort: { key: "blockCount", desc: false } });
    expect(screen.getByRole("columnheader", { name: /blocks/i })).toHaveAttribute("aria-sort", "ascending");
    await user.click(screen.getByRole("button", { name: /blocks/i }));
    expect(p.onSortChange).toHaveBeenCalledWith({ key: "blockCount", desc: true });
  });

  it("toggles a favorite without selecting the row", async () => {
    const user = userEvent.setup();
    const p = setup();
    const star = screen.getByRole("button", { name: "Favorite Iron Farm" });
    expect(star).toHaveAttribute("aria-pressed", "false");
    await user.click(star);
    expect(p.onToggleFavorite).toHaveBeenCalledWith("a", true);
    expect(p.onSelect).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Favorite Cobble Farm" })).toHaveAttribute("aria-pressed", "true");
  });

  it("calls onSelect with the row's id", async () => {
    const user = userEvent.setup();
    const p = setup();
    await user.click(screen.getByText("Lava Farm"));
    expect(p.onSelect).toHaveBeenCalledWith("c");
  });

  it("table shows field columns with formatted values", () => {
    setup({ items: withValues, columns: [biome, diff] });
    const headers = screen.getAllByRole("columnheader").map((h) => h.textContent);
    expect(headers.slice(1, 5)).toEqual(["Name", "Category", "Biome", "Difficulty"]);
    const rows = screen.getAllByRole("row").slice(1);
    expect(within(rows[0]).getByText("plains, desert")).toBeInTheDocument();
    expect(within(rows[0]).getByText("3")).toBeInTheDocument();
    // A schematic without values gets empty cells, not an error.
    expect(within(rows[1]).getAllByRole("cell")).toHaveLength(10);
  });

  it("field column header sorts by field", async () => {
    const user = userEvent.setup();
    const p = setup({ items: withValues, columns: [biome, diff] });
    await user.click(screen.getByRole("button", { name: /difficulty/i }));
    expect(p.onSortChange).toHaveBeenCalledWith({ key: { field: "diff" }, desc: false });
  });

  it("an active field sort shows on its header and flips", async () => {
    const user = userEvent.setup();
    const p = setup({ items: withValues, columns: [biome, diff], sort: { key: { field: "diff" }, desc: false } });
    expect(screen.getByRole("columnheader", { name: /difficulty/i })).toHaveAttribute("aria-sort", "ascending");
    expect(screen.getByRole("columnheader", { name: /added/i })).toHaveAttribute("aria-sort", "none");
    await user.click(screen.getByRole("button", { name: /difficulty/i }));
    expect(p.onSortChange).toHaveBeenCalledWith({ key: { field: "diff" }, desc: true });
  });

  it("marks the selected row", () => {
    setup({ selectedId: "b" });
    expect(screen.getByText("Cobble Farm").closest("tr")).toHaveAttribute("aria-selected", "true");
  });
});
