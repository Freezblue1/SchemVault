import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Field } from "../api/vault";
import { ColumnPicker } from "./ColumnPicker";

const field = (id: string, name: string, kind: Field["kind"] = "number"): Field => ({
  id, categoryId: "farm", name, kind, sortOrder: 0, config: {}, options: [],
});
const fields = [field("out", "Output items", "items_with_rates"), field("diff", "Difficulty"), field("ver", "Supported versions", "version_range")];

describe("ColumnPicker", () => {
  it("picker toggles a field", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const { rerender } = render(<ColumnPicker fields={fields} chosen={["ver"]} onChange={onChange} />);
    await user.click(screen.getByText("Columns"));
    expect(screen.getByRole("checkbox", { name: "Supported versions" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Difficulty" })).not.toBeChecked();

    // Kept in the fields' order, whatever order they were ticked in.
    await user.click(screen.getByRole("checkbox", { name: "Output items" }));
    expect(onChange).toHaveBeenLastCalledWith(["out", "ver"]);

    rerender(<ColumnPicker fields={fields} chosen={["out", "ver"]} onChange={onChange} />);
    await user.click(screen.getByRole("checkbox", { name: "Supported versions" }));
    expect(onChange).toHaveBeenLastCalledWith(["out"]);
  });

  it("says how many are shown", () => {
    render(<ColumnPicker fields={fields} chosen={["out", "gone"]} onChange={vi.fn()} />);
    expect(screen.getByText("Columns")).toBeInTheDocument();
    expect(screen.getByText("(1)")).toBeInTheDocument();
  });
});
