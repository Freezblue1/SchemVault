import { useQuery } from "@tanstack/react-query";
import { getSchematic } from "../api/vault";
import { formatSize, itemLabel } from "../format";
import { DimensionBox } from "./DimensionBox";

const formatDate = (iso: string | null) => (iso ? new Date(iso).toLocaleString() : "Not recorded");

export function DetailPanel({ id, onClose }: { id: string; onClose: () => void }) {
  const { data: s, isPending, error } = useQuery({ queryKey: ["schematic", id], queryFn: () => getSchematic(id) });

  if (isPending) return <aside className="detail" aria-busy="true" />;
  if (error || !s)
    return (
      <aside className="detail">
        <p className="detail-error">{error ? String(error) : "This schematic is no longer in the library."}</p>
      </aside>
    );

  const totalItems = s.materials.reduce((n, m) => n + m.count, 0);

  return (
    <aside className="detail" aria-label={`Details for ${s.name}`}>
      <div className="detail-head">
        <h2>{s.name}</h2>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close details">
          ✕
        </button>
      </div>
      {s.author && <p className="byline">by {s.author}</p>}

      <figure className="preview">
        {s.previewPngBase64 ? (
          <img src={`data:image/png;base64,${s.previewPngBase64}`} alt={`Preview of ${s.name}`} />
        ) : (
          <DimensionBox size={s.size} />
        )}
        <figcaption>
          {formatSize(s.size)} <span className="muted">width × height × depth</span>
        </figcaption>
      </figure>

      <dl className="facts">
        <dt>Minecraft</dt>
        <dd>
          {s.mcVersion} <span className="muted">data version {s.mcDataVersion || "missing"}</span>
        </dd>
        <dt>Blocks</dt>
        <dd>{s.blockCount.toLocaleString()}</dd>
        <dt>Regions</dt>
        <dd>{s.regionCount}</dd>
        <dt>File</dt>
        <dd className="break">{s.originalFilename}</dd>
        <dt>Format</dt>
        <dd>Litematic v{s.litematicVersion}</dd>
        <dt>Made</dt>
        <dd>{formatDate(s.fileCreatedAt)}</dd>
        <dt>Last saved</dt>
        <dd>{formatDate(s.fileModifiedAt)}</dd>
        <dt>Added</dt>
        <dd>{formatDate(s.createdAt)}</dd>
        {s.description && (
          <>
            <dt>Description</dt>
            <dd>{s.description}</dd>
          </>
        )}
      </dl>

      <section className="materials" aria-labelledby="materials-heading">
        <h3 id="materials-heading">
          Materials <span className="muted">{totalItems.toLocaleString()} items, {s.materials.length} kinds</span>
        </h3>
        <table>
          <tbody>
            {s.materials.map((m) => (
              <tr key={m.itemId}>
                <td>{itemLabel(m.itemId)}</td>
                <td className="num">{m.count.toLocaleString()}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </aside>
  );
}
