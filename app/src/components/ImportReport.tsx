import { useEffect, useRef } from "react";
import type { ImportReport as Report } from "../api/vault";

const plural = (n: number, one: string, many: string) => `${n.toLocaleString()} ${n === 1 ? one : many}`;
const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

export function ImportReport({ report, onClose }: { report: Report; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal?.();
  }, []);

  const deleted = report.duplicates.filter((d) => d.previouslyDeleted).length;
  const nothing = !report.imported.length && !report.duplicates.length && !report.failed.length;

  return (
    <dialog ref={ref} className="import-report" onClose={onClose} aria-labelledby="import-report-title">
      <h2 id="import-report-title">
        {report.imported.length ? `Added ${plural(report.imported.length, "schematic", "schematics")}` : "Nothing new added"}
      </h2>
      <ul className="report-lines">
        {report.duplicates.length > 0 && (
          <li>
            {plural(report.duplicates.length, "file was", "files were")} already in the library.
            {deleted > 0 && ` ${plural(deleted, "of them was", "of them were")} deleted earlier.`}
          </li>
        )}
        {report.skipped > 0 && <li>{plural(report.skipped, "file wasn't", "files weren't")} a .litematic and were left out.</li>}
        {nothing && report.skipped === 0 && <li>No .litematic files were found in what you dropped.</li>}
      </ul>
      {report.failed.length > 0 && (
        <>
          <h3>{plural(report.failed.length, "file couldn't be read", "files couldn't be read")}</h3>
          <ul className="report-failed">
            {report.failed.map((f) => (
              <li key={f.path}>
                <strong className="break">{fileName(f.path)}</strong>
                <span>{f.reason}</span>
              </li>
            ))}
          </ul>
        </>
      )}
      <form method="dialog">
        <button type="submit" className="primary" autoFocus>
          Done
        </button>
      </form>
    </dialog>
  );
}
