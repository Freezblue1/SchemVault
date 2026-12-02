import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { installMod, listInstances, openPath, type Instance, type Loader } from "../api/vault";

const LOADERS: Record<Loader, string> = {
  fabric: "Fabric",
  quilt: "Quilt",
  forge: "Forge",
  neoForge: "NeoForge",
  vanilla: "Vanilla",
  other: "Other loader",
};

function statusText(i: Instance): string {
  switch (i.status) {
    case "notFabric":
      return "Not a Fabric instance";
    case "noBuild":
      return `No build for ${i.gameVersion}`;
    case "upToDate":
      return "Up to date";
    case "updateAvailable":
      return "Update available";
    case "newerInstalled":
      return `Newer than this app's build (${i.bundledVersion})`;
    case "notInstalled":
      return "Not installed";
  }
}

/** Install or Update, when the app has a build for this instance. */
function actionLabel(i: Instance): string | null {
  if (!i.bundledVersion) return null;
  if (i.status === "notInstalled") return `Install ${i.bundledVersion}`;
  if (i.status === "updateAvailable") return `Update to ${i.bundledVersion}`;
  return null;
}

export function InstancesScreen({ onClose, onOpenSettings }: { onClose: () => void; onOpenSettings: () => void }) {
  const { data, error, isPending, refetch, isFetching } = useQuery({ queryKey: ["instances"], queryFn: listInstances });
  const [busy, setBusy] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  async function install(i: Instance) {
    setBusy(i.path);
    setNotice(null);
    setFailure(null);
    try {
      const done = await installMod(i.path);
      setNotice(`Installed the Schematic Vault mod ${done.companion ?? i.bundledVersion} in ${i.name}.`);
      await refetch();
    } catch (e) {
      setFailure(String(e));
    } finally {
      setBusy(null);
    }
  }

  const instances = data?.instances ?? [];
  const changeFolder = (
    <button type="button" className="link-button" onClick={onOpenSettings}>
      Change folder in Settings
    </button>
  );

  return (
    <div className="manage">
      <header className="manage-head">
        <button type="button" onClick={onClose}>
          Back to library
        </button>
        <h2>CurseForge instances</h2>
        <button type="button" className="head-right" onClick={() => void refetch()} disabled={isFetching}>
          Refresh
        </button>
      </header>
      <div className="instances">
        {data?.dir && (
          <p className="instances-folder">
            <span className="muted">Instances folder</span> <span className="break">{data.dir}</span> {changeFolder}
          </p>
        )}
        {notice && (
          <p className="notice" role="status">
            {notice}
          </p>
        )}
        {failure && (
          <p className="error-text" role="alert">
            {failure}
          </p>
        )}
        {data && !data.bundledVersion && (
          <p className="notice">This copy of the app has no builds of the companion mod, so it can't install it.</p>
        )}
        {error ? (
          <p className="error-text" role="alert">
            {String(error)}
          </p>
        ) : isPending ? null : !data?.dir ? (
          <div className="empty">
            <p>No instances folder is set.</p>
            {changeFolder}
          </div>
        ) : !data.exists ? (
          <div className="empty">
            <p>There's no folder at {data.dir}.</p>
          </div>
        ) : instances.length === 0 ? (
          <div className="empty">
            <p>No CurseForge instances found in {data.dir}.</p>
          </div>
        ) : (
          <table className="instances-table">
            <thead>
              <tr>
                <th>Instance</th>
                <th>Minecraft</th>
                <th>Litematica</th>
                <th>Companion mod</th>
                <th>Status</th>
                <th>
                  <span className="sr-only">Actions</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {instances.map((i) => {
                const action = actionLabel(i);
                const canTake = i.status !== "notFabric" && i.status !== "noBuild";
                return (
                  <tr key={i.path}>
                    <th scope="row">
                      {i.name}
                      {canTake && !i.litematica && (
                        <span className="instance-warning">
                          Litematica isn't installed. Add it too, or the game won't start with the companion mod.
                        </span>
                      )}
                    </th>
                    <td>{`${i.gameVersion}, ${LOADERS[i.loader]}`}</td>
                    <td>{i.litematica ?? <span className="muted">Missing</span>}</td>
                    <td>{i.companion ?? <span className="muted">–</span>}</td>
                    <td className={`instance-status status-${i.status}`}>{statusText(i)}</td>
                    <td className="row-actions">
                      {action && (
                        <button type="button" className="primary" disabled={busy !== null} onClick={() => void install(i)}>
                          {busy === i.path ? "Installing…" : action}
                        </button>
                      )}
                      <button type="button" onClick={() => void openPath(i.path)}>
                        Open folder
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
