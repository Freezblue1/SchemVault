import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  createColorScheme,
  deleteColorScheme,
  duplicateColorScheme,
  listColorSchemes,
  renameColorScheme,
  setSchemeLines,
  unknownBlocks,
  type Scheme,
  type SchemeLine,
} from "../api/vault";
import { itemLabel } from "../format";
import { swatchOf } from "../schemeColors";
import { Confirm, InlineName } from "./InlineName";
import { ItemIcon } from "./ItemIcon";
import { BlockSearch } from "./inputs/BlockSearch";

const label = (id: string) => itemLabel(`minecraft:${id}`);

function Block({ id, missing }: { id: string; missing: boolean }) {
  return (
    <span className="with-icon scheme-block">
      <ItemIcon itemId={`minecraft:${id}`} />
      <span>{label(id)}</span>
      {missing && <span className="badge-warn">Not in 26.3</span>}
    </span>
  );
}

function SchemeCard({ scheme, onChanged, onDuplicated, onDeleted }: {
  scheme: Scheme;
  onChanged: () => void;
  onDuplicated: (key: string) => void;
  onDeleted: () => void;
}) {
  const editable = !scheme.builtin;
  const [fallbackFor, setFallbackFor] = useState<number | null>(null);
  const [newSource, setNewSource] = useState<string | null>(null);
  const [confirm, setConfirm] = useState(false);
  const ids = [...new Set(scheme.lines.flatMap((l) => [l.source, l.target, ...(l.fallback ? [l.fallback] : [])]))];
  const { data: missing = [] } = useQuery({
    queryKey: ["unknown-blocks", ids],
    queryFn: () => unknownBlocks(ids),
    enabled: ids.length > 0,
  });

  const save = async (lines: SchemeLine[]) => {
    await setSchemeLines(scheme.key, lines);
    onChanged();
  };
  const withLine = (i: number, patch: Partial<SchemeLine>) => scheme.lines.map((l, j) => (j === i ? { ...l, ...patch } : l));

  return (
    <section className="scheme-card" aria-label={scheme.name}>
      <div className="scheme-card-head">
        {editable ? (
          <InlineName value={scheme.name} label="Scheme name" onCommit={(v) => void renameColorScheme(scheme.key, v).then(onChanged)} />
        ) : (
          <h3>{scheme.name}</h3>
        )}
        <button type="button" aria-label={`Duplicate ${scheme.name}`}
          onClick={() => void duplicateColorScheme(scheme.key).then((s) => onDuplicated(s.key))}>
          Duplicate
        </button>
        {editable && (
          <button type="button" aria-label={`Delete ${scheme.name}`} onClick={() => setConfirm(true)}>
            Delete
          </button>
        )}
      </div>
      {!editable && <p className="muted small">Built-in schemes can't be changed. Duplicate one to make your own version.</p>}
      {confirm && (
        <Confirm
          text={`Delete the ${scheme.name} scheme? Files you already saved with it stay as they are.`}
          action="Delete scheme"
          onCancel={() => setConfirm(false)}
          onConfirm={() => void deleteColorScheme(scheme.key).then(onDeleted)}
        />
      )}

      <ul className="scheme-lines" aria-label={`Lines of ${scheme.name}`}>
        {scheme.lines.map((l, i) => (
          <li key={`${l.source}-${i}`}>
            <div className="scheme-line-main">
              <Block id={l.source} missing={missing.includes(l.source)} />
              <span aria-hidden="true">→</span>
              <Block id={l.target} missing={missing.includes(l.target)} />
              {editable && (
                <button type="button" className="icon-button" aria-label={`Remove line for ${label(l.source)}`}
                  onClick={() => void save(scheme.lines.filter((_, j) => j !== i))}>
                  ×
                </button>
              )}
            </div>
            <div className="scheme-line-fallback">
              {l.fallback ? (
                <>
                  <span className="muted small">If missing in the farm's version:</span>
                  <Block id={l.fallback} missing={missing.includes(l.fallback)} />
                  {editable && (
                    <button type="button" className="icon-button" aria-label={`Clear fallback of ${label(l.source)}`}
                      onClick={() => void save(withLine(i, { fallback: null }))}>
                      ×
                    </button>
                  )}
                </>
              ) : (
                editable && (
                  <button type="button" className="link-button" aria-label={`Set fallback for ${label(l.source)}`}
                    onClick={() => setFallbackFor(fallbackFor === i ? null : i)}>
                    Fallback for older versions
                  </button>
                )
              )}
            </div>
            {fallbackFor === i && (
              <BlockSearch
                label={`Fallback for ${label(l.source)}`}
                onPick={(id) => {
                  setFallbackFor(null);
                  void save(withLine(i, { fallback: id }));
                }}
              />
            )}
          </li>
        ))}
        {scheme.lines.length === 0 && <li className="muted">No lines yet.</li>}
      </ul>

      {editable && (
        <div className="scheme-new-line">
          {newSource ? (
            <span className="chip">
              {label(newSource)}
              <button type="button" aria-label={`Remove ${label(newSource)}`} onClick={() => setNewSource(null)}>
                ×
              </button>
            </span>
          ) : (
            <BlockSearch label="New line: block to replace" placeholder="Block to replace…" onPick={setNewSource} />
          )}
          <span aria-hidden="true">→</span>
          <BlockSearch
            label="New line: replace with"
            placeholder="Replace with…"
            onPick={(target) => {
              if (!newSource) return;
              const source = newSource;
              setNewSource(null);
              void save([...scheme.lines, { source, target, fallback: null }]);
            }}
          />
        </div>
      )}
    </section>
  );
}

export function SchemesEditor() {
  const queryClient = useQueryClient();
  const { data: schemes = [] } = useQuery({ queryKey: ["color-schemes"], queryFn: listColorSchemes });
  const [selected, setSelected] = useState<string | null>(null);
  const [newName, setNewName] = useState("");
  const current = schemes.find((s) => s.key === selected) ?? null;
  const refresh = () => queryClient.invalidateQueries({ queryKey: ["color-schemes"] });
  const builtins = schemes.filter((s) => s.builtin);
  const own = schemes.filter((s) => !s.builtin);

  return (
    <div className="schemes-editor">
      <p className="muted">
        The built-in colors replace only glass, glass panes, smooth stone, smooth stone slabs, stone brick stairs and
        stone brick walls. Everything else in a farm stays as it is.
      </p>
      <div className="recolor-schemes" role="group" aria-label="Built-in colors">
        {builtins.map((s) => (
          <button key={s.key} type="button" className="swatch-button" aria-label={s.name} title={s.name}
            aria-pressed={selected === s.key} style={{ background: swatchOf(s.key) }} onClick={() => setSelected(s.key)} />
        ))}
      </div>
      <h3 className="schemes-heading">Your schemes</h3>
      {own.length > 0 ? (
        <div className="recolor-own" role="group" aria-label="Your schemes">
          {own.map((s) => (
            <button key={s.key} type="button" aria-pressed={selected === s.key} onClick={() => setSelected(s.key)}>
              {s.name}
            </button>
          ))}
        </div>
      ) : (
        <p className="muted small">None yet. Add one, or duplicate a built-in color to change it.</p>
      )}
      <form
        className="add-row"
        onSubmit={(e) => {
          e.preventDefault();
          const n = newName.trim();
          if (!n) return;
          void createColorScheme(n).then((s) => {
            setNewName("");
            setSelected(s.key);
            void refresh();
          });
        }}
      >
        <input type="text" aria-label="New scheme name" placeholder="New scheme…" value={newName} onChange={(e) => setNewName(e.target.value)} />
        <button type="submit">Add scheme</button>
      </form>
      {current && (
        <SchemeCard
          key={current.key}
          scheme={current}
          onChanged={() => void refresh()}
          onDuplicated={(key) => {
            setSelected(key);
            void refresh();
          }}
          onDeleted={() => {
            setSelected(null);
            void refresh();
          }}
        />
      )}
    </div>
  );
}
