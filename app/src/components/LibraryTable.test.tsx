import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LibraryTable } from "./LibraryTable";
import type { SchematicSummary } from "../api/vault";

const items: SchematicSummary[] = [
  { id: "a", name: "Iron Farm", author: "FreshMelon43", mcVersion: "1.21", size: [99, 138, 173], blockCount: 84400, hasPreview: false, createdAt: "2026-11-27T10:00:00.000Z" },
  { id: "b", name: "Cobble Farm", author: "justlukie", mcVersion: "1.17.1", size: [21, 25, 21], blockCount: 4752, hasPreview: false, createdAt: "2026-11-27T10:00:01.000Z" },
  { id: "c", name: "Lava Farm", author: "acaciachan", mcVersion: "1.20.4", size: [77, 121, 77], blockCount: 203702, hasPreview: false, createdAt: "2026-11-27T10:00:02.000Z" },
];

function firstRowName() {
  const rows = screen.getAllByRole("row").slice(1); // skip header
  return within(rows[0]).getAllByRole("cell")[0].textContent;
}

describe("LibraryTable", () => {
  it("renders one row per schematic with formatted values", () => {
    render(<LibraryTable items={items} selectedId={null} onSelect={() => {}} />);
    expect(screen.getAllByRole("row")).toHaveLength(4);
    expect(screen.getByText("99 × 138 × 173")).toBeInTheDocument();
    expect(screen.getByText((203702).toLocaleString())).toBeInTheDocument();
  });

  it("sorts by blocks ascending, then descending", async () => {
    const user = userEvent.setup();
    render(<LibraryTable items={items} selectedId={null} onSelect={() => {}} />);
    await user.click(screen.getByRole("button", { name: /blocks/i }));
    expect(firstRowName()).toBe("Cobble Farm");
    await user.click(screen.getByRole("button", { name: /blocks/i }));
    expect(firstRowName()).toBe("Lava Farm");
  });

  it("sorts names alphabetically", async () => {
    const user = userEvent.setup();
    render(<LibraryTable items={items} selectedId={null} onSelect={() => {}} />);
    await user.click(screen.getByRole("button", { name: /name/i }));
    expect(firstRowName()).toBe("Cobble Farm");
  });

  it("calls onSelect with the row's id", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<LibraryTable items={items} selectedId={null} onSelect={onSelect} />);
    await user.click(screen.getByText("Lava Farm"));
    expect(onSelect).toHaveBeenCalledWith("c");
  });

  it("marks the selected row", () => {
    render(<LibraryTable items={items} selectedId="b" onSelect={() => {}} />);
    const row = screen.getByText("Cobble Farm").closest("tr")!;
    expect(row).toHaveAttribute("aria-selected", "true");
  });
});
