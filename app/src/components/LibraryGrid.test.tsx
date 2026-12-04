import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Field, SchematicSummary } from "../api/vault";
import { LibraryGrid } from "./LibraryGrid";

const opt = (id: string, label: string, color: string | null = null, iconItem: string | null = null) => ({
  id,
  label,
  color,
  iconItem,
  sortOrder: 0,
});

const fields: Field[] = [
  {
    id: "biome", categoryId: "farm", name: "Biome", kind: "tags", sortOrder: 1, config: {},
    options: [opt("p", "plains", "#5b8c3a"), opt("d", "desert", null, "minecraft:sand"), opt("o", "ocean"), opt("j", "jungle")],
  },
  { id: "style", categoryId: "building", name: "Style", kind: "single_choice", sortOrder: 1, config: {}, options: [opt("m", "medieval")] },
];

const base = { author: "", size: [10, 20, 30] as [number, number, number], blockCount: 1, createdAt: "2026-11-28T00:00:00Z", favorite: false };
const items: SchematicSummary[] = [
  {
    ...base, id: "a", name: "Iron Farm", mcVersion: "1.21", hasPreview: true, partCount: 1, categoryId: "farm", categoryName: "Farm",
    fieldValues: [
      { fieldId: "biome", value: { kind: "tags", value: ["p", "d", "o", "j"] } },
      // A value kept from an earlier category stays hidden.
      { fieldId: "style", value: { kind: "single_choice", value: "m" } },
    ],
  },
  { ...base, id: "b", name: "Cobble Farm", mcVersion: "1.17.1", hasPreview: false, partCount: 1, categoryId: null, categoryName: null, favorite: true, fieldValues: [] },
];

function renderIt(over: Partial<Parameters<typeof LibraryGrid>[0]> = {}) {
  const props = { items, fields, selectedId: null, onSelect: vi.fn(), onToggleFavorite: vi.fn(), ...over };
  const view = render(<LibraryGrid {...props} />);
  return { ...props, ...view };
}

describe("LibraryGrid", () => {
  it("badge shows for multi-part farms", () => {
    renderIt({ items: [{ ...items[0], partCount: 2 }, items[1]] });
    const cards = screen.getAllByRole("listitem").filter((li) => li.classList.contains("card"));
    expect(within(cards[0]).getByText("2 parts")).toBeInTheDocument();
    expect(within(cards[1]).queryByText(/parts/)).toBeNull();
  });

  it("grid renders a card per schematic with tags", () => {
    renderIt();
    const cards = screen.getAllByRole("listitem").filter((li) => li.classList.contains("card"));
    expect(cards).toHaveLength(2);
    const iron = cards[0];
    expect(within(iron).getByText("Iron Farm")).toBeInTheDocument();
    expect(within(iron).getByText("Farm")).toBeInTheDocument();
    expect(within(iron).getByText("1.21")).toBeInTheDocument();
    expect(within(iron).getByText("plains")).toBeInTheDocument();
    expect(within(iron).getByText("desert")).toBeInTheDocument();
    expect(within(iron).getByText("ocean")).toBeInTheDocument();
    expect(within(iron).queryByText("jungle")).not.toBeInTheDocument();
    expect(within(iron).getByText("+1")).toBeInTheDocument();
    expect(within(iron).queryByText("medieval")).not.toBeInTheDocument();
    expect(within(cards[1]).getByText("No category")).toBeInTheDocument();
  });

  it("grid uses preview image when present", () => {
    const { container } = renderIt();
    const imgs = [...container.querySelectorAll("img.card-preview")];
    expect(imgs).toHaveLength(1);
    expect(imgs[0]).toHaveAttribute("src", "preview://localhost/a");
    // The card without a preview draws its proportions instead.
    expect(container.querySelectorAll(".card svg")).toHaveLength(1);
  });

  it("card click selects", async () => {
    const user = userEvent.setup();
    const { onSelect } = renderIt({ selectedId: "b" });
    await user.click(screen.getByRole("button", { name: /^Iron Farm/ }));
    expect(onSelect).toHaveBeenCalledWith("a");
    expect(screen.getByRole("button", { name: /^Cobble Farm/ })).toHaveAttribute("aria-current", "true");
  });

  it("star toggles favorite without selecting", async () => {
    const user = userEvent.setup();
    const { onSelect, onToggleFavorite } = renderIt();
    await user.click(screen.getByRole("button", { name: "Favorite Cobble Farm" }));
    expect(onToggleFavorite).toHaveBeenCalledWith("b", false);
    expect(onSelect).not.toHaveBeenCalled();
  });
});
