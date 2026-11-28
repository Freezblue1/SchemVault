import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { FilterPanel } from "./FilterPanel";
import { emptyFilter } from "../filters";
import type { Category, Field, FilterDefinition, VersionChoice } from "../api/vault";

const categories: Category[] = [
  { id: "farm", name: "Farm", sortOrder: 1, schematicCount: 8 },
  { id: "building", name: "Building", sortOrder: 2, schematicCount: 0 },
];

const opt = (id: string, label: string, color: string | null = null) => ({ id, label, color, iconItem: null, sortOrder: 0 });
const field = (id: string, name: string, kind: Field["kind"], extra: Partial<Field> = {}): Field => ({
  id,
  categoryId: "farm",
  name,
  kind,
  sortOrder: 0,
  config: {},
  options: [],
  ...extra,
});

const fields: Field[] = [
  field("f-text", "AFK requirements", "text"),
  field("f-num", "Difficulty", "number", { config: { min: 1, max: 5 } }),
  field("f-range", "Layers", "number_range"),
  field("f-bool", "Carpet required", "boolean"),
  field("f-single", "Size", "single_choice", { options: [opt("s", "small"), opt("l", "large")] }),
  field("f-tags", "Biome", "tags", { options: [opt("p", "plains", "#5b8c3a"), opt("d", "desert")] }),
  field("f-items", "Output items", "items_with_rates"),
  field("f-ver", "Supported versions", "version_range"),
];

const versions: VersionChoice[] = [
  { label: "1.20.x", dataVersion: 3463, isLine: true },
  { label: "1.20", dataVersion: 3463, isLine: false },
  { label: "1.21", dataVersion: 3953, isLine: false },
  { label: "26.2", dataVersion: 4903, isLine: false },
];

const findItems = vi.fn(async (q: string) =>
  q.toLowerCase().startsWith("iron") ? [{ id: "minecraft:iron_ingot", name: "Iron Ingot" }] : [],
);

/** Renders the panel with real state so a sequence of interactions builds up one filter. */
function Harness({ initial, onChange, panelFields = fields, dropped = [] }: {
  initial: FilterDefinition;
  onChange: (f: FilterDefinition) => void;
  panelFields?: Field[];
  dropped?: string[];
}) {
  const [f, setF] = useState(initial);
  return (
    <FilterPanel
      filter={f}
      categories={categories}
      fields={panelFields}
      versions={versions}
      dropped={dropped}
      findItems={findItems}
      onChange={(next) => {
        setF(next);
        onChange(next);
      }}
    />
  );
}

const farmFilter = (): FilterDefinition => ({ ...emptyFilter(), category: "farm" });
const last = (fn: ReturnType<typeof vi.fn>) => fn.mock.calls[fn.mock.calls.length - 1][0] as FilterDefinition;

describe("FilterPanel", () => {
  it("shows only the built-in filters when no category fields are given", () => {
    render(<Harness initial={emptyFilter()} onChange={vi.fn()} panelFields={[]} />);
    expect(screen.getByLabelText("Category")).toHaveValue("");
    expect(screen.getByLabelText("Compatible with")).toBeInTheDocument();
    expect(screen.getByLabelText("Favorites only")).toBeInTheDocument();
    expect(screen.queryByText("Difficulty")).not.toBeInTheDocument();
  });

  it("renders a control per field kind and skips version ranges", () => {
    render(<Harness initial={farmFilter()} onChange={vi.fn()} />);
    expect(screen.getByLabelText("AFK requirements")).toHaveAttribute("type", "text");
    expect(screen.getByLabelText("Difficulty minimum")).toHaveAttribute("type", "number");
    expect(screen.getByLabelText("Layers maximum")).toBeInTheDocument();
    const carpet = screen.getByRole("radiogroup", { name: "Carpet required" });
    expect(within(carpet).getAllByRole("radio").map((r) => r.getAttribute("value"))).toEqual(["any", "yes", "no"]);
    expect(screen.getByRole("checkbox", { name: "small" })).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "plains" })).toBeInTheDocument();
    expect(screen.getByLabelText("Search Output items")).toBeInTheDocument();
    expect(screen.queryByText("Supported versions")).not.toBeInTheDocument();
  });

  it("ticking a tag adds a condition with that option, and a second tag joins it", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness initial={farmFilter()} onChange={onChange} />);
    await user.click(screen.getByRole("checkbox", { name: "plains" }));
    expect(last(onChange).conditions).toEqual([expect.objectContaining({ fieldId: "f-tags", options: ["p"] })]);
    await user.click(screen.getByRole("checkbox", { name: "desert" }));
    expect(last(onChange).conditions[0].options).toEqual(["p", "d"]);
  });

  it("unticking the last tag removes the condition", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness initial={farmFilter()} onChange={onChange} />);
    const plains = screen.getByRole("checkbox", { name: "plains" });
    await user.click(plains);
    await user.click(plains);
    expect(last(onChange).conditions).toEqual([]);
  });

  it("number inputs set a range and yes/no sets a boolean", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness initial={farmFilter()} onChange={onChange} />);
    await user.type(screen.getByLabelText("Difficulty minimum"), "3");
    expect(last(onChange).conditions.find((c) => c.fieldId === "f-num")?.range).toEqual({ min: 3, max: null });
    await user.click(screen.getByRole("radio", { name: "No" }));
    expect(last(onChange).conditions.find((c) => c.fieldId === "f-bool")?.boolean).toBe(false);
  });

  it("picking an item adds it, with an optional minimum rate", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness initial={farmFilter()} onChange={onChange} />);
    await user.type(screen.getByLabelText("Search Output items"), "iron");
    await user.click(await screen.findByRole("button", { name: /Iron Ingot/ }));
    expect(last(onChange).conditions.find((c) => c.fieldId === "f-items")?.items).toEqual(["minecraft:iron_ingot"]);
    expect(screen.getByRole("button", { name: "Remove Iron Ingot" })).toBeInTheDocument();
    await user.type(screen.getByLabelText("Output items minimum per hour"), "1000");
    expect(last(onChange).conditions.find((c) => c.fieldId === "f-items")?.minRate).toBe(1000);
  });

  it("changing the category drops field conditions but keeps built-ins", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const initial: FilterDefinition = {
      ...farmFilter(),
      compatibleWith: "1.21",
      builtins: { ...emptyFilter().builtins, favorite: true },
      conditions: [{ fieldId: "f-tags", text: null, range: null, boolean: null, options: ["p"], items: [], minRate: null }],
    };
    render(<Harness initial={initial} onChange={onChange} />);
    await user.selectOptions(screen.getByLabelText("Category"), "building");
    const f = last(onChange);
    expect(f.category).toBe("building");
    expect(f.conditions).toEqual([]);
    expect(f.compatibleWith).toBe("1.21");
    expect(f.builtins.favorite).toBe(true);
  });

  it("No category and compatible-with use their special values", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness initial={emptyFilter()} onChange={onChange} panelFields={[]} />);
    await user.selectOptions(screen.getByLabelText("Category"), "none");
    expect(last(onChange).category).toBe("none");
    await user.selectOptions(screen.getByLabelText("Compatible with"), "26.2");
    expect(last(onChange).compatibleWith).toBe("26.2");
    // Release lines aren't offered; only exact releases.
    expect(within(screen.getByLabelText("Compatible with")).queryByRole("option", { name: "1.20.x" })).toBeNull();
  });

  it("shows a clear link with the active count, which keeps the category", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const initial: FilterDefinition = { ...farmFilter(), compatibleWith: "1.21", builtins: { ...emptyFilter().builtins, favorite: true } };
    render(<Harness initial={initial} onChange={onChange} />);
    await user.click(screen.getByRole("button", { name: "Clear 2 filters" }));
    expect(last(onChange)).toEqual({ ...emptyFilter(), category: "farm" });
    expect(screen.queryByRole("button", { name: /^Clear/ })).not.toBeInTheDocument();
  });

  it("explains conditions that refer to removed fields", () => {
    render(<Harness initial={farmFilter()} onChange={vi.fn()} dropped={["gone"]} />);
    expect(screen.getByRole("status")).toHaveTextContent("This filter refers to a field or tag that was removed");
  });
});
