import { describe, expect, it } from "vitest";
import { iconUrl, previewUrl } from "./images";

describe("image addresses", () => {
  it("encode the item id for the icon scheme", () => {
    expect(iconUrl("minecraft:iron_ingot")).toBe("icon://localhost/minecraft%3Airon_ingot");
  });

  it("use the preview scheme for schematic ids", () => {
    expect(previewUrl("abc")).toBe("preview://localhost/abc");
  });
});
