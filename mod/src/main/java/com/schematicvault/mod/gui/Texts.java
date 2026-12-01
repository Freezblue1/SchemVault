package com.schematicvault.mod.gui;

import com.schematicvault.mod.api.Models;
import java.text.NumberFormat;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.ToIntFunction;

/** Text shown on the Vault screen. Plain Java so it can be tested without the game. */
public final class Texts {
    private Texts() {
    }

    /** "minecraft:smooth_stone_slab" -> "Smooth stone slab". */
    public static String blockName(String id) {
        if (id == null || id.isEmpty()) {
            return "";
        }
        String s = id.substring(id.indexOf(':') + 1).replace('_', ' ');
        return Character.toUpperCase(s.charAt(0)) + s.substring(1);
    }

    /** "Iron Farm (1.21, Farm)" */
    public static String resultRow(Models.SchematicSummary s) {
        StringBuilder b = new StringBuilder(s.name).append(" (").append(s.mcVersion);
        if (s.categoryName != null) {
            b.append(", ").append(s.categoryName);
        }
        return b.append(')').toString();
    }

    public static String size(int[] size) {
        return Math.abs(size[0]) + " x " + Math.abs(size[1]) + " x " + Math.abs(size[2]);
    }

    public static String number(long n) {
        return NumberFormat.getIntegerInstance(Locale.US).format(n);
    }

    /** Short lines describing a recolor plan: the count, blocks kept, and farm-relevant warnings. */
    public static List<String> planLines(Models.RecolorPlan plan) {
        List<String> lines = new ArrayList<>();
        long blocks = 0;
        int kinds = 0;
        List<String> kept = new ArrayList<>();
        List<String> protectedBlocks = new ArrayList<>();
        List<String> warnings = new ArrayList<>();
        for (Models.Change c : plan.changes) {
            String kind = c.outcome == null ? "notPresent" : c.outcome.kind;
            if ("replaced".equals(kind) || "fallback".equals(kind)) {
                blocks += c.count;
                kinds++;
                for (Models.Warning w : c.warnings) {
                    warnings.add(blockName(c.source) + ": " + warning(w));
                }
            } else if ("keptMissing".equals(kind)) {
                kept.add("Kept: " + blockName(c.source) + " (" + blockName(c.outcome.target) + " isn't in " + plan.tableVersion + ")");
            } else if ("protected".equals(kind)) {
                protectedBlocks.add(blockName(c.source));
            }
        }
        if (kinds == 0 && kept.isEmpty() && protectedBlocks.isEmpty()) {
            lines.add("This farm has none of the blocks this color changes");
            return lines;
        }
        lines.add("Recolors " + number(blocks) + " blocks (" + kinds + (kinds == 1 ? " kind)" : " kinds)"));
        lines.addAll(kept);
        if (!protectedBlocks.isEmpty()) {
            lines.add("Kept for this farm: " + String.join(", ", protectedBlocks));
        }
        lines.addAll(warnings);
        return lines;
    }

    private static String warning(Models.Warning w) {
        if ("notChecked".equals(w.kind)) {
            return "not checked (" + blockName(w.block) + ")";
        }
        String what;
        switch (w.what == null ? "" : w.what) {
            case "blastResistance": what = "blast resistance"; break;
            case "spawning": what = "mob spawning"; break;
            case "transparency": what = "lets light through"; break;
            case "light": what = "light level"; break;
            case "slipperiness": what = "slippery"; break;
            default: what = w.what;
        }
        return what + " " + w.from + " -> " + w.to;
    }

    /** {@code text}, shortened with "..." to fit {@code maxWidth} as measured by {@code width}. */
    public static String ellipsize(String text, int maxWidth, ToIntFunction<String> width) {
        if (width.applyAsInt(text) <= maxWidth) {
            return text;
        }
        String s = text;
        while (!s.isEmpty() && width.applyAsInt(s + "...") > maxWidth) {
            s = s.substring(0, s.length() - 1);
        }
        return s + "...";
    }
}
