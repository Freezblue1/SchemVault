import { useEffect, useRef, useState } from "react";
import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import {
  importPaths,
  listAllFields,
  listCategories,
  listFields,
  listVersionChoices,
  onImportProgress,
  querySchematics,
  searchItems,
  setFavorite,
  type FilterDefinition,
  type ImportProgress,
  type ImportReport as Report,
  type Sort,
} from "./api/vault";
import { activeCount, emptyFilter } from "./filters";
import { LibraryTable } from "./components/LibraryTable";
import { LibraryGrid } from "./components/LibraryGrid";
import { SortMenu } from "./components/SortMenu";
import { ColumnPicker } from "./components/ColumnPicker";
import { loadColumns, loadView, saveColumns, saveView, type View } from "./viewPrefs";
import { DetailPanel } from "./components/DetailPanel";
import { ImportReport } from "./components/ImportReport";
import { FilterPanel } from "./components/FilterPanel";
import { SavedFilters } from "./components/SavedFilters";
import { ManageScreen } from "./components/ManageScreen";
import { InstancesScreen } from "./components/InstancesScreen";
import { SettingsScreen } from "./components/SettingsScreen";

export default function App() {
  const queryClient = useQueryClient();
  const [filter, setFilter] = useState<FilterDefinition>(emptyFilter);
  const [sort, setSort] = useState<Sort>({ key: "createdAt", desc: false });
  const [searchText, setSearchText] = useState("");
  const [view, setViewState] = useState<View>(loadView);
  const setView = (v: View) => {
    setViewState(v);
    saveView(v);
  };
  const [showFilters, setShowFilters] = useState(true);
  const { data: categories = [], isSuccess: categoriesLoaded } = useQuery({ queryKey: ["categories"], queryFn: listCategories });
  const [managing, setManaging] = useState(false);
  const [screen, setScreen] = useState<"library" | "instances" | "settings">("library");
  const [notice, setNotice] = useState<string | null>(null);
  const fieldCategory = filter.category && filter.category !== "none" ? filter.category : null;
  const { data: fields = [] } = useQuery({ queryKey: ["fields", fieldCategory], queryFn: () => listFields(fieldCategory) });
  // With no category chosen, cards still show each schematic's own category's tags.
  const { data: allFields = [] } = useQuery({
    queryKey: ["fields", "all"],
    queryFn: listAllFields,
    enabled: view === "grid" && !fieldCategory,
  });
  const chipFields = (fieldCategory ? fields : allFields).filter((f) => f.kind === "tags" || f.kind === "single_choice");
  // Table columns chosen per category. Ids of deleted fields simply match no live field.
  const [columnPrefs, setColumnPrefs] = useState<Record<string, string[]>>({});
  const chosenColumns = fieldCategory ? (columnPrefs[fieldCategory] ?? loadColumns(fieldCategory)) : [];
  const columns = fields.filter((f) => chosenColumns.includes(f.id));
  const chooseColumns = (ids: string[]) => {
    if (!fieldCategory) return;
    saveColumns(fieldCategory, ids);
    setColumnPrefs((p) => ({ ...p, [fieldCategory]: ids }));
  };
  const includeFields = view === "grid" ? chipFields.map((f) => f.id) : columns.map((f) => f.id);
  const { data, isPending, error } = useQuery({
    queryKey: ["schematics", filter, sort, includeFields],
    queryFn: () => querySchematics(filter, sort, includeFields),
    placeholderData: keepPreviousData,
  });
  const items = data?.items ?? [];
  const { data: versions = [] } = useQuery({ queryKey: ["versions"], queryFn: listVersionChoices, staleTime: Infinity });
  const [selectedId, setSelectedId] = useState<string | null>(null);
  // The schematic to open in its edit form: set for a single-file import, cleared on any selection.
  const [editId, setEditId] = useState<string | null>(null);
  const select = (id: string | null) => {
    setEditId(null);
    setSelectedId(id);
  };
  const [dragging, setDragging] = useState(false);
  const [progress, setProgress] = useState<ImportProgress | null>(null);
  const [importing, setImporting] = useState(false);
  const [report, setReport] = useState<Report | null>(null);
  // Read by the drag-drop listener, which is registered once and would see stale state.
  const busy = useRef(false);

  // Debounce typing into the search box.
  useEffect(() => {
    // A new search ends a review of just-imported schematics.
    const t = setTimeout(() => setFilter((f) => (f.search === searchText ? f : { ...f, search: searchText, ids: null })), 200);
    return () => clearTimeout(t);
  }, [searchText]);

  const filtering = filter.category !== null || activeCount(filter) > 0 || !!filter.ids;

  // A filter pointing at a category that no longer exists (deleted, or from an old saved filter)
  // falls back to all categories instead of showing an empty library.
  useEffect(() => {
    const c = filter.category;
    if (!categoriesLoaded || c === null || c === "none" || categories.some((x) => x.id === c)) return;
    setFilter((f) => ({ ...f, category: null, conditions: [] }));
    setNotice("The category this filter used was deleted, so all categories are shown.");
  }, [categoriesLoaded, categories, filter.category]);

  async function runImport(paths: string[]) {
    if (!paths.length || busy.current) return;
    busy.current = true;
    setImporting(true);
    setProgress(null);
    try {
      const result = await importPaths(paths);
      setReport(result);
      await queryClient.invalidateQueries({ queryKey: ["schematics"] });
      if (result.imported.length === 1) {
        setSelectedId(result.imported[0].id);
        setEditId(result.imported[0].id);
      }
    } catch (e) {
      setReport({ imported: [], duplicates: [], skipped: 0, failed: [{ path: "Import", reason: String(e) }] });
    } finally {
      busy.current = false;
      setImporting(false);
      setProgress(null);
    }
  }

  useEffect(() => {
    const unlisten = [
      onImportProgress(setProgress),
      getCurrentWebview().onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") setDragging(true);
        else if (p.type === "leave") setDragging(false);
        else if (p.type === "drop") {
          setDragging(false);
          void runImport(p.paths);
        }
      }),
    ];
    return () => unlisten.forEach((u) => void u.then((f) => f()));
    // Registered once on purpose; runImport only touches refs and state setters.
  }, []);

  async function pick(directory: boolean) {
    const chosen = await open(
      directory
        ? { directory: true, multiple: true, title: "Import a folder of schematics" }
        : { multiple: true, title: "Import schematics", filters: [{ name: "Litematica schematic", extensions: ["litematic"] }] },
    );
    if (chosen) void runImport(Array.isArray(chosen) ? chosen : [chosen]);
  }

  async function toggleFavorite(id: string, favorite: boolean) {
    await setFavorite(id, favorite);
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ["schematics"] }),
      queryClient.invalidateQueries({ queryKey: ["schematic", id] }),
    ]);
  }

  function clearFilters() {
    setSearchText("");
    setFilter(emptyFilter());
  }

  /** Filter changes from the panel or a saved filter; keeps the search box in step. Any change
   *  ends a review of just-imported schematics. */
  function applyFilter(next: FilterDefinition) {
    if (next.search !== searchText) setSearchText(next.search);
    setNotice(null);
    setFilter({ ...next, ids: null });
  }

  function review(ids: string[]) {
    setSearchText("");
    setNotice(null);
    select(null);
    setFilter({ ...emptyFilter(), ids });
  }

  if (screen === "instances") {
    return (
      <div className="app">
        <InstancesScreen onClose={() => setScreen("library")} onOpenSettings={() => setScreen("settings")} />
      </div>
    );
  }

  if (screen === "settings") {
    return (
      <div className="app">
        <SettingsScreen
          onClose={() => setScreen("library")}
          onRestored={() => {
            // Everything shown came from the old library.
            select(null);
            setSearchText("");
            setFilter(emptyFilter());
            void queryClient.invalidateQueries();
          }}
        />
      </div>
    );
  }

  if (managing) {
    return (
      <div className="app">
        <ManageScreen onClose={() => setManaging(false)} />
      </div>
    );
  }

  return (
    <div className="app">
      <header className="topbar">
        <h1>Schematic Vault</h1>
        <input
          type="search"
          className="search"
          placeholder="Search names, notes, tags, items…"
          aria-label="Search the library"
          value={searchText}
          onChange={(e) => setSearchText(e.target.value)}
        />
        <button
          type="button"
          className="filters-toggle"
          aria-pressed={showFilters}
          onClick={() => setShowFilters((v) => !v)}
        >
          Filters{activeCount(filter) > 0 ? ` (${activeCount(filter)})` : ""}
        </button>
        <div className="view-toggle" role="group" aria-label="View">
          <button type="button" aria-pressed={view === "list"} onClick={() => setView("list")}>
            List
          </button>
          <button type="button" aria-pressed={view === "grid"} onClick={() => setView("grid")}>
            Grid
          </button>
        </div>
        <SavedFilters current={{ ...filter, search: searchText }} onApply={applyFilter} />
        <span className="count">
          {items.length ? `${items.length.toLocaleString()} ${filtering ? "shown" : "in library"}` : ""}
        </span>
        <div className="actions">
          <button type="button" onClick={() => setScreen("instances")}>
            Instances
          </button>
          <button type="button" onClick={() => setScreen("settings")}>
            Settings
          </button>
          <button type="button" onClick={() => pick(false)} disabled={importing}>
            Import files
          </button>
          <button type="button" className="primary" onClick={() => pick(true)} disabled={importing}>
            Import folder
          </button>
        </div>
      </header>

      {importing && (
        <div className="progress" role="status">
          <span>{progress ? `Importing ${progress.done} of ${progress.total}: ${progress.current}` : "Looking for schematics…"}</span>
          <progress value={progress?.done ?? undefined} max={progress?.total || undefined} />
        </div>
      )}

      <main className={[showFilters ? "with-filters" : "", selectedId ? "with-detail" : ""].join(" ").trim() || undefined}>
        {showFilters && (
          <FilterPanel
            filter={filter}
            categories={categories}
            fields={fields}
            versions={versions}
            dropped={data?.droppedConditions ?? []}
            findItems={searchItems}
            onChange={applyFilter}
            onManage={() => setManaging(true)}
          />
        )}
        <section className="library" aria-label="Library">
          {notice && (
            <p className="notice library-notice" role="status">
              {notice}
              <button type="button" className="icon-button" aria-label="Dismiss" onClick={() => setNotice(null)}>
                ✕
              </button>
            </p>
          )}
          {filter.ids && (
            <p className="notice library-notice" role="status">
              Showing the {filter.ids.length.toLocaleString()} schematics you just imported
              <button type="button" className="link-button" onClick={clearFilters}>
                Show all
              </button>
            </p>
          )}
          {error ? (
            <p className="empty">The library couldn't be loaded: {String(error)}</p>
          ) : isPending ? null : items.length === 0 && filtering ? (
            <div className="empty">
              <h2>No schematics match</h2>
              <p>Try fewer filters or a different search.</p>
              <button type="button" className="link-button" onClick={clearFilters}>
                Clear filters
              </button>
            </div>
          ) : items.length === 0 ? (
            <div className="empty">
              <h2>Your library is empty</h2>
              <p>Drop .litematic files or a whole folder anywhere in this window, or use Import folder.</p>
            </div>
          ) : view === "grid" ? (
            <>
              <div className="grid-toolbar">
                <SortMenu sort={sort} fields={fields} onChange={setSort} />
              </div>
              <LibraryGrid
                items={items}
                fields={chipFields}
                selectedId={selectedId}
                onSelect={select}
                onToggleFavorite={(id, fav) => void toggleFavorite(id, fav)}
              />
            </>
          ) : (
            <>
              {fieldCategory && (
                <div className="grid-toolbar">
                  <ColumnPicker fields={fields} chosen={chosenColumns} onChange={chooseColumns} />
                </div>
              )}
              <LibraryTable
                columns={columns}
                items={items}
                selectedId={selectedId}
                onSelect={select}
                sort={sort}
                onSortChange={setSort}
                onToggleFavorite={(id, fav) => void toggleFavorite(id, fav)}
              />
            </>
          )}
        </section>
        {selectedId && (
          <DetailPanel key={selectedId} id={selectedId} startEditing={editId === selectedId} onClose={() => select(null)} />
        )}
      </main>

      {dragging && (
        <div className="drop-overlay" aria-hidden="true">
          <p>Drop to add to your library</p>
        </div>
      )}
      {report && <ImportReport report={report} onClose={() => setReport(null)} onReview={review} />}
    </div>
  );
}
