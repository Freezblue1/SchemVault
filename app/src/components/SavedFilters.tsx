import { useEffect, useId, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  deleteSavedFilter,
  listSavedFilters,
  renameSavedFilter,
  saveFilter,
  type FilterDefinition,
  type SavedFilter,
} from "../api/vault";

interface Props {
  current: FilterDefinition;
  onApply: (definition: FilterDefinition) => void;
}

type Mode = { kind: "list" } | { kind: "save" } | { kind: "rename"; id: string } | { kind: "delete"; filter: SavedFilter };

export function SavedFilters({ current, onApply }: Props) {
  const queryClient = useQueryClient();
  const [open, setOpen] = useState(false);
  const [mode, setMode] = useState<Mode>({ kind: "list" });
  const [name, setName] = useState("");
  const menuId = useId();
  const root = useRef<HTMLDivElement>(null);
  const { data: saved = [] } = useQuery({ queryKey: ["saved-filters"], queryFn: listSavedFilters, enabled: open });
  const refresh = () => queryClient.invalidateQueries({ queryKey: ["saved-filters"] });

  const save = useMutation({ mutationFn: (n: string) => saveFilter(n, current), onSuccess: refresh });
  const rename = useMutation({ mutationFn: (a: { id: string; name: string }) => renameSavedFilter(a.id, a.name), onSuccess: refresh });
  const remove = useMutation({ mutationFn: (id: string) => deleteSavedFilter(id), onSuccess: refresh });

  // Close when clicking elsewhere or pressing Escape.
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (root.current && !root.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  function startSave() {
    setName("");
    setMode({ kind: "save" });
  }

  async function submitName() {
    const n = name.trim();
    if (!n) return;
    if (mode.kind === "save") await save.mutateAsync(n);
    if (mode.kind === "rename") await rename.mutateAsync({ id: mode.id, name: n });
    setMode({ kind: "list" });
  }

  return (
    <div className="saved-filters" ref={root}>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={menuId}
        onClick={() => {
          setOpen((o) => !o);
          setMode({ kind: "list" });
        }}
      >
        Saved filters
      </button>
      {open && (
        <div className="saved-menu" id={menuId}>
          {mode.kind === "delete" ? (
            <div className="saved-confirm">
              <p>Delete “{mode.filter.name}”?</p>
              <div className="row-actions">
                <button type="button" onClick={() => setMode({ kind: "list" })}>
                  Cancel
                </button>
                <button
                  type="button"
                  className="danger"
                  onClick={async () => {
                    await remove.mutateAsync(mode.filter.id);
                    setMode({ kind: "list" });
                  }}
                >
                  Delete
                </button>
              </div>
            </div>
          ) : (
            <>
              {saved.length === 0 && mode.kind === "list" && <p className="muted">No saved filters yet.</p>}
              <ul>
                {saved.map((f) =>
                  mode.kind === "rename" && mode.id === f.id ? (
                    <li key={f.id}>
                      <form
                        className="saved-name-form"
                        onSubmit={(e) => {
                          e.preventDefault();
                          void submitName();
                        }}
                      >
                        <input aria-label="New name" value={name} autoFocus onChange={(e) => setName(e.target.value)} />
                        <button type="submit">Rename</button>
                      </form>
                    </li>
                  ) : (
                    <li key={f.id} className="saved-row">
                      <button
                        type="button"
                        className="saved-apply"
                        aria-label={`Apply ${f.name}`}
                        onClick={() => {
                          onApply(f.definition);
                          setOpen(false);
                        }}
                      >
                        {f.name}
                      </button>
                      <button
                        type="button"
                        className="icon-button"
                        aria-label={`Rename ${f.name}`}
                        onClick={() => {
                          setName(f.name);
                          setMode({ kind: "rename", id: f.id });
                        }}
                      >
                        ✎
                      </button>
                      <button
                        type="button"
                        className="icon-button"
                        aria-label={`Delete ${f.name}`}
                        onClick={() => setMode({ kind: "delete", filter: f })}
                      >
                        🗑
                      </button>
                    </li>
                  ),
                )}
              </ul>
              {mode.kind === "save" ? (
                <form
                  className="saved-name-form"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void submitName();
                  }}
                >
                  <label>
                    Name
                    <input value={name} autoFocus onChange={(e) => setName(e.target.value)} />
                  </label>
                  <button type="submit" className="primary">
                    Save
                  </button>
                </form>
              ) : (
                <button type="button" className="saved-new" onClick={startSave}>
                  Save current filters…
                </button>
              )}
            </>
          )}
        </div>
      )}
    </div>
  );
}
