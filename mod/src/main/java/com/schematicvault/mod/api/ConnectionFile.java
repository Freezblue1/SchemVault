package com.schematicvault.mod.api;

import com.google.gson.Gson;
import com.google.gson.JsonParseException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Locale;

/** Finds and reads the connection.json the app writes while it runs. */
public final class ConnectionFile {
    /** Overrides the location, for testing against a throwaway library. */
    public static final String OVERRIDE_PROPERTY = "schematicvault.connection";

    private static final String FOLDER = "com.schematicvault.app";
    private static final String NAME = "connection.json";

    private ConnectionFile() {
    }

    /** Where the app writes the file on this platform (see docs/api.md). */
    public static Path locate() {
        String override = System.getProperty(OVERRIDE_PROPERTY);
        if (override != null && !override.trim().isEmpty()) {
            return Paths.get(override.trim());
        }
        String os = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        String home = System.getProperty("user.home", ".");
        if (os.contains("win")) {
            String appData = System.getenv("APPDATA");
            Path base = appData != null ? Paths.get(appData) : Paths.get(home, "AppData", "Roaming");
            return base.resolve(FOLDER).resolve(NAME);
        }
        if (os.contains("mac")) {
            return Paths.get(home, "Library", "Application Support", FOLDER, NAME);
        }
        String xdg = System.getenv("XDG_CONFIG_HOME");
        Path base = xdg != null && !xdg.isEmpty() ? Paths.get(xdg) : Paths.get(home, ".config");
        return base.resolve(FOLDER).resolve(NAME);
    }

    /** Reads the file; a missing, unreadable or incomplete file means the app isn't running. */
    public static ConnectionInfo read(Path file) throws NotRunningException {
        String text;
        try {
            text = new String(Files.readAllBytes(file), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new NotRunningException("no connection file at " + file, e);
        }
        ConnectionInfo info;
        try {
            info = new Gson().fromJson(text, ConnectionInfo.class);
        } catch (JsonParseException e) {
            throw new NotRunningException("the connection file is damaged", e);
        }
        if (info == null || isBlank(info.baseUrl) || isBlank(info.token)) {
            throw new NotRunningException("the connection file is incomplete");
        }
        return info;
    }

    /** Like {@link #read}, and also treats a file whose app process has ended as "not running". */
    public static ConnectionInfo readChecked(Path file) throws NotRunningException {
        ConnectionInfo info = read(file);
        if (Boolean.FALSE.equals(ProcessCheck.isRunning(info.pid))) {
            throw new NotRunningException("the app that wrote the connection file has closed");
        }
        return info;
    }

    private static boolean isBlank(String s) {
        return s == null || s.trim().isEmpty();
    }
}
