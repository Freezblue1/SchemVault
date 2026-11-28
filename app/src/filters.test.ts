import { describe, expect, it } from "vitest";
import { activeCount, conditionFor, emptyCondition, emptyFilter, hasOperands, setCondition } from "./filters";

describe("filters", () => {
  it("an empty filter has nothing active", () => {
    expect(activeCount(emptyFilter())).toBe(0);
  });

  it("counts search, compatible-with, builtins and conditions but not the category", () => {
    const f = emptyFilter();
    f.category = "some-category";
    f.search = "iron";
    f.compatibleWith = "1.21";
    f.builtins.favorite = true;
    f.builtins.sizeX = { min: 10, max: null };
    f.conditions = [{ ...emptyCondition("a"), options: ["x"] }, emptyCondition("b")];
    expect(activeCount(f)).toBe(5);
  });

  it("blank search doesn't count", () => {
    expect(activeCount({ ...emptyFilter(), search: "   " })).toBe(0);
  });

  it("setCondition adds, replaces by field and removes when empty", () => {
    let f = setCondition(emptyFilter(), { ...emptyCondition("a"), boolean: true });
    expect(f.conditions).toHaveLength(1);
    f = setCondition(f, { ...emptyCondition("a"), boolean: false });
    expect(f.conditions).toHaveLength(1);
    expect(conditionFor(f, "a")?.boolean).toBe(false);
    f = setCondition(f, emptyCondition("a"));
    expect(f.conditions).toHaveLength(0);
    expect(conditionFor(f, "a")).toBeUndefined();
  });

  it("setCondition doesn't mutate its input", () => {
    const f = emptyFilter();
    setCondition(f, { ...emptyCondition("a"), text: "x" });
    expect(f.conditions).toHaveLength(0);
  });

  it("hasOperands checks every operand", () => {
    expect(hasOperands(emptyCondition("a"))).toBe(false);
    expect(hasOperands({ ...emptyCondition("a"), text: "  " })).toBe(false);
    expect(hasOperands({ ...emptyCondition("a"), range: { min: null, max: null } })).toBe(false);
    expect(hasOperands({ ...emptyCondition("a"), range: { min: 0, max: null } })).toBe(true);
    expect(hasOperands({ ...emptyCondition("a"), minRate: 5 })).toBe(true);
    expect(hasOperands({ ...emptyCondition("a"), items: ["minecraft:stone"] })).toBe(true);
  });
});
