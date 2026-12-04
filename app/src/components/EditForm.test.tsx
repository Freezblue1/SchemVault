import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { EditForm, type ValueChange } from "./EditForm";
import type { Category, Field, SchematicDetail, SchematicEdit, VersionChoice } from "../api/vault";

const categories: Category[] = [
  { id: "farm", name: "Farm", sortOrder: 1, schematicCount: 1 },
  { id: "building", name: "Building", sortOrder: 2, schematicCount: 0 },
];

const opt = (id: string, label: string) => ({ id, label, color: null, iconItem: null, sortOrder: 0 });
const field = (id: string, categoryId: string | null, name: string, kind: Field["kind"], extra: Partial<Field> = {}): Field => ({
  id,
  categoryId,
  name,
  kind,
  sortOrder: 0,
  config: {},
  options: [],
  ...extra,
});

const allFields: Field[] = [
  field("f-out", "farm", "Output items", "items_with_rates"),
  field("f-ver", "farm", "Supported versions", "version_range"),
  field("f-diff", "farm", "Difficulty", "number", { config: { min: 1, max: 5, step: 1 } }),
  field("f-carpet", "farm", "Carpet required", "boolean"),
  field("f-rules", "farm", "Carpet rules", "tags", { options: [opt("r1", "tntDoNotUpdate")] }),
  field("f-how", "farm", "How it works", "text", { config: { long: true } }),
  field("f-layers", "farm", "Layers", "number_range"),
  field("b-size", "building", "Size", "single_choice", { options: [opt("s", "small"), opt("l", "large")] }),
  field("g-tested", null, "Tested", "boolean"),
];

const versions: VersionChoice[] = [
  { label: "1.20.x", dataVersion: 3463, isLine: true },
  { label: "1.20", dataVersion: 3463, isLine: false },
  { label: "1.21.x", dataVersion: 3953, isLine: true },
  { label: "1.21", dataVersion: 3953, isLine: false },
];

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
  favorite: false,
  updatedAt: "2026-11-28T00:00:00.000Z",
  description: "Classic",
  notes: "",
  sourceUrl: "",
  litematicVersion: 7,
  mcDataVersion: 3953,
  regionCount: 1,
  originalFilename: "iron.litematic",
  fileCreatedAt: null,
  fileModifiedAt: null,
  sha256: "x",
  materials: [],
  previewPngBase64: null,
  parts: [{ id: "p1", name: "Iron Farm", sortOrder: 0, mcVersion: "1.21", mcDataVersion: 3953, size: [10, 20, 30], blockCount: 100, regionCount: 1, originalFilename: "iron.litematic" }],
  fieldValues: [
    { fieldId: "f-diff", value: { kind: "number", value: 3 } },
    { fieldId: "f-rules", value: { kind: "tags", value: ["r1"] } },
  ],
};

const findItems = vi.fn(async (q: string) =>
  q.toLowerCase().startsWith("iron") ? [{ id: "minecraft:iron_ingot", name: "Iron Ingot" }] : [],
);

function setup(overrides: Partial<Parameters<typeof EditForm>[0]> = {}) {
  const props = {
    detail,
    categories,
    allFields,
    versions,
    findItems,
    onCreateOption: vi.fn(async (fieldId: string, label: string) => ({ ...opt(`new-${label}`, label), fieldId })),
    onSave: vi.fn(async (_edit: SchematicEdit, _changes: ValueChange[]) => {}),
    onCancel: vi.fn(),
    ...overrides,
  };
  render(<EditForm {...props} />);
  return props;
}

const saveArgs = (p: ReturnType<typeof setup>) => vi.mocked(p.onSave).mock.calls[0] as [SchematicEdit, ValueChange[]];

describe("EditForm", () => {
  it("prefills built-in fields and values", () => {
    setup();
    expect(screen.getByLabelText("Name")).toHaveValue("Iron farm");
    expect(screen.getByLabelText("Category")).toHaveValue("farm");
    expect(screen.getByLabelText("Description")).toHaveValue("Classic");
    expect(screen.getByLabelText("Difficulty")).toHaveValue(3);
    expect(screen.getByRole("button", { name: "Remove tntDoNotUpdate" })).toBeInTheDocument();
  });

  it("shows an input per field kind, including all-category fields", () => {
    setup();
    expect(screen.getByLabelText("How it works").tagName).toBe("TEXTAREA");
    expect(screen.getByLabelText("Difficulty")).toHaveAttribute("max", "5");
    expect(screen.getByRole("radiogroup", { name: "Carpet required" })).toBeInTheDocument();
    expect(screen.getByLabelText("Layers from")).toBeInTheDocument();
    expect(screen.getByLabelText("Supported versions from")).toBeInTheDocument();
    expect(screen.getByLabelText("Add to Output items")).toBeInTheDocument();
    expect(screen.getByRole("radiogroup", { name: "Tested" })).toBeInTheDocument();
    expect(screen.queryByLabelText("Size")).not.toBeInTheDocument();
  });

  it("changing the category swaps the field section", async () => {
    const user = userEvent.setup();
    setup();
    await user.selectOptions(screen.getByLabelText("Category"), "building");
    expect(screen.queryByLabelText("Difficulty")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Size")).toBeInTheDocument();
    expect(screen.getByRole("radiogroup", { name: "Tested" })).toBeInTheDocument();
  });

  it("creates a tag by typing and selects it", async () => {
    const user = userEvent.setup();
    const p = setup();
    await user.type(screen.getByLabelText("Add to Carpet rules"), "Badlands");
    await user.click(screen.getByRole("button", { name: "Add “Badlands”" }));
    expect(p.onCreateOption).toHaveBeenCalledWith("f-rules", "Badlands");
    expect(await screen.findByRole("button", { name: "Remove Badlands" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save" }));
    const [, changes] = saveArgs(p);
    expect(changes).toContainEqual({ fieldId: "f-rules", value: { kind: "tags", value: ["r1", "new-Badlands"] } });
  });

  it("suggests an existing tag instead of creating it again", async () => {
    const user = userEvent.setup();
    const p = setup({
      detail: { ...detail, fieldValues: [] },
    });
    await user.type(screen.getByLabelText("Add to Carpet rules"), "tnt");
    await user.click(screen.getByRole("button", { name: "tntDoNotUpdate" }));
    expect(p.onCreateOption).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Remove tntDoNotUpdate" })).toBeInTheDocument();
  });

  it("adds an output item with a rate", async () => {
    const user = userEvent.setup();
    const p = setup();
    await user.type(screen.getByLabelText("Add to Output items"), "iron");
    await user.click(await screen.findByRole("button", { name: /Iron Ingot/ }));
    await user.type(screen.getByLabelText("Iron Ingot per hour"), "12000");
    await user.click(screen.getByRole("button", { name: "Save" }));
    const [, changes] = saveArgs(p);
    expect(changes).toContainEqual({
      fieldId: "f-out",
      value: { kind: "items_with_rates", value: [{ itemId: "minecraft:iron_ingot", rate: 12000 }] },
    });
  });

  it("saves an open-ended version range", async () => {
    const user = userEvent.setup();
    const p = setup();
    await user.selectOptions(screen.getByLabelText("Supported versions from"), "1.20");
    expect(screen.getByLabelText("Supported versions to")).toHaveValue("");
    expect(within(screen.getByLabelText("Supported versions to")).getByRole("option", { name: "and newer" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save" }));
    const [, changes] = saveArgs(p);
    expect(changes).toContainEqual({ fieldId: "f-ver", value: { kind: "version_range", value: { from: "1.20", to: null } } });
  });

  it("reports only the fields that changed, and clears emptied ones", async () => {
    const user = userEvent.setup();
    const p = setup();
    await user.clear(screen.getByLabelText("Difficulty"));
    await user.click(within(screen.getByRole("radiogroup", { name: "Carpet required" })).getByRole("radio", { name: "Yes" }));
    await user.clear(screen.getByLabelText("Name"));
    await user.type(screen.getByLabelText("Name"), "Iron farm v2");
    await user.click(screen.getByRole("button", { name: "Save" }));
    const [edit, changes] = saveArgs(p);
    expect(edit).toEqual({
      name: "Iron farm v2",
      categoryId: "farm",
      description: "Classic",
      author: "someone",
      sourceUrl: "",
      notes: "",
      favorite: false,
    });
    expect(changes).toHaveLength(2);
    expect(changes).toContainEqual({ fieldId: "f-diff", value: null });
    expect(changes).toContainEqual({ fieldId: "f-carpet", value: { kind: "boolean", value: true } });
  });

  it("requires a name", async () => {
    const user = userEvent.setup();
    const p = setup();
    await user.clear(screen.getByLabelText("Name"));
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(p.onSave).not.toHaveBeenCalled();
    expect(screen.getByText("A name is required.")).toBeInTheDocument();
  });

  it("cancel discards", async () => {
    const user = userEvent.setup();
    const p = setup();
    await user.type(screen.getByLabelText("Name"), " changed");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(p.onCancel).toHaveBeenCalled();
    expect(p.onSave).not.toHaveBeenCalled();
  });
});
