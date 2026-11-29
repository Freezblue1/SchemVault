import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ItemIcon } from "./ItemIcon";

describe("ItemIcon", () => {
  it("renders image for item", () => {
    const { container } = render(<ItemIcon itemId="minecraft:iron_ingot" size={24} />);
    const img = container.querySelector("img")!;
    expect(img).toHaveAttribute("src", "icon://localhost/minecraft%3Airon_ingot");
    expect(img).toHaveAttribute("alt", "");
    expect(img).toHaveAttribute("width", "24");
  });

  it("falls back to letter on error", () => {
    const { container } = render(<ItemIcon itemId="minecraft:chest" />);
    fireEvent.error(container.querySelector("img")!);
    expect(container.querySelector("img")).toBeNull();
    expect(screen.getByText("C")).toBeInTheDocument();
  });

  it("tries again for a different item", () => {
    const { container, rerender } = render(<ItemIcon itemId="minecraft:chest" />);
    fireEvent.error(container.querySelector("img")!);
    rerender(<ItemIcon itemId="minecraft:stone" />);
    expect(container.querySelector("img")).toHaveAttribute("src", "icon://localhost/minecraft%3Astone");
  });
});
