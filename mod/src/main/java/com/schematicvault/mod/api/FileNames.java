package com.schematicvault.mod.api;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Turns a server-sent file name into a safe single file name inside the Vault folder. */
public final class FileNames {
    public static final String FALLBACK = "schematic.litematic";

    private static final Pattern EXTENDED = Pattern.compile("filename\\*\\s*=\\s*([^;]+)", Pattern.CASE_INSENSITIVE);
    private static final Pattern QUOTED = Pattern.compile("filename\\s*=\\s*\"([^\"]*)\"", Pattern.CASE_INSENSITIVE);
    private static final Pattern PLAIN = Pattern.compile("filename\\s*=\\s*([^;\\s]+)", Pattern.CASE_INSENSITIVE);

    private FileNames() {
    }

    /** The name from a {@code Content-Disposition} header ({@code filename*} preferred), made safe. */
    public static String fromContentDisposition(String header) {
        if (header == null) {
            return FALLBACK;
        }
        String name = null;
        Matcher m = EXTENDED.matcher(header);
        if (m.find()) {
            String v = m.group(1).trim();
            int quotes = v.indexOf("''");
            name = percentDecode(quotes >= 0 ? v.substring(quotes + 2) : v);
        }
        if (name == null) {
            m = QUOTED.matcher(header);
            if (m.find()) {
                name = m.group(1);
            } else {
                m = PLAIN.matcher(header);
                if (m.find()) {
                    name = m.group(1);
                }
            }
        }
        return safe(name);
    }

    /** One file name: no folders, no characters Windows refuses, no leading or trailing dots. */
    public static String safe(String name) {
        if (name == null) {
            return FALLBACK;
        }
        String n = name.replace('\\', '/');
        n = n.substring(n.lastIndexOf('/') + 1);
        StringBuilder b = new StringBuilder();
        for (char c : n.toCharArray()) {
            b.append(c < 0x20 || ":*?\"<>|".indexOf(c) >= 0 ? '_' : c);
        }
        n = b.toString().trim();
        while (n.startsWith(".")) {
            n = n.substring(1);
        }
        while (n.endsWith(".") || n.endsWith(" ")) {
            n = n.substring(0, n.length() - 1);
        }
        if (n.isEmpty()) {
            return FALLBACK;
        }
        return n.toLowerCase().endsWith(".litematic") ? n : n + ".litematic";
    }

    private static String percentDecode(String s) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '%' && i + 2 < s.length()) {
                try {
                    out.write(Integer.parseInt(s.substring(i + 1, i + 3), 16));
                    i += 2;
                    continue;
                } catch (NumberFormatException ignored) {
                    // Not an escape; keep the character.
                }
            }
            byte[] bytes = String.valueOf(c).getBytes(StandardCharsets.UTF_8);
            out.write(bytes, 0, bytes.length);
        }
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }
}
