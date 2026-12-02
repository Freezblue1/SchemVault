import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Settings } from "../api/vault";

let settings: Settings;

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
  save: vi.fn(),
}));

vi.mock("../api/vault", () => ({
  getSettings: vi.fn(async () => settings),
  setInstancesDir: vi.fn(async (path: string | null) => (settings = { ...settings, instancesDir: path })),
  setApiEnabled: vi.fn(async (enabled: boolean) => (settings = { ...settings, apiEnabled: enabled, apiRunning: enabled })),
  appInfo: vi.fn(async () => ({ version: "1.0.0", dataDir: "C:\\Data\\vault", backupsDir: "C:\\Data\\vault\\backups" })),
  openPath: vi.fn(async () => {}),
  exportBackup: vi.fn(async () => ({ format: 1, appVersion: "1.0.0", createdAt: "2026-12-01T10:00:00.000Z", schematicCount: 12, fileCount: 12 })),
  inspectBackup: vi.fn(async () => ({
    token: "t1",
    manifest: { format: 1, appVersion: "0.9.0", createdAt: "2026-11-20T08:00:00.000Z", schematicCount: 30, fileCount: 30 },
    schematicCount: 30,
    currentCount: 12,
  })),
  restoreBackup: vi.fn(async () => ({ safetyBackup: "C:\\Data\\vault\\backups\\before-restore-2026-12-01-101500.zip", schematicCount: 30 })),
  cancelRestore: vi.fn(async () => {}),
}));

import * as dialog from "@tauri-apps/plugin-dialog";
import * as api from "../api/vault";
import { SettingsScreen } from "./SettingsScreen";

function renderIt() {
  const onClose = vi.fn();
  const onRestored = vi.fn();
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <SettingsScreen onClose={onClose} onRestored={onRestored} />
    </QueryClientProvider>,
  );
  return { onClose, onRestored };
}

describe("SettingsScreen", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    settings = { instancesDir: null, defaultInstancesDir: "C:\\Users\\me\\curseforge\\minecraft\\Instances", apiEnabled: true, apiRunning: true };
  });

  it("toggles the API", async () => {
    const user = userEvent.setup();
    renderIt();
    expect(await screen.findByText("Running")).toBeInTheDocument();
    const box = screen.getByRole("checkbox", { name: /Let the companion mod connect/ });
    expect(box).toBeChecked();
    await user.click(box);
    expect(api.setApiEnabled).toHaveBeenCalledWith(false);
    expect(await screen.findByText("Off")).toBeInTheDocument();
    expect(box).not.toBeChecked();
  });

  it("changes and resets the instances folder", async () => {
    vi.mocked(dialog.open).mockResolvedValueOnce("D:\\Games\\Instances");
    const user = userEvent.setup();
    renderIt();
    expect(await screen.findByText("C:\\Users\\me\\curseforge\\minecraft\\Instances (default)")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Use default" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    expect(dialog.open).toHaveBeenCalledWith(expect.objectContaining({ directory: true }));
    expect(api.setInstancesDir).toHaveBeenCalledWith("D:\\Games\\Instances");
    expect(await screen.findByText("D:\\Games\\Instances")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Use default" }));
    expect(api.setInstancesDir).toHaveBeenLastCalledWith(null);
    expect(await screen.findByText(/\(default\)$/)).toBeInTheDocument();
  });

  it("exports a backup", async () => {
    vi.mocked(dialog.save).mockResolvedValueOnce("C:\\Backups\\mine.zip");
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Export backup…" }));
    expect(dialog.save).toHaveBeenCalledWith(
      expect.objectContaining({ defaultPath: expect.stringMatching(/^Schematic Vault backup \d{4}-\d{2}-\d{2}\.zip$/) }),
    );
    expect(api.exportBackup).toHaveBeenCalledWith("C:\\Backups\\mine.zip");
    expect(await screen.findByText("Saved a backup of 12 schematics to C:\\Backups\\mine.zip.")).toBeInTheDocument();
  });

  it("cancelling the save dialog does nothing", async () => {
    vi.mocked(dialog.save).mockResolvedValueOnce(null);
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Export backup…" }));
    expect(api.exportBackup).not.toHaveBeenCalled();
  });

  it("import asks before replacing and restores", async () => {
    vi.mocked(dialog.open).mockResolvedValueOnce("C:\\Backups\\old.zip");
    const user = userEvent.setup();
    const { onRestored } = renderIt();
    await user.click(await screen.findByRole("button", { name: "Import backup…" }));
    expect(api.inspectBackup).toHaveBeenCalledWith("C:\\Backups\\old.zip");
    const confirm = await screen.findByRole("alertdialog", { name: "Replace library" });
    expect(confirm).toHaveTextContent(
      "Replace your library (12 schematics) with this backup (30 schematics, from 2026-11-20)? Your current library is saved first.",
    );
    expect(api.restoreBackup).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Replace library" }));
    expect(api.restoreBackup).toHaveBeenCalledWith("t1");
    expect(
      await screen.findByText("Restored 30 schematics. Your previous library was saved to C:\\Data\\vault\\backups\\before-restore-2026-12-01-101500.zip."),
    ).toBeInTheDocument();
    expect(onRestored).toHaveBeenCalled();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("cancelling an import discards it", async () => {
    vi.mocked(dialog.open).mockResolvedValueOnce("C:\\Backups\\old.zip");
    const user = userEvent.setup();
    const { onRestored } = renderIt();
    await user.click(await screen.findByRole("button", { name: "Import backup…" }));
    await screen.findByRole("alertdialog");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(api.cancelRestore).toHaveBeenCalledWith("t1");
    expect(api.restoreBackup).not.toHaveBeenCalled();
    expect(onRestored).not.toHaveBeenCalled();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("shows why a backup can't be imported", async () => {
    vi.mocked(dialog.open).mockResolvedValueOnce("C:\\Backups\\new.zip");
    vi.mocked(api.inspectBackup).mockRejectedValueOnce("This backup was made by a newer version of Schematic Vault (backup format 2).");
    const user = userEvent.setup();
    renderIt();
    await user.click(await screen.findByRole("button", { name: "Import backup…" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("newer version of Schematic Vault");
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("shows the version and opens folders", async () => {
    const user = userEvent.setup();
    const { onClose } = renderIt();
    expect(await screen.findByText("1.0.0")).toBeInTheDocument();
    expect(screen.getByText("C:\\Data\\vault")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Open backups folder" }));
    expect(api.openPath).toHaveBeenCalledWith("C:\\Data\\vault\\backups");
    await user.click(screen.getByRole("button", { name: "Open data folder" }));
    expect(api.openPath).toHaveBeenCalledWith("C:\\Data\\vault");
    await user.click(screen.getByRole("button", { name: "Back to library" }));
    expect(onClose).toHaveBeenCalled();
  });
});
