import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Scheme } from "../api/vault";

const gray: Scheme = {
  key: "builtin:gray",
  name: "Gray",
  builtin: true,
  lines: [
    { source: "glass", target: "gray_stained_glass", fallback: null },
    { source: "smooth_stone_slab", target: "gray_concrete_slab", fallback: "deepslate_brick_slab" },
  ],
};
const mine: Scheme = {
  key: "u1",
  name: "My teal",
  builtin: false,
  lines: [
    { source: "smooth_stone_slab", target: "cyan_concrete_slab", fallback: null },
    { source: "glass_pane", target: "old_block", fallback: "prismarine_slab" },
  ],
};

vi.mock("../api/vault", () => ({
  listColorSchemes: vi.fn(async () => [gray, mine]),
  createColorScheme: vi.fn(async (name: string) => ({ key: "u2", name, builtin: false, lines: [] })),
  renameColorScheme: vi.fn(async () => {}),
  duplicateColorScheme: vi.fn(async () => ({ ...gray, key: "u3", name: "Gray copy", builtin: false })),
  deleteColorScheme: vi.fn(async () => {}),
  setSchemeLines: vi.fn(async () => {}),
  unknownBlocks: vi.fn(async (ids: string[]) => ids.filter((i) => i === "old_block")),
  searchBlocks: vi.fn(async (q: string) =>
    [
      { id: "glass", name: "Glass" },
      { id: "cyan_stained_glass", name: "Cyan Stained Glass" },
      { id: "prismarine_slab", name: "Prismarine Slab" },
    ].filter((b) => b.name.toLowerCase().includes(q.toLowerCase())),
  ),
}));

import * as api from "../api/vault";
import { SchemesEditor } from "./SchemesEditor";

function renderIt() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <SchemesEditor />
    </QueryClientProvider>,
  );
}

async function pick(user: ReturnType<typeof userEvent.setup>, label: string, text: string, option: RegExp) {
  await user.type(screen.getByLabelText(label), text);
  await user.click(await screen.findByRole("button", { name: option }));
}

describe("SchemesEditor", () => {
  beforeEach(() => vi.clearAllMocks());

  it("lists builtins read-only with duplicate", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Gray" }));
    const lines = screen.getByRole("list", { name: "Lines of Gray" });
    expect(within(lines).getByText("Gray stained glass")).toBeInTheDocument();
    expect(within(lines).getByText("Deepslate brick slab")).toBeInTheDocument();
    expect(within(lines).queryByRole("button", { name: /Remove/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Duplicate Gray" }));
    expect(api.duplicateColorScheme).toHaveBeenCalledWith("builtin:gray");
  });

  it("creates and renames a scheme", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.type(await screen.findByLabelText("New scheme name"), "Sunset{Enter}");
    expect(api.createColorScheme).toHaveBeenCalledWith("Sunset");
    await user.click(await screen.findByRole("button", { name: "My teal" }));
    const name = screen.getByLabelText("Scheme name");
    await user.clear(name);
    await user.type(name, "Teal{Enter}");
    expect(api.renameColorScheme).toHaveBeenCalledWith("u1", "Teal");
  });

  it("adds a line with block search", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "My teal" }));
    await pick(user, "New line: block to replace", "glass", /^Glass/);
    await pick(user, "New line: replace with", "cyan", /Cyan Stained Glass/);
    expect(api.setSchemeLines).toHaveBeenCalledWith("u1", [...mine.lines, { source: "glass", target: "cyan_stained_glass", fallback: null }]);
  });

  it("sets and clears a fallback", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "My teal" }));
    await user.click(screen.getByRole("button", { name: "Set fallback for Smooth stone slab" }));
    await pick(user, "Fallback for Smooth stone slab", "prism", /Prismarine Slab/);
    expect(api.setSchemeLines).toHaveBeenLastCalledWith("u1", [{ ...mine.lines[0], fallback: "prismarine_slab" }, mine.lines[1]]);
    await user.click(screen.getByRole("button", { name: "Clear fallback of Glass pane" }));
    expect(api.setSchemeLines).toHaveBeenLastCalledWith("u1", [mine.lines[0], { ...mine.lines[1], fallback: null }]);
  });

  it("removes a line and marks blocks missing from 26.3", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "My teal" }));
    expect(await screen.findByText("Not in 26.3")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Remove line for Glass pane" }));
    expect(api.setSchemeLines).toHaveBeenCalledWith("u1", [mine.lines[0]]);
  });

  it("deletes after confirm", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "My teal" }));
    await user.click(screen.getByRole("button", { name: "Delete My teal" }));
    expect(api.deleteColorScheme).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Delete scheme" }));
    expect(api.deleteColorScheme).toHaveBeenCalledWith("u1");
  });
});
