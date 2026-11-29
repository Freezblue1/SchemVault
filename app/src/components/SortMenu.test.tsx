import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Field } from "../api/vault";
import { SortMenu } from "./SortMenu";

const fields: Field[] = [
  { id: "diff", categoryId: "farm", name: "Difficulty", kind: "number", sortOrder: 1, config: {}, options: [] },
];

describe("SortMenu", () => {
  it("sort menu lists fields and flips direction", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const { rerender } = render(<SortMenu sort={{ key: "createdAt", desc: false }} fields={fields} onChange={onChange} />);
    const select = screen.getByLabelText("Sort by");
    expect(select).toHaveDisplayValue("Added");
    expect(within(select).getByRole("option", { name: "Difficulty" })).toBeInTheDocument();
    expect(within(select).getByRole("option", { name: "Name" })).toBeInTheDocument();

    await user.selectOptions(select, "Difficulty");
    expect(onChange).toHaveBeenLastCalledWith({ key: { field: "diff" }, desc: false });

    rerender(<SortMenu sort={{ key: { field: "diff" }, desc: false }} fields={fields} onChange={onChange} />);
    expect(screen.getByLabelText("Sort by")).toHaveDisplayValue("Difficulty");
    await user.click(screen.getByRole("button", { name: "Ascending" }));
    expect(onChange).toHaveBeenLastCalledWith({ key: { field: "diff" }, desc: true });
  });

  it("a sort on a field that's gone shows as Added", () => {
    render(<SortMenu sort={{ key: { field: "gone" }, desc: true }} fields={fields} onChange={vi.fn()} />);
    expect(screen.getByLabelText("Sort by")).toHaveDisplayValue("Added");
    expect(screen.getByRole("button", { name: "Descending" })).toBeInTheDocument();
  });
});
