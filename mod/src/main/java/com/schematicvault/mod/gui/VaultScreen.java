package com.schematicvault.mod.gui;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.schematicvault.mod.api.ApiException;
import com.schematicvault.mod.api.Models;
import com.schematicvault.mod.api.NotRunningException;
import com.schematicvault.mod.api.SearchParams;
import com.schematicvault.mod.api.VaultApi;
import com.schematicvault.mod.litematica.LitematicaBridge;
import com.schematicvault.mod.util.Tasks;
import fi.dy.masa.malilib.gui.GuiBase;
import fi.dy.masa.malilib.gui.GuiTextFieldGeneric;
import fi.dy.masa.malilib.gui.button.ButtonGeneric;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.function.Consumer;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;

/**
 * The in-game library browser. Built only from MaLiLib widgets (buttons, labels, a text field) so
 * the same code draws on every supported version. All API calls run in the background; the screen
 * rebuilds its widgets when results arrive, and ignores results after it has closed.
 */
public class VaultScreen extends GuiBase {
    private static final int WHITE = 0xFFFFFFFF;
    private static final int GRAY = 0xFFA0A0A0;
    private static final int GOLD = 0xFFFFD060;
    private static final int RED = 0xFFFF7070;
    private static final long SEARCH_DELAY_MS = 300;
    private static final int SEARCH_WIDTH = 180;

    private final VaultApi api = VaultApi.forThisComputer();
    private final String gameVersion;

    private GuiTextFieldGeneric searchField;
    private boolean closed;
    private boolean started;
    private boolean notRunning;
    private String status = "";

    private List<Models.Category> categories = Collections.emptyList();
    private List<Models.SavedFilter> savedFilters = Collections.emptyList();
    private List<Models.Scheme> schemes = Collections.emptyList();
    /** 0 = all, 1..n = a category, n+1 = no category. */
    private int categoryIndex;
    /** 0 = none, 1..n = a saved filter. */
    private int savedIndex;
    /** 0 = original, 1..n = a scheme. */
    private int schemeIndex;
    private boolean compatibleOnly = true;

    private Models.Page page;
    private int offset;
    private int searchSeq;
    /** Rows asked for in the last search, to notice when a resize changes how many fit. */
    private int searchedLimit;
    private long searchDueAt;

    private String selectedId;
    private Models.SchematicDetail detail;
    private List<Models.Field> detailFields = Collections.emptyList();
    private List<String> planLines = Collections.emptyList();
    private int detailSeq;
    private boolean downloading;

    public VaultScreen(Screen parent) {
        setTitle("Schematic Vault");
        setParent(parent);
        gameVersion = FabricLoader.getInstance().getModContainer("minecraft")
                .map(m -> m.getMetadata().getVersion().getFriendlyString()).orElse(null);
    }

    // ---- lifecycle ----

    @Override
    public void initGui() {
        super.initGui();
        // Shown again (e.g. back from Litematica's load screen, whose parent is this screen):
        // results must apply again.
        closed = false;
        if (searchField == null) {
            // Created once and kept, so text and focus survive rebuilds; it never moves.
            searchField = new GuiTextFieldGeneric(10, 30, SEARCH_WIDTH, 20, this.font);
        }
        rebuild();
        if (!started) {
            started = true;
            loadEverything();
        } else if (Paging.needsNewPage(searchedLimit, rowsPerPage())) {
            // Resized: fetch a page that fits, starting from the same first row.
            search();
        }
    }

    @Override
    public void removed() {
        closed = true;
        super.removed();
    }

    @Override
    public void tick() {
        super.tick();
        if (searchDueAt != 0 && System.currentTimeMillis() >= searchDueAt) {
            searchDueAt = 0;
            offset = 0;
            search();
        }
    }

    /** Runs {@code work} in the background and {@code then} on the client thread, unless the screen closed. */
    private <T> void background(Callable<T> work, Consumer<T> then) {
        Tasks.run(work, value -> {
            if (!closed) {
                then.accept(value);
            }
        }, error -> {
            if (!closed) {
                fail(error);
            }
        }, Minecraft.getInstance());
    }

    private void fail(Throwable error) {
        downloading = false;
        if (error instanceof NotRunningException) {
            notRunning = true;
        } else if (error instanceof ApiException) {
            status = error.getMessage();
        } else {
            status = "Something went wrong: " + error;
        }
        rebuild();
    }

    // ---- loading ----

    private static final class Meta {
        List<Models.Category> categories;
        List<Models.SavedFilter> savedFilters;
        List<Models.Scheme> schemes;
    }

    private void loadEverything() {
        notRunning = false;
        status = "Connecting to Schematic Vault...";
        rebuild();
        background(() -> {
            Meta m = new Meta();
            m.categories = api.categories();
            m.savedFilters = api.savedFilters();
            m.schemes = api.schemes();
            return m;
        }, m -> {
            categories = m.categories;
            savedFilters = m.savedFilters;
            schemes = m.schemes;
            categoryIndex = Math.min(categoryIndex, categories.size() + 1);
            savedIndex = Math.min(savedIndex, savedFilters.size());
            schemeIndex = Math.min(schemeIndex, schemes.size());
            status = "";
            search();
        });
    }

    private int rowsPerPage() {
        return Paging.rowsPerPage(this.height, this.width);
    }

    private int listTop() {
        return Paging.listTop(this.width);
    }

    private boolean narrow() {
        return this.width < Paging.NARROW_WIDTH;
    }

    private void search() {
        SearchParams p = new SearchParams();
        p.search = searchField == null ? null : searchField.getValue();
        if (categoryIndex >= 1 && categoryIndex <= categories.size()) {
            p.category = categories.get(categoryIndex - 1).id;
        } else if (categoryIndex == categories.size() + 1) {
            p.category = "none";
        }
        if (savedIndex >= 1) {
            p.savedFilter = savedFilters.get(savedIndex - 1).id;
        }
        if (compatibleOnly) {
            p.compatibleWith = gameVersion;
        }
        p.limit = rowsPerPage();
        searchedLimit = p.limit;
        p.offset = offset;
        int seq = ++searchSeq;
        background(() -> api.search(p), result -> {
            if (seq != searchSeq) {
                return;
            }
            page = result;
            status = result.compatibilityDropped
                    ? "Schematic Vault doesn't know Minecraft " + gameVersion + " yet, so all versions are shown" : "";
            rebuild();
        });
    }

    private void select(String id) {
        selectedId = id;
        detail = null;
        planLines = Collections.emptyList();
        int seq = ++detailSeq;
        rebuild();
        background(() -> {
            Models.SchematicDetail d = api.schematic(id);
            List<Models.Field> fields = api.fields(d.categoryId);
            return new Object[] {d, fields};
        }, pair -> {
            if (seq != detailSeq) {
                return;
            }
            detail = (Models.SchematicDetail) pair[0];
            @SuppressWarnings("unchecked")
            List<Models.Field> fields = (List<Models.Field>) pair[1];
            detailFields = fields;
            rebuild();
            loadPlan();
        });
    }

    private void loadPlan() {
        planLines = Collections.emptyList();
        if (selectedId == null || schemeIndex == 0) {
            rebuild();
            return;
        }
        String id = selectedId;
        String scheme = schemes.get(schemeIndex - 1).key;
        int seq = detailSeq;
        background(() -> api.recolorPlan(id, scheme), plan -> {
            if (seq != detailSeq || schemeIndex == 0 || !scheme.equals(schemes.get(schemeIndex - 1).key)) {
                return;
            }
            planLines = Texts.planLines(plan);
            rebuild();
        });
    }

    private void load() {
        if (downloading || selectedId == null) {
            return;
        }
        downloading = true;
        String id = selectedId;
        String scheme = schemeIndex == 0 ? null : schemes.get(schemeIndex - 1).key;
        status = "Downloading...";
        rebuild();
        Models.SchematicDetail d = detail;
        if (d != null && d.id.equals(id) && d.parts.size() > 1) {
            // Every part goes into one folder named after the farm; the load screen opens there.
            background(() -> {
                Path folder = LitematicaBridge.vaultDirectory().resolve(Texts.farmFolder(d.name));
                for (Models.Part part : d.parts) {
                    api.download(id, scheme, part.id, folder);
                }
                return folder;
            }, (Path folder) -> {
                downloading = false;
                status = "Saved " + d.parts.size() + " parts to " + folder.getFileName();
                LitematicaBridge.openLoadScreenAt(folder, this);
            });
            return;
        }
        background(() -> api.download(id, scheme, LitematicaBridge.vaultDirectory()), (Path saved) -> {
            downloading = false;
            status = "Saved " + saved.getFileName();
            LitematicaBridge.openLoadScreenAt(saved.getParent(), this);
        });
    }

    // ---- widgets ----

    private void rebuild() {
        clearElements();
        if (notRunning) {
            buildNotRunning();
        } else {
            buildMain();
        }
    }

    private void buildNotRunning() {
        int cx = this.width / 2;
        int y = this.height / 2 - 30;
        String line1 = "Schematic Vault isn't running.";
        String line2 = "Start the app, then press Retry.";
        addLabel(cx - getStringWidth(line1) / 2, y, getStringWidth(line1), 12, WHITE, line1);
        addLabel(cx - getStringWidth(line2) / 2, y + 14, getStringWidth(line2), 12, GRAY, line2);
        addButton(new ButtonGeneric(cx - 50, y + 34, 100, 20, "Retry"), (b, mb) -> loadEverything());
    }

    private void buildMain() {
        boolean narrow = narrow();
        addTextField(searchField, field -> {
            searchDueAt = System.currentTimeMillis() + SEARCH_DELAY_MS;
            return true;
        });

        int bx = narrow ? 10 : 10 + SEARCH_WIDTH + 6;
        int by = narrow ? 54 : 30;
        bx = cycleButton(bx, by, 120, "Category: " + categoryName(), mb -> {
            categoryIndex = step(categoryIndex, categories.size() + 2, mb);
            offset = 0;
            search();
        });
        bx = cycleButton(bx, by, 130, "Saved: " + (savedIndex == 0 ? "none" : savedFilters.get(savedIndex - 1).name), mb -> {
            savedIndex = step(savedIndex, savedFilters.size() + 1, mb);
            offset = 0;
            search();
        });
        String compat = gameVersion == null ? "Any version" : (compatibleOnly ? "For " + gameVersion : "All versions");
        cycleButton(bx, by, 110, compat, mb -> {
            compatibleOnly = !compatibleOnly;
            offset = 0;
            search();
        });

        int listWidth = Math.min(260, this.width / 2 - 15);
        buildResults(10, listTop(), listWidth);
        buildDetails(listWidth + 22, listTop(), this.width - listWidth - 32);

        if (!status.isEmpty()) {
            String s = Texts.ellipsize(status, this.width - 20, this::getStringWidth);
            addLabel(10, this.height - 16, this.width - 20, 12, status.startsWith("Saved") ? GOLD : RED, s);
        }
    }

    private int cycleButton(int x, int y, int width, String label, Consumer<Integer> onClick) {
        String text = Texts.ellipsize(label, width - 8, this::getStringWidth);
        addButton(new ButtonGeneric(x, y, width, 20, text, label), (b, mouseButton) -> onClick.accept(mouseButton));
        return x + width + 4;
    }

    /** Next (left click) or previous (right click) index in {@code 0..count-1}. */
    private static int step(int index, int count, int mouseButton) {
        return mouseButton == 1 ? (index - 1 + count) % count : (index + 1) % count;
    }

    private String categoryName() {
        if (categoryIndex == 0) {
            return "All";
        }
        if (categoryIndex <= categories.size()) {
            return categories.get(categoryIndex - 1).name;
        }
        return "None";
    }

    private void buildResults(int x, int y, int width) {
        if (page == null) {
            return;
        }
        if (page.items.isEmpty()) {
            addLabel(x, y + 4, width, 12, GRAY, "No schematics match.");
        }
        int row = 0;
        for (Models.SchematicSummary s : page.items) {
            String label = (s.id.equals(selectedId) ? "> " : "") + Texts.resultRow(s);
            String text = Texts.ellipsize(label, width - 10, this::getStringWidth);
            addButton(new ButtonGeneric(x, y + row * 22, width, 20, text, label), (b, mb) -> select(s.id));
            row++;
        }
        int py = this.height - 42;
        int first = page.total == 0 ? 0 : page.offset + 1;
        int last = page.offset + page.items.size();
        String range = first + "-" + last + " of " + page.total;
        ButtonGeneric prev = new ButtonGeneric(x, py, 40, 20, "<");
        prev.setEnabled(page.offset > 0);
        addButton(prev, (b, mb) -> {
            offset = Math.max(0, offset - rowsPerPage());
            search();
        });
        ButtonGeneric next = new ButtonGeneric(x + 44, py, 40, 20, ">");
        next.setEnabled(last < page.total);
        addButton(next, (b, mb) -> {
            offset = offset + rowsPerPage();
            search();
        });
        addLabel(x + 90, py + 6, width - 90, 12, GRAY, range);
    }

    private void buildDetails(int x, int y, int width) {
        if (selectedId == null) {
            addLabel(x, y + 4, width, 12, GRAY, "Pick a schematic on the left.");
            return;
        }
        if (detail == null) {
            addLabel(x, y + 4, width, 12, GRAY, "Loading...");
            return;
        }
        List<String> lines = new ArrayList<>();
        if (detail.author != null && !detail.author.isEmpty()) {
            lines.add("by " + detail.author);
        }
        lines.add("Minecraft " + detail.mcVersion);
        lines.add("Size " + Texts.size(detail.size) + ", " + Texts.number(detail.blockCount) + " blocks");
        String parts = Texts.partsLine(detail);
        if (!parts.isEmpty()) {
            lines.add(parts);
        }
        lines.add("Category " + (detail.categoryName == null ? "none" : detail.categoryName));
        String tags = tags();
        if (!tags.isEmpty()) {
            lines.add("Tags " + tags);
        }
        addLabel(x, y, width, 12, GOLD, Texts.ellipsize(detail.name, width, this::getStringWidth));
        int ly = y + 14;
        for (String line : lines) {
            addLabel(x, ly, width, 12, WHITE, Texts.ellipsize(line, width, this::getStringWidth));
            ly += 12;
        }

        ly += 8;
        String color = "Color: " + (schemeIndex == 0 ? "Original" : schemes.get(schemeIndex - 1).name);
        cycleButton(x, ly, Math.min(width, 160), color, mb -> {
            schemeIndex = step(schemeIndex, schemes.size() + 1, mb);
            loadPlan();
        });
        ly += 26;
        int maxLines = Math.max(0, (this.height - 50 - ly) / 12);
        for (String line : planLines.subList(0, Math.min(planLines.size(), maxLines))) {
            int c = line.startsWith("Recolors") ? WHITE : line.startsWith("Kept") ? GRAY : RED;
            addLabel(x, ly, width, 12, c, Texts.ellipsize(line, width, this::getStringWidth));
            ly += 12;
        }

        ButtonGeneric loadButton = new ButtonGeneric(x, this.height - 42, 120, 20, downloading ? "Downloading..." : "Load",
                "Download into schematics/Vault and open Litematica's load screen there");
        loadButton.setEnabled(!downloading);
        addButton(loadButton, (b, mb) -> load());
    }

    /** Labels of the schematic's tags and single-choice values, from its category's fields. */
    private String tags() {
        List<String> out = new ArrayList<>();
        for (Models.FieldValueEntry e : detail.fieldValues) {
            Models.Field field = null;
            for (Models.Field f : detailFields) {
                if (f.id.equals(e.fieldId)) {
                    field = f;
                }
            }
            if (field == null || e.value == null || !e.value.has("value")) {
                continue;
            }
            JsonElement v = e.value.get("value");
            List<String> ids = new ArrayList<>();
            if (v.isJsonArray()) {
                for (JsonElement el : (JsonArray) v) {
                    if (el.isJsonPrimitive()) {
                        ids.add(el.getAsString());
                    }
                }
            } else if (v.isJsonPrimitive() && "single_choice".equals(field.kind)) {
                ids.add(v.getAsString());
            }
            for (String id : ids) {
                for (Models.Option o : field.options) {
                    if (o.id.equals(id)) {
                        out.add(o.label);
                    }
                }
            }
        }
        return String.join(", ", out);
    }
}
