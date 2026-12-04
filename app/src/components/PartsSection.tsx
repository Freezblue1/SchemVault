import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { addPart, joinSchematics, removePart, renamePart, splitPart, type Part, type SchematicDetail } from "../api/vault";
import { formatSize } from "../format";
import { Confirm, InlineName } from "./InlineName";
import { JoinPicker } from "./JoinPicker";

const partsLabel = (n: number) => `${n} ${n === 1 ? "part" : "parts"}`;

/** The farm's parts (one file each, e.g. per dimension), with adding, joining, renaming, removing and splitting. */
export function PartsSection({ detail, onChanged }: { detail: SchematicDetail; onChanged: () => Promise<void> | void }) {
  const [removing, setRemoving] = useState<Part | null>(null);
  const [joining, setJoining] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const parts = detail.parts;
  const firstVersion = parts[0]?.mcVersion;
  const several = parts.length > 1;

  async function run(action: () => Promise<unknown>) {
    setFailure(null);
    try {
      await action();
      await onChanged();
    } catch (e) {
      setFailure(String(e));
    }
  }

  async function addFromFile() {
    const path = await open({
      title: "Add a part",
      multiple: false,
      filters: [{ name: "Litematica schematic", extensions: ["litematic"] }],
    });
    if (typeof path === "string") await run(() => addPart(detail.id, path));
  }

  return (
    <section className="parts" aria-labelledby="parts-heading">
      <h3 id="parts-heading">
        Parts <span className="muted">{partsLabel(parts.length)}</span>
      </h3>
      <ul className="part-rows">
        {parts.map((p, i) => (
          <li key={p.id}>
            <InlineName value={p.name} label={`Name of part ${i + 1}`} onCommit={(v) => void run(() => renamePart(p.id, v))} />
            <span className="part-facts">
              <span>{formatSize(p.size)}</span>
              {p.mcVersion !== firstVersion && <span>{p.mcVersion}</span>}
              <span className="muted">{`${p.blockCount.toLocaleString()} blocks`}</span>
            </span>
            {several && (
              <span className="row-actions">
                <button type="button" aria-label={`Split ${p.name} into its own schematic`} onClick={() => void run(() => splitPart(p.id))}>
                  Split
                </button>
                <button type="button" aria-label={`Remove ${p.name}`} onClick={() => setRemoving(p)}>
                  Remove
                </button>
              </span>
            )}
          </li>
        ))}
      </ul>
      {removing && (
        <Confirm
          text={`Remove “${removing.name}” from this farm?`}
          action="Remove part"
          onCancel={() => setRemoving(null)}
          onConfirm={() => {
            const id = removing.id;
            setRemoving(null);
            void run(() => removePart(id));
          }}
        />
      )}
      {failure && (
        <p className="error-text" role="alert">
          {failure}
        </p>
      )}
      {joining ? (
        <JoinPicker
          excludeId={detail.id}
          farmName={detail.name}
          onCancel={() => setJoining(false)}
          onPick={(other) => {
            setJoining(false);
            void run(() => joinSchematics(detail.id, other.id));
          }}
        />
      ) : (
        <div className="parts-actions">
          <button type="button" onClick={() => void addFromFile()}>
            Add part from file…
          </button>
          <button type="button" onClick={() => setJoining(true)}>
            Join with another schematic…
          </button>
        </div>
      )}
    </section>
  );
}
