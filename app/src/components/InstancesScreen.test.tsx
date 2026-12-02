import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Instance, InstancesList } from "../api/vault";

const inst = (over: Partial<Instance>): Instance => ({
  name: "Pack",
  path: "C:\\cf\\Instances\\Pack",
  gameVersion: "26.2",
  loader: "fabric",
  litematica: "0.28.3",
  malilib: "0.29.6",
  companion: null,
  status: "notInstalled",
  bundledVersion: "1.0.0",
  ...over,
});

let list: InstancesList;

vi.mock("../api/vault", () => ({
  listInstances: vi.fn(async () => list),
  installMod: vi.fn(async (path: string) => {
    const i = list.instances.find((x) => x.path === path)!;
    const done = { ...i, companion: "1.0.0", status: "upToDate" as const };
    list = { ...list, instances: list.instances.map((x) => (x.path === path ? done : x)) };
    return done;
  }),
  openPath: vi.fn(async () => {}),
}));

import * as api from "../api/vault";
import { InstancesScreen } from "./InstancesScreen";

function renderIt() {
  const onClose = vi.fn();
  const onOpenSettings = vi.fn();
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <InstancesScreen onClose={onClose} onOpenSettings={onOpenSettings} />
    </QueryClientProvider>,
  );
  return { onClose, onOpenSettings };
}

const row = async (name: string) => within((await screen.findByText(name)).closest("tr")!);

describe("InstancesScreen", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    list = {
      dir: "C:\\cf\\Instances",
      exists: true,
      bundledVersion: "1.0.0",
      instances: [
        inst({ name: "Fresh", path: "C:\\cf\\Instances\\Fresh" }),
        inst({ name: "Current", path: "C:\\cf\\Instances\\Current", companion: "1.0.0", status: "upToDate" }),
        inst({ name: "Older", path: "C:\\cf\\Instances\\Older", gameVersion: "26.3", companion: "0.5.0", status: "updateAvailable" }),
        inst({ name: "Odd version", path: "C:\\cf\\Instances\\Odd", gameVersion: "1.21.10", status: "noBuild", bundledVersion: null }),
        inst({ name: "Forge pack", path: "C:\\cf\\Instances\\Forge", loader: "forge", status: "notFabric", bundledVersion: null, litematica: null }),
        inst({ name: "No Litematica", path: "C:\\cf\\Instances\\NoLite", litematica: null, malilib: null }),
        inst({ name: "Ahead", path: "C:\\cf\\Instances\\Ahead", companion: "1.2.0", status: "newerInstalled" }),
      ],
    };
  });

  it("lists instances with statuses", async () => {
    renderIt();
    expect(await screen.findByText("C:\\cf\\Instances")).toBeInTheDocument();
    expect((await row("Fresh")).getByText("Not installed")).toBeInTheDocument();
    expect((await row("Current")).getByText("Up to date")).toBeInTheDocument();
    const older = await row("Older");
    expect(older.getByText("Update available")).toBeInTheDocument();
    expect(older.getByText("0.5.0")).toBeInTheDocument();
    expect(older.getByText("26.3, Fabric")).toBeInTheDocument();
    expect((await row("Odd version")).getByText("No build for 1.21.10")).toBeInTheDocument();
    expect((await row("Forge pack")).getByText("Not a Fabric instance")).toBeInTheDocument();
    expect((await row("Forge pack")).getByText("26.2, Forge")).toBeInTheDocument();
  });

  it("install calls the command and refreshes", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click((await row("Fresh")).getByRole("button", { name: "Install 1.0.0" }));
    expect(api.installMod).toHaveBeenCalledWith("C:\\cf\\Instances\\Fresh");
    expect(await screen.findByText("Installed the Schematic Vault mod 1.0.0 in Fresh.")).toBeInTheDocument();
    expect((await row("Fresh")).getByText("Up to date")).toBeInTheDocument();
    expect(api.listInstances).toHaveBeenCalledTimes(2);

    await user.click((await row("Older")).getByRole("button", { name: "Update to 1.0.0" }));
    expect(api.installMod).toHaveBeenCalledWith("C:\\cf\\Instances\\Older");
  });

  it("shows an install error", async () => {
    vi.mocked(api.installMod).mockRejectedValueOnce("The mod couldn't be installed: locked.");
    const user = userEvent.setup();
    renderIt();
    await user.click((await row("Fresh")).getByRole("button", { name: "Install 1.0.0" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The mod couldn't be installed: locked.");
  });

  it("a newer installed mod is never replaced", async () => {
    renderIt();
    const r = await row("Ahead");
    expect(r.getByText("Newer than this app's build (1.0.0)")).toBeInTheDocument();
    expect(r.queryByRole("button", { name: /Install|Update/ })).toBeNull();
  });

  it("no button for no build or not Fabric", async () => {
    renderIt();
    expect((await row("Odd version")).queryByRole("button", { name: /Install|Update/ })).toBeNull();
    expect((await row("Forge pack")).queryByRole("button", { name: /Install|Update/ })).toBeNull();
    expect((await row("Current")).queryByRole("button", { name: /Install|Update/ })).toBeNull();
  });

  it("warns when Litematica is missing", async () => {
    renderIt();
    const r = await row("No Litematica");
    expect(r.getByText(/Litematica isn't installed/)).toBeInTheDocument();
    expect(r.getByRole("button", { name: "Install 1.0.0" })).toBeInTheDocument();
    // Not for instances that can't take the mod anyway.
    expect((await row("Forge pack")).queryByText(/Litematica isn't installed/)).toBeNull();
  });

  it("opens an instance folder", async () => {
    const user = userEvent.setup();
    renderIt();
    await user.click((await row("Fresh")).getByRole("button", { name: "Open folder" }));
    expect(api.openPath).toHaveBeenCalledWith("C:\\cf\\Instances\\Fresh");
  });

  it("empty folder message", async () => {
    list = { dir: "C:\\cf\\Instances", exists: true, bundledVersion: "1.0.0", instances: [] };
    const user = userEvent.setup();
    const { onOpenSettings } = renderIt();
    expect(await screen.findByText("No CurseForge instances found in C:\\cf\\Instances.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Change folder in Settings" }));
    expect(onOpenSettings).toHaveBeenCalled();
  });

  it("missing folder message", async () => {
    list = { dir: "D:\\Nowhere", exists: false, bundledVersion: "1.0.0", instances: [] };
    renderIt();
    expect(await screen.findByText("There's no folder at D:\\Nowhere.")).toBeInTheDocument();
  });

  it("refresh and back", async () => {
    const user = userEvent.setup();
    const { onClose } = renderIt();
    await screen.findByText("Fresh");
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    expect(api.listInstances).toHaveBeenCalledTimes(2);
    await user.click(screen.getByRole("button", { name: "Back to library" }));
    expect(onClose).toHaveBeenCalled();
  });
});
