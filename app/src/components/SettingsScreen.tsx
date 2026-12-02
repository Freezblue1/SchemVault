import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  appInfo,
  cancelRestore,
  exportBackup,
  getSettings,
  inspectBackup,
  openPath,
  restoreBackup,
  setApiEnabled,
  setInstancesDir,
  type RestorePreview,
  type Settings,
} from "../api/vault";

const schematics = (n: number) => `${n.toLocaleString()} ${n === 1 ? "schematic" : "schematics"}`;

function today(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function SettingsScreen({ onClose, onRestored }: { onClose: () => void; onRestored: () => void }) {
  const queryClient = useQueryClient();
  const { data: settings } = useQuery({ queryKey: ["settings"], queryFn: getSettings });
  const { data: info } = useQuery({ queryKey: ["appInfo"], queryFn: appInfo, staleTime: Infinity });
  const [message, setMessage] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [working, setWorking] = useState(false);
  const [pending, setPending] = useState<RestorePreview | null>(null);

  /** Runs one action, showing its result or error. */
  async function run(action: () => Promise<string | null>) {
    setMessage(null);
    setFailure(null);
    setWorking(true);
    try {
      const done = await action();
      if (done) setMessage(done);
    } catch (e) {
      setFailure(String(e));
    } finally {
      setWorking(false);
    }
  }

  const store = (s: Settings) => queryClient.setQueryData(["settings"], s);

  const chooseFolder = () =>
    run(async () => {
      const picked = await open({ directory: true, title: "Choose the CurseForge instances folder" });
      if (typeof picked !== "string") return null;
      store(await setInstancesDir(picked));
      await queryClient.invalidateQueries({ queryKey: ["instances"] });
      return null;
    });

  const useDefaultFolder = () =>
    run(async () => {
      store(await setInstancesDir(null));
      await queryClient.invalidateQueries({ queryKey: ["instances"] });
      return null;
    });

  const toggleApi = (enabled: boolean) =>
    run(async () => {
      store(await setApiEnabled(enabled));
      return null;
    });

  const exportIt = () =>
    run(async () => {
      const path = await save({
        title: "Export a backup",
        defaultPath: `Schematic Vault backup ${today()}.zip`,
        filters: [{ name: "Zip archive", extensions: ["zip"] }],
      });
      if (!path) return null;
      const manifest = await exportBackup(path);
      return `Saved a backup of ${schematics(manifest.schematicCount)} to ${path}.`;
    });

  const importIt = () =>
    run(async () => {
      const path = await open({ title: "Import a backup", filters: [{ name: "Schematic Vault backup", extensions: ["zip"] }] });
      if (typeof path !== "string") return null;
      setPending(await inspectBackup(path));
      return null;
    });

  const cancelImport = () => {
    if (pending) void cancelRestore(pending.token);
    setPending(null);
  };

  const confirmImport = () =>
    run(async () => {
      if (!pending) return null;
      const token = pending.token;
      setPending(null);
      const result = await restoreBackup(token);
      onRestored();
      return `Restored ${schematics(result.schematicCount)}. Your previous library was saved to ${result.safetyBackup}.`;
    });

  const folder = settings
    ? settings.instancesDir ?? (settings.defaultInstancesDir ? `${settings.defaultInstancesDir} (default)` : "Not set")
    : "";

  return (
    <div className="manage">
      <header className="manage-head">
        <button type="button" onClick={onClose}>
          Back to library
        </button>
        <h2>Settings</h2>
      </header>
      <div className="settings">
        {message && (
          <p className="notice" role="status">
            {message}
          </p>
        )}
        {failure && (
          <p className="error-text" role="alert">
            {failure}
          </p>
        )}

        <section className="settings-section" aria-labelledby="set-cf">
          <h3 id="set-cf">CurseForge instances folder</h3>
          <p className="break settings-value">{folder}</p>
          <div className="settings-buttons">
            <button type="button" onClick={() => void chooseFolder()} disabled={working}>
              Choose folder…
            </button>
            <button type="button" onClick={() => void useDefaultFolder()} disabled={working || !settings?.instancesDir}>
              Use default
            </button>
          </div>
        </section>

        <section className="settings-section" aria-labelledby="set-api">
          <h3 id="set-api">Companion mod connection</h3>
          <label className="filter-check">
            <input
              type="checkbox"
              checked={!!settings?.apiEnabled}
              disabled={!settings || working}
              onChange={(e) => void toggleApi(e.target.checked)}
            />
            Let the companion mod connect to this app
          </label>
          <p className="muted">
            The mod reads your library through a connection that only programs on this computer can use. Turn it off if
            you don't use the mod.
          </p>
          {settings && <p className={settings.apiRunning ? "api-on" : "muted"}>{settings.apiRunning ? "Running" : "Off"}</p>}
        </section>

        <section className="settings-section" aria-labelledby="set-backup">
          <h3 id="set-backup">Backup</h3>
          <p className="muted">
            A backup holds every schematic, its details and your categories, fields and color schemes. Importing one
            replaces your library; the current one is saved to the backups folder first.
          </p>
          <div className="settings-buttons">
            <button type="button" onClick={() => void exportIt()} disabled={working}>
              Export backup…
            </button>
            <button type="button" onClick={() => void importIt()} disabled={working || !!pending}>
              Import backup…
            </button>
            {info && (
              <button type="button" onClick={() => void openPath(info.backupsDir)}>
                Open backups folder
              </button>
            )}
          </div>
          {pending && (
            <div className="confirm-box" role="alertdialog" aria-label="Replace library">
              <p>
                Replace your library ({schematics(pending.currentCount)}) with this backup ({schematics(pending.schematicCount)},
                from {pending.manifest.createdAt.slice(0, 10)})? Your current library is saved first.
              </p>
              <div className="row-actions">
                <button type="button" onClick={cancelImport}>
                  Cancel
                </button>
                <button type="button" className="danger" onClick={() => void confirmImport()}>
                  Replace library
                </button>
              </div>
            </div>
          )}
          {working && <p className="muted">Working…</p>}
        </section>

        <section className="settings-section" aria-labelledby="set-about">
          <h3 id="set-about">About</h3>
          <dl className="settings-about">
            <dt>Version</dt>
            <dd>{info?.version ?? ""}</dd>
            <dt>Data folder</dt>
            <dd>
              <span className="break">{info?.dataDir ?? ""}</span>
              {info && (
                <button type="button" className="link-button" onClick={() => void openPath(info.dataDir)}>
                  Open data folder
                </button>
              )}
            </dd>
          </dl>
        </section>
      </div>
    </div>
  );
}
