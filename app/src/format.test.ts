import { describe, expect, it } from "vitest";
import { compareVersions, formatSize, itemLabel } from "./format";

describe("format", () => {
  it("orders version labels numerically", () => {
    const sorted = ["1.21.10", "26.2", "1.17", "~1.21.10", "1.21.2", "26.1.x", "unknown"].sort(compareVersions);
    expect(sorted).toEqual(["unknown", "1.17", "1.21.2", "1.21.10", "~1.21.10", "26.1.x", "26.2"]);
  });

  it("labels items readably", () => {
    expect(itemLabel("minecraft:smooth_stone_slab")).toBe("Smooth stone slab");
    expect(itemLabel("create:cogwheel")).toBe("Cogwheel (create)");
  });

  it("formats sizes", () => {
    expect(formatSize([21, 25, 21])).toBe("21 × 25 × 21");
  });
});
