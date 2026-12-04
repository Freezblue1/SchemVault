import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  getProtectedBlocks,
  listColorSchemes,
  planRecolor,
  saveRecolor,
  saveRecolorParts,
  setProtectedBlocks,
  type LineOutcome,
  type RecolorPlan,
  type RecolorWarning,
  type Scheme,
} from "../api/vault";
import { defaultRecolorName, itemLabel } from "../format";
import { loadRecolorDir, saveRecolorDir } from "../viewPrefs";
import { swatchOf } from "../schemeColors";
import { ItemIcon } from "./ItemIcon";

const label = (id: string) => itemLabel(id.includes(":") ? id : `minecraft:${id}`);

function outcomeText(o: LineOutcome, tableVersion: string): string {
  switch (o.kind) {
    case "replaced":
      return `→ ${label(o.target)}`;
    case "fallback":
      return `→ ${label(o.target)}, the fallback for this version`;
    case "keptMissing":
      return `Kept: ${label(o.target)} doesn't exist in ${tableVersion}`;
    case "protected":
      return "Kept for this farm";
    case "notPresent":
      return "";
  }
}

function warningText(w: RecolorWarning): string {
  if (w.kind === "notChecked") return `${label(w.block)} isn't in the warning list, so this swap wasn't checked.`;
  switch (w.what) {
    case "blastResistance":
      return `blast resistance goes from ${w.from} to ${w.to}, which matters for TNT-powered farms.`;
    case "spawning":
      return w.to === "yes" ? "mobs can spawn on it now." : "mobs can no longer spawn on it.";
    case "transparency":
      return w.to === "yes" ? "light now passes through it." : "it now blocks light.";
    case "light":
      return `light level goes from ${w.from} to ${w.to}.`;
    case "slipperiness":
      return w.to === "yes" ? "it becomes slippery." : "it stops being slippery.";
  }
}

const TABLE_NOTES = {
  unknownVersion: "This file doesn't record its Minecraft version, so blocks were checked against 1.17.",
  olderThanTables: "This file is older than 1.17, so blocks were checked against 1.17.",
};

function Materials({ plan }: { plan: RecolorPlan }) {
  const ids = [...new Set([...Object.keys(plan.before), ...Object.keys(plan.after)])].sort(
    (a, b) => (plan.after[b] ?? plan.before[b] ?? 0) - (plan.after[a] ?? plan.before[a] ?? 0) || a.localeCompare(b),
  );
  return (
    <table className="recolor-materials" aria-label="Materials">
      <thead>
        <tr>
          <th>Item</th>
          <th className="num">Before</th>
          <th className="num">After</th>
        </tr>
      </thead>
      <tbody>
        {ids.map((id) => {
          const before = plan.before[id] ?? 0;
          const after = plan.after[id] ?? 0;
          return (
            <tr key={id} className={before !== after ? "changed" : undefined}>
              <td className="with-icon">
                <ItemIcon itemId={id} />
                <span>{itemLabel(id)}</span>
              </td>
              <td className="num">{before ? before.toLocaleString() : "–"}</td>
              <td className="num">{after ? after.toLocaleString() : "–"}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

interface Props {
  schematicId: string;
  schematicName: string;
  /** Farms with several parts save one file per part into a folder. */
  partCount?: number;
  onClose: () => void;
}

export function RecolorDialog({ schematicId, schematicName, partCount = 1, onClose }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (!d || d.open) return;
    if (typeof d.showModal === "function") d.showModal();
    else d.setAttribute("open", "");
  }, []);

  const queryClient = useQueryClient();
  const [scheme, setScheme] = useState<Scheme | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { data: schemes = [] } = useQuery({ queryKey: ["color-schemes"], queryFn: listColorSchemes });
  const { data: kept = [] } = useQuery({
    queryKey: ["protected", schematicId],
    queryFn: () => getProtectedBlocks(schematicId),
  });
  const plan = useQuery({
    queryKey: ["recolor-plan", schematicId, scheme?.key ?? null, kept],
    queryFn: () => planRecolor(schematicId, scheme!.key),
    enabled: !!scheme,
  });

  async function toggleKeep(source: string, keep: boolean) {
    const next = keep ? [...kept.filter((b) => b !== source), source] : kept.filter((b) => b !== source);
    await setProtectedBlocks(schematicId, next);
    await queryClient.invalidateQueries({ queryKey: ["protected", schematicId] });
  }

  async function saveParts() {
    if (!scheme) return;
    const dir = loadRecolorDir();
    const folder = await open({ directory: true, title: "Choose a folder for the recolored parts", defaultPath: dir ?? undefined });
    if (typeof folder !== "string") return;
    setBusy(true);
    setStatus(null);
    try {
      const { files } = await saveRecolorParts(schematicId, scheme.key, folder);
      saveRecolorDir(folder);
      setStatus(`Saved ${files.length} files to ${folder}`);
    } catch (e) {
      setStatus(`Couldn't save: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  }

  async function saveFile() {
    if (!scheme) return;
    if (partCount > 1) return saveParts();
    const name = defaultRecolorName(schematicName, scheme.name);
    const dir = loadRecolorDir();
    const sep = dir?.includes("\\") ? "\\" : "/";
    const path = await save({
      title: "Save recolored schematic",
      defaultPath: dir ? `${dir}${sep}${name}` : name,
      filters: [{ name: "Litematica schematic", extensions: ["litematic"] }],
    });
    if (!path) return;
    setBusy(true);
    setStatus(null);
    try {
      await saveRecolor(schematicId, scheme.key, path);
      saveRecolorDir(path.replace(/[\\/][^\\/]*$/, ""));
      setStatus(`Saved to ${path}`);
    } catch (e) {
      setStatus(`Couldn't save: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  }

  const builtins = schemes.filter((s) => s.builtin);
  const own = schemes.filter((s) => !s.builtin);
  const p = plan.data;
  const present = p?.changes.filter((c) => c.count > 0 || c.outcome.kind === "protected") ?? [];
  const warnings = present.flatMap((c) => c.warnings.map((w) => ({ source: c.source, w })));

  return (
    <dialog ref={ref} className="recolor-dialog" onClose={onClose} aria-labelledby="recolor-title">
      <h2 id="recolor-title">Recolor “{schematicName}”</h2>
      <div className="recolor-schemes" role="group" aria-label="Color">
        {builtins.map((s) => (
          <button
            key={s.key}
            type="button"
            className="swatch-button"
            aria-label={s.name}
            title={s.name}
            aria-pressed={scheme?.key === s.key}
            style={{ background: swatchOf(s.key) }}
            onClick={() => setScheme(s)}
          />
        ))}
      </div>
      {own.length > 0 && (
        <div className="recolor-own" role="group" aria-label="Your schemes">
          {own.map((s) => (
            <button key={s.key} type="button" aria-pressed={scheme?.key === s.key} onClick={() => setScheme(s)}>
              {s.name}
            </button>
          ))}
        </div>
      )}

      {!scheme ? (
        <p className="muted">Pick a color to see what changes.</p>
      ) : plan.error ? (
        <p className="detail-error">{String(plan.error)}</p>
      ) : !p ? (
        <p className="muted">Working out the changes…</p>
      ) : (
        <>
          {present.length === 0 ? (
            <p className="muted">This farm has none of the blocks {scheme.name} changes.</p>
          ) : (
            <table className="recolor-blocks" aria-label="Blocks to change">
              <tbody>
                {present.map((c) => (
                  <tr key={c.source}>
                    <td className="with-icon">
                      <ItemIcon itemId={`minecraft:${c.source}`} />
                      <span>{label(c.source)}</span>
                    </td>
                    <td className="num">{c.count.toLocaleString()}</td>
                    <td className={c.outcome.kind === "replaced" || c.outcome.kind === "fallback" ? undefined : "muted"}>
                      {outcomeText(c.outcome, p.tableVersion)}
                    </td>
                    <td>
                      <label className="filter-check">
                        <input
                          type="checkbox"
                          aria-label={`Keep ${label(c.source)} for this farm`}
                          checked={kept.includes(c.source)}
                          onChange={(e) => void toggleKeep(c.source, e.target.checked)}
                        />
                        Keep
                      </label>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          {warnings.length > 0 && (
            <ul className="recolor-warnings" aria-label="Warnings">
              {warnings.map(({ source, w }, i) => (
                <li key={i}>
                  {label(source)}: {warningText(w)}
                </li>
              ))}
            </ul>
          )}
          <p className="muted small">
            {p.tableNote && `${TABLE_NOTES[p.tableNote]} `}
            The saved file keeps the old preview picture until Litematica saves it again.
          </p>
          <Materials plan={p} />
        </>
      )}

      {status && (
        <p className="notice" role="status">
          {status}
        </p>
      )}
      <form method="dialog" className="report-actions">
        <button type="submit">Close</button>
        <button type="button" className="primary" disabled={!p || busy} onClick={() => void saveFile()}>
          Save…
        </button>
      </form>
    </dialog>
  );
}
