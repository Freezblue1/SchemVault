import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { querySchematics, type SchematicSummary } from "../api/vault";
import { emptyFilter } from "../filters";
import { Confirm } from "./InlineName";

/** Find another schematic by name and confirm joining it into `farmName` as its parts. */
export function JoinPicker({
  excludeId,
  farmName,
  onPick,
  onCancel,
}: {
  excludeId: string;
  farmName: string;
  onPick: (other: SchematicSummary) => void;
  onCancel: () => void;
}) {
  const [text, setText] = useState("");
  const [chosen, setChosen] = useState<SchematicSummary | null>(null);
  const search = text.trim();
  const { data } = useQuery({
    queryKey: ["join-search", search],
    queryFn: () => querySchematics({ ...emptyFilter(), search }, { key: "name", desc: false }, []),
    enabled: search.length > 0,
  });
  const results = (data?.items ?? []).filter((s) => s.id !== excludeId).slice(0, 10);

  if (chosen) {
    return (
      <Confirm
        text={`“${chosen.name}” becomes a part of “${farmName}”. Its own name, category, tags, fields, notes and kept blocks are removed.`}
        action="Join"
        onConfirm={() => onPick(chosen)}
        onCancel={() => setChosen(null)}
      />
    );
  }
  return (
    <div className="join-picker">
      <input
        type="search"
        aria-label="Find a schematic to join"
        placeholder="Name of the other schematic…"
        value={text}
        autoFocus
        onChange={(e) => setText(e.target.value)}
      />
      {search && results.length === 0 && data && <p className="muted small">No other schematic matches.</p>}
      {results.length > 0 && (
        <ul className="join-results">
          {results.map((s) => (
            <li key={s.id}>
              <button type="button" className="link-button" onClick={() => setChosen(s)}>
                {s.name}
              </button>
            </li>
          ))}
        </ul>
      )}
      <button type="button" onClick={onCancel}>
        Cancel
      </button>
    </div>
  );
}
