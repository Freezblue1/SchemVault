import { afterEach, describe, expect, it, vi } from "vitest";
import { loadColumns, loadRecolorDir, loadView, saveColumns, saveRecolorDir, saveView } from "./viewPrefs";

describe("viewPrefs", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    localStorage.clear();
  });

  it("defaults to the list and no extra columns", () => {
    expect(loadView()).toBe("list");
    expect(loadColumns("farm")).toEqual([]);
  });

  it("remembers the view and columns per category", () => {
    saveView("grid");
    saveColumns("farm", ["a", "b"]);
    saveColumns("tree", ["c"]);
    expect(loadView()).toBe("grid");
    expect(loadColumns("farm")).toEqual(["a", "b"]);
    expect(loadColumns("tree")).toEqual(["c"]);
  });

  it("ignores stored values it doesn't understand", () => {
    localStorage.setItem("schematic-vault.view", "cards");
    localStorage.setItem("schematic-vault.columns.farm", "{not json");
    localStorage.setItem("schematic-vault.columns.tree", JSON.stringify([1, "x", null]));
    expect(loadView()).toBe("list");
    expect(loadColumns("farm")).toEqual([]);
    expect(loadColumns("tree")).toEqual(["x"]);
  });

  it("remembers the recolor folder", () => {
    expect(loadRecolorDir()).toBeNull();
    saveRecolorDir("C:\\Out");
    expect(loadRecolorDir()).toBe("C:\\Out");
  });

  it("loadRecolorDir survives a throwing localStorage", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    expect(() => saveRecolorDir("C:\\Out")).not.toThrow();
    expect(loadRecolorDir()).toBeNull();
  });

  it("viewPrefs survives a throwing localStorage", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    expect(() => saveView("grid")).not.toThrow();
    expect(() => saveColumns("farm", ["a"])).not.toThrow();
    expect(loadView()).toBe("list");
    expect(loadColumns("farm")).toEqual([]);
  });
});
