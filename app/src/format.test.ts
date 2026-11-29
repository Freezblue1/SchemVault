import { describe, expect, it } from "vitest";
import type { Field, FieldKind } from "./api/vault";
import { compareVersions, defaultRecolorName, formatFieldValue, formatSize, itemLabel } from "./format";

const f = (kind: FieldKind, extra: Partial<Field> = {}): Field => ({
  id: "f", categoryId: null, name: "F", kind, sortOrder: 1, config: {}, options: [], ...extra,
});
const opt = (id: string, label: string) => ({ id, label, color: null, iconItem: null, sortOrder: 0 });

describe("format", () => {
  it("orders version labels numerically", () => {
    const sorted = ["1.21.10", "26.2", "1.17", "~1.21.10", "1.21.2", "26.1.x", "unknown"].sort(compareVersions);
    expect(sorted).toEqual(["unknown", "1.17", "1.21.2", "1.21.10", "~1.21.10", "26.1.x", "26.2"]);
  });

  it("labels items readably", () => {
    expect(itemLabel("minecraft:smooth_stone_slab")).toBe("Smooth stone slab");
    expect(itemLabel("create:cogwheel")).toBe("Cogwheel (create)");
  });

  it("formatFieldValue per kind", () => {
    const n = (x: number) => x.toLocaleString();
    expect(formatFieldValue(f("text"), { kind: "text", value: "hello" })).toBe("hello");
    expect(formatFieldValue(f("number", { config: { unit: "items/h" } }), { kind: "number", value: 12000 })).toBe(`${n(12000)} items/h`);
    expect(formatFieldValue(f("number"), { kind: "number", value: 3 })).toBe("3");
    expect(formatFieldValue(f("number_range"), { kind: "number_range", value: { min: 1, max: 5000 } })).toBe(`1 – ${n(5000)}`);
    expect(formatFieldValue(f("boolean"), { kind: "boolean", value: true })).toBe("Yes");
    expect(formatFieldValue(f("boolean"), { kind: "boolean", value: false })).toBe("No");
    const choices = f("tags", { options: [opt("p", "plains"), opt("d", "desert")] });
    expect(formatFieldValue(choices, { kind: "tags", value: ["d", "p", "gone"] })).toBe("desert, plains");
    expect(formatFieldValue(choices, { kind: "single_choice", value: "p" })).toBe("plains");
    expect(formatFieldValue(choices, { kind: "single_choice", value: "gone" })).toBe("");
    expect(
      formatFieldValue(f("items_with_rates"), {
        kind: "items_with_rates",
        value: [{ itemId: "minecraft:iron_ingot", rate: 12000 }, { itemId: "minecraft:poppy", rate: null }],
      }),
    ).toBe(`Iron ingot — ${n(12000)}/h, Poppy`);
    expect(formatFieldValue(f("version_range"), { kind: "version_range", value: { from: "1.20", to: null } })).toBe("1.20 and newer");
    expect(formatFieldValue(f("version_range"), { kind: "version_range", value: { from: "1.20", to: "1.21.x" } })).toBe("1.20 – 1.21.x");
  });

  it("defaultRecolorName sanitizes", () => {
    expect(defaultRecolorName("Iron Farm", "Gray")).toBe("Iron Farm (Gray).litematic");
    expect(defaultRecolorName('a<b>c:d"e/f\\g|h?i*j', "Red")).toBe("a_b_c_d_e_f_g_h_i_j (Red).litematic");
    expect(defaultRecolorName("72k岩浆机v2", "Light blue")).toBe("72k岩浆机v2 (Light blue).litematic");
    expect(defaultRecolorName("Farm.  ", "My/scheme")).toBe("Farm (My_scheme).litematic");
  });

  it("formats sizes", () => {
    expect(formatSize([21, 25, 21])).toBe("21 × 25 × 21");
  });
});
