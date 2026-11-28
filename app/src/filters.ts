// Helpers for building filter definitions in the UI. Pure functions: they never mutate their input.
import type { Builtins, Condition, FilterDefinition, Range } from "./api/vault";

export const emptyRange = (): Range => ({ min: null, max: null });

export const emptyBuiltins = (): Builtins => ({
  favorite: null,
  sizeX: emptyRange(),
  sizeY: emptyRange(),
  sizeZ: emptyRange(),
  blockCount: emptyRange(),
  madeIn: null,
});

export const emptyFilter = (): FilterDefinition => ({
  category: null,
  search: "",
  compatibleWith: null,
  builtins: emptyBuiltins(),
  conditions: [],
});

export const emptyCondition = (fieldId: string): Condition => ({
  fieldId,
  text: null,
  range: null,
  boolean: null,
  options: [],
  items: [],
  minRate: null,
});

const rangeSet = (r: Range | null | undefined) => !!r && (r.min != null || r.max != null);

export function hasOperands(c: Condition): boolean {
  return (
    !!c.text?.trim() ||
    rangeSet(c.range) ||
    c.boolean != null ||
    c.options.length > 0 ||
    c.items.length > 0 ||
    c.minRate != null
  );
}

/** Number of active filters, for the "Clear (n)" link. The category isn't counted. */
export function activeCount(f: FilterDefinition): number {
  const b = f.builtins;
  return (
    (f.search.trim() ? 1 : 0) +
    (f.compatibleWith ? 1 : 0) +
    (b.favorite != null ? 1 : 0) +
    [b.sizeX, b.sizeY, b.sizeZ, b.blockCount].filter(rangeSet).length +
    (b.madeIn && (b.madeIn.from || b.madeIn.to) ? 1 : 0) +
    f.conditions.filter(hasOperands).length
  );
}

export const conditionFor = (f: FilterDefinition, fieldId: string): Condition | undefined =>
  f.conditions.find((c) => c.fieldId === fieldId);

/** Replaces the condition for `c.fieldId`, or removes it when it has no operands. */
export function setCondition(f: FilterDefinition, c: Condition): FilterDefinition {
  const others = f.conditions.filter((x) => x.fieldId !== c.fieldId);
  return { ...f, conditions: hasOperands(c) ? [...others, c] : others };
}
