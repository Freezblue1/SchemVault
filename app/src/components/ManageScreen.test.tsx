import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Category, Field } from "../api/vault";

const categories: Category[] = [
  { id: "farm", name: "Farm", sortOrder: 1, schematicCount: 8 },
  { id: "building", name: "Building", sortOrder: 2, schematicCount: 0 },
];

const opt = (id: string, label: string) => ({ id, label, color: null, iconItem: null, sortOrder: 0 });
const farmFields: Field[] = [
  { id: "f-out", categoryId: "farm", name: "Output items", kind: "items_with_rates", sortOrder: 1, config: {}, options: [] },
  { id: "f-diff", categoryId: "farm", name: "Difficulty", kind: "number", sortOrder: 2, config: { min: 1, max: 5 }, options: [] },
  { id: "f-biome", categoryId: "farm", name: "Biome", kind: "tags", sortOrder: 3, config: {}, options: [opt("p", "plains"), opt("d", "desert")] },
  { id: "g-tested", categoryId: null, name: "Tested", kind: "boolean", sortOrder: 1, config: {}, options: [] },
];

vi.mock("../api/vault", () => ({
  listCategories: vi.fn(async () => categories),
  listFields: vi.fn(async (c: string | null) => (c === "farm" ? farmFields : farmFields.filter((f) => f.categoryId === null))),
  createCategory: vi.fn(async (name: string) => ({ id: "new", name, sortOrder: 3, schematicCount: 0 })),
  renameCategory: vi.fn(async () => {}),
  reorderCategories: vi.fn(async () => {}),
  deleteCategory: vi.fn(async () => 8),
  createField: vi.fn(async () => ({})),
  renameField: vi.fn(async () => {}),
  updateFieldConfig: vi.fn(async () => {}),
  reorderFields: vi.fn(async () => {}),
  deleteField: vi.fn(async () => {}),
  addOption: vi.fn(async () => ({})),
  updateOption: vi.fn(async () => {}),
  reorderOptions: vi.fn(async () => {}),
  deleteOption: vi.fn(async () => {}),
  searchItems: vi.fn(async () => [{ id: "minecraft:sand", name: "Sand" }]),
  listColorSchemes: vi.fn(async () => [{ key: "builtin:gray", name: "Gray", builtin: true, lines: [] }]),
  createColorScheme: vi.fn(),
  renameColorScheme: vi.fn(),
  duplicateColorScheme: vi.fn(),
  deleteColorScheme: vi.fn(),
  setSchemeLines: vi.fn(),
  unknownBlocks: vi.fn(async () => []),
  searchBlocks: vi.fn(async () => []),
}));

import * as api from "../api/vault";
import { ManageScreen } from "./ManageScreen";

function renderIt(onClose = vi.fn()) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <ManageScreen onClose={onClose} />
    </QueryClientProvider>,
  );
  return onClose;
}

describe("ManageScreen", () => {
  beforeEach(() => vi.clearAllMocks());

  it("lists categories and the first category's own fields", async () => {
    renderIt();
    expect(await screen.findByRole("button", { name: "Farm" })).toHaveAttribute("aria-current", "true");
    expect(screen.getByRole("button", { name: "All categories" })).toBeInTheDocument();
    const list = await screen.findByRole("list", { name: "Fields in Farm" });
    expect(within(list).getByText("Difficulty")).toBeInTheDocument();
    expect(within(list).getByText("Tags (multiple choice)")).toBeInTheDocument();
    expect(within(list).queryByText("Tested")).not.toBeInTheDocument();
  });

  it("adds a field with a type", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.type(await screen.findByLabelText("New field name"), "Biome");
    await user.selectOptions(screen.getByLabelText("Type"), "tags");
    await user.click(screen.getByRole("button", { name: "Add field" }));
    expect(api.createField).toHaveBeenCalledWith({ categoryId: "farm", name: "Biome", kind: "tags", config: {} });
  });

  it("adds a category", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.type(await screen.findByLabelText("New category name"), "Storage");
    await user.click(screen.getByRole("button", { name: "Add category" }));
    expect(api.createCategory).toHaveBeenCalledWith("Storage");
  });

  it("renames an option inline", async () => {
    const user = userEvent.setup();
    renderIt();
    const input = await screen.findByDisplayValue("plains");
    await user.clear(input);
    await user.type(input, "Plains{Enter}");
    expect(api.updateOption).toHaveBeenCalledWith("p", "Plains", null, null);
  });

  it("sets an option icon", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Set icon for plains" }));
    await user.type(screen.getByLabelText("Icon for plains"), "sand");
    await user.click(await screen.findByRole("button", { name: /^Sand/ }));
    expect(api.updateOption).toHaveBeenCalledWith("p", "plains", null, "minecraft:sand");
  });

  it("clears an option icon", async () => {
    farmFields[2].options[1] = { ...opt("d", "desert"), iconItem: "minecraft:sand" };
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Clear icon of desert" }));
    expect(api.updateOption).toHaveBeenCalledWith("d", "desert", null, null);
    farmFields[2].options[1] = opt("d", "desert");
  });

  it("adds an option to a tags field", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.type(await screen.findByLabelText("New option for Biome"), "ocean{Enter}");
    expect(api.addOption).toHaveBeenCalledWith("f-biome", "ocean", null, null);
  });

  it("confirms category deletion with the number of schematics that move", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Delete Farm" }));
    expect(api.deleteCategory).not.toHaveBeenCalled();
    expect(screen.getByText("Delete Farm? Its 8 schematics move to No category.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete category" }));
    expect(api.deleteCategory).toHaveBeenCalledWith("farm");
  });

  it("moving a field down reorders that category's fields", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Move Difficulty down" }));
    expect(api.reorderFields).toHaveBeenCalledWith(["f-out", "f-biome", "f-diff"]);
  });

  it("asks before deleting a field", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Delete Difficulty" }));
    expect(screen.getByText(/Delete the Difficulty field\?/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete field" }));
    expect(api.deleteField).toHaveBeenCalledWith("f-diff");
  });

  it("color schemes entry opens the editor", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Color schemes" }));
    expect(screen.getByRole("button", { name: "Color schemes" })).toHaveAttribute("aria-current", "true");
    expect(await screen.findByLabelText("New scheme name")).toBeInTheDocument();
    expect(screen.queryByLabelText("New field name")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Farm" }));
    expect(await screen.findByLabelText("New field name")).toBeInTheDocument();
  });

  it("Back returns to the library", async () => {
    const user = userEvent.setup();
    const onClose = renderIt();
    await user.click(screen.getByRole("button", { name: "Back to library" }));
    expect(onClose).toHaveBeenCalled();
  });
});
