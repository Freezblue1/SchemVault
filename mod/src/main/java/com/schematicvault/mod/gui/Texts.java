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

    /** "2 parts: Overworld, Nether", or empty for a one-part farm. */
    public static String partsLine(Models.SchematicDetail d) {
        if (d.parts == null || d.parts.size() < 2) {
            return "";
        }
        StringBuilder b = new StringBuilder(d.parts.size() + " parts: ");
        for (int i = 0; i < d.parts.size(); i++) {
            b.append(i == 0 ? "" : ", ").append(d.parts.get(i).name);
        }
        return b.toString();
    }

    /** A folder name for a farm's parts: characters Windows doesn't allow become "_". */
    public static String farmFolder(String name) {
        StringBuilder b = new StringBuilder();
        for (char c : (name == null ? "" : name).toCharArray()) {
            b.append(c < 0x20 || "<>:\"/\\|?*".indexOf(c) >= 0 ? '_' : c);
        }
        String n = b.toString().trim();
        while (n.startsWith(".")) {
            n = n.substring(1);
        }
        while (n.endsWith(".") || n.endsWith(" ")) {
            n = n.substring(0, n.length() - 1);
        }
        return n.isEmpty() ? "Schematic" : n;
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
