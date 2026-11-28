import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ImportReport as Report } from "../api/vault";
import { ImportReport } from "./ImportReport";

const report = (n: number): Report => ({
  imported: Array.from({ length: n }, (_, i) => ({ id: `s${i}`, name: `Farm ${i}` })),
  duplicates: [],
  skipped: 0,
  failed: [],
});

describe("ImportReport", () => {
  it("offers review for several imports", async () => {
    const user = userEvent.setup();
    const onReview = vi.fn();
    const onClose = vi.fn();
    render(<ImportReport report={report(3)} onClose={onClose} onReview={onReview} />);
    expect(screen.getByRole("heading", { name: "Added 3 schematics" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Review the 3 new schematics" }));
    expect(onReview).toHaveBeenCalledWith(["s0", "s1", "s2"]);
    expect(onClose).toHaveBeenCalled();
  });

  it("no review button for one", () => {
    render(<ImportReport report={report(1)} onClose={vi.fn()} onReview={vi.fn()} />);
    expect(screen.getByRole("heading", { name: "Added 1 schematic" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Review/ })).not.toBeInTheDocument();
  });
});
