package com.schematicvault.mod.gui;

import static org.junit.jupiter.api.Assertions.*;

import com.schematicvault.mod.api.Models;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

class TextsTest {
    private static Models.Change change(String source, long count, String kind, String target) {
        Models.Change c = new Models.Change();
        c.source = source;
        c.count = count;
        c.outcome = new Models.Outcome();
        c.outcome.kind = kind;
        c.outcome.target = target;
        return c;
    }

    private static Models.Warning warning(String what, String from, String to) {
        Models.Warning w = new Models.Warning();
        w.kind = "changes";
        w.what = what;
        w.from = from;
        w.to = to;
        return w;
    }

    @Test
    void block_names_are_readable() {
        assertEquals("Smooth stone slab", Texts.blockName("minecraft:smooth_stone_slab"));
        assertEquals("Glass", Texts.blockName("glass"));
    }

    @Test
    void result_row_has_name_version_and_category() {
        Models.SchematicSummary s = new Models.SchematicSummary();
        s.name = "Iron Farm";
        s.mcVersion = "1.21";
        s.categoryName = "Farm";
        assertEquals("Iron Farm (1.21, Farm)", Texts.resultRow(s));
        s.categoryName = null;
        assertEquals("Iron Farm (1.21)", Texts.resultRow(s));
    }

    @Test
    void size_and_numbers() {
        assertEquals("99 x 138 x 173", Texts.size(new int[] {99, -138, 173}));
        assertEquals("84,400", Texts.number(84400));
    }

    @Test
    void plan_summary_counts_and_lists_kept_blocks() {
        Models.RecolorPlan plan = new Models.RecolorPlan();
        plan.tableVersion = "1.21";
        Models.Change stone = change("smooth_stone", 120, "replaced", "gray_concrete");
        stone.warnings.add(warning("blastResistance", "6", "1.8"));
        plan.changes = Arrays.asList(
                stone,
                change("smooth_stone_slab", 48, "fallback", "deepslate_brick_slab"),
                change("stone_brick_stairs", 24, "keptMissing", "red_concrete_stairs"),
                change("glass", 10, "protected", null),
                change("stone_brick_wall", 0, "notPresent", null));
        List<String> lines = Texts.planLines(plan);
        assertEquals("Recolors 168 blocks (2 kinds)", lines.get(0));
        assertTrue(lines.contains("Kept: Stone brick stairs (Red concrete stairs isn't in 1.21)"), lines.toString());
        assertTrue(lines.contains("Kept for this farm: Glass"), lines.toString());
        assertTrue(lines.contains("Smooth stone: blast resistance 6 -> 1.8"), lines.toString());
        assertFalse(lines.toString().contains("Stone brick wall"));
    }

    @Test
    void plan_summary_when_nothing_changes() {
        Models.RecolorPlan plan = new Models.RecolorPlan();
        plan.changes = Arrays.asList(change("glass", 0, "notPresent", null));
        assertEquals(Arrays.asList("This farm has none of the blocks this color changes"), Texts.planLines(plan));
    }

    @Test
    void ellipsize_to_width() {
        assertEquals("abc", Texts.ellipsize("abc", 10, s -> s.length()));
        assertEquals("abcdefg...", Texts.ellipsize("abcdefghijklmnop", 10, s -> s.length()));
    }

    private static Models.Part part(String name) {
        Models.Part p = new Models.Part();
        p.name = name;
        return p;
    }

    @Test
    void parts_line() {
        Models.SchematicDetail d = new Models.SchematicDetail();
        d.parts = Arrays.asList(part("Overworld"), part("Nether"));
        assertEquals("2 parts: Overworld, Nether", Texts.partsLine(d));
        d.parts = Arrays.asList(part("Gold Farm"));
        assertEquals("", Texts.partsLine(d));
    }

    @Test
    void farm_folder_is_file_safe() {
        assertEquals("Gold Farm_ v2", Texts.farmFolder("Gold Farm: v2"));
        assertEquals("Schematic", Texts.farmFolder("  "));
    }
}
