package com.schematicvault.mod.api;

import com.google.gson.Gson;
import com.google.gson.JsonObject;
import com.google.gson.JsonParseException;
import com.google.gson.reflect.TypeToken;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.UnsupportedEncodingException;
import java.lang.reflect.Type;
import java.net.ConnectException;
import java.net.HttpURLConnection;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Collections;
import java.util.List;
import java.util.Map;

/**
 * Client for the app's local API (docs/api.md). Blocking: call it from a background thread.
 * Reads the connection file on every request, so an app restart (new port and token) is picked up.
 */
public final class VaultApi {
    /** How the client finds the app; usually {@code () -> ConnectionFile.readChecked(ConnectionFile.locate())}. */
    public interface ConnectionSource {
        ConnectionInfo get() throws NotRunningException;
    }

    public static final int DEFAULT_CONNECT_TIMEOUT_MS = 2000;
    public static final int DEFAULT_READ_TIMEOUT_MS = 10000;

    private final ConnectionSource source;
    private final int connectTimeoutMs;
    private final int readTimeoutMs;
    private final Gson gson = new Gson();

    public VaultApi(ConnectionSource source, int connectTimeoutMs, int readTimeoutMs) {
        this.source = source;
        this.connectTimeoutMs = connectTimeoutMs;
        this.readTimeoutMs = readTimeoutMs;
    }

    public VaultApi(ConnectionSource source) {
        this(source, DEFAULT_CONNECT_TIMEOUT_MS, DEFAULT_READ_TIMEOUT_MS);
    }

    public static VaultApi forThisComputer() {
        return new VaultApi(() -> ConnectionFile.readChecked(ConnectionFile.locate()));
    }

    // ---- endpoints ----

    public Models.Status status() throws NotRunningException, ApiException {
        return getJson("/status", Collections.<String, String>emptyMap(), Models.Status.class);
    }

    public List<Models.Category> categories() throws NotRunningException, ApiException {
        return getJson("/categories", Collections.<String, String>emptyMap(), new TypeToken<List<Models.Category>>() {}.getType());
    }

    public List<Models.Field> fields(String categoryId) throws NotRunningException, ApiException {
        Map<String, String> q = categoryId == null ? Collections.<String, String>emptyMap() : Collections.singletonMap("category", categoryId);
        return getJson("/fields", q, new TypeToken<List<Models.Field>>() {}.getType());
    }

    public List<Models.SavedFilter> savedFilters() throws NotRunningException, ApiException {
        return getJson("/saved-filters", Collections.<String, String>emptyMap(), new TypeToken<List<Models.SavedFilter>>() {}.getType());
    }

    /**
     * One page of results. If the app doesn't know the game version in {@code compatibleWith}, it
     * tries the version's line ("26.1.2" -> "26.1.x"), then searches without a version and sets
     * {@code compatibilityDropped}.
     */
    public Models.Page search(SearchParams params) throws NotRunningException, ApiException {
        if (params.compatibleWith == null) {
            return getJson("/schematics", params.toQuery(), Models.Page.class);
        }
        String[] labels = {params.compatibleWith, lineOf(params.compatibleWith), null};
        for (String label : labels) {
            if (label == null) {
                break;
            }
            SearchParams p = params.copy();
            p.compatibleWith = label;
            try {
                Models.Page page = getJson("/schematics", p.toQuery(), Models.Page.class);
                page.compatibleWithUsed = label;
                return page;
            } catch (ApiException e) {
                boolean unknownVersion = "bad_request".equals(e.code) && e.getMessage() != null
                        && e.getMessage().contains("unknown Minecraft version");
                if (!unknownVersion) {
                    throw e;
                }
            }
        }
        SearchParams without = params.copy();
        without.compatibleWith = null;
        Models.Page page = getJson("/schematics", without.toQuery(), Models.Page.class);
        page.compatibilityDropped = true;
        return page;
    }

    /** "26.1.2" -> "26.1.x", "1.21.11" -> "1.21.x"; null when the label is already a line or too short. */
    static String lineOf(String label) {
        String[] parts = label.split("\\.");
        if (parts.length < 2 || label.endsWith(".x")) {
            return null;
        }
        return parts[0] + "." + parts[1] + ".x";
    }

    public Models.SchematicDetail schematic(String id) throws NotRunningException, ApiException {
        return getJson("/schematics/" + encode(id), Collections.<String, String>emptyMap(), Models.SchematicDetail.class);
    }

    public byte[] previewPng(String id) throws NotRunningException, ApiException {
        return call("/schematics/" + encode(id) + "/preview.png", Collections.<String, String>emptyMap()).body;
    }

    public List<Models.Scheme> schemes() throws NotRunningException, ApiException {
        return getJson("/schemes", Collections.<String, String>emptyMap(), new TypeToken<List<Models.Scheme>>() {}.getType());
    }

    public Models.RecolorPlan recolorPlan(String id, String scheme) throws NotRunningException, ApiException {
        return getJson("/schematics/" + encode(id) + "/recolor", Collections.singletonMap("scheme", scheme), Models.RecolorPlan.class);
    }

    /**
     * Downloads the file (recolored when {@code scheme} isn't null) into {@code dir}, named as the
     * server says but never outside {@code dir}. Replaces a file of the same name. Returns its path.
     */
    public Path download(String id, String scheme, Path dir) throws NotRunningException, ApiException {
        return download(id, scheme, null, dir);
    }

    /** Like {@link #download(String, String, Path)}, for one part of the farm ({@code part} null = the first). */
    public Path download(String id, String scheme, String part, Path dir) throws NotRunningException, ApiException {
        Map<String, String> q = new java.util.LinkedHashMap<>();
        if (part != null) {
            q.put("part", part);
        }
        if (scheme != null) {
            q.put("scheme", scheme);
        }
        Response r = call("/schematics/" + encode(id) + "/file", q);
        Path folder = dir.toAbsolutePath().normalize();
        Path target = folder.resolve(FileNames.fromContentDisposition(r.contentDisposition)).normalize();
        if (!folder.equals(target.getParent())) {
            target = folder.resolve(FileNames.FALLBACK);
        }
        try {
            Files.createDirectories(folder);
            Path tmp = Files.createTempFile(folder, ".download-", ".tmp");
            try {
                Files.write(tmp, r.body);
                try {
                    Files.move(tmp, target, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
                } catch (AtomicMoveNotSupportedException e) {
                    Files.move(tmp, target, StandardCopyOption.REPLACE_EXISTING);
                }
            } finally {
                Files.deleteIfExists(tmp);
            }
        } catch (IOException e) {
            throw new ApiException("io", "couldn't save the file: " + e.getMessage(), 0);
        }
        return target;
    }

    // ---- plumbing ----

    /** GET {@code path} (under the API base) and parse the JSON answer as {@code type}. */
    public <T> T getJson(String path, Map<String, String> query, Type type) throws NotRunningException, ApiException {
        Response r = call(path, query);
        try {
            T value = gson.fromJson(new String(r.body, StandardCharsets.UTF_8), type);
            if (value == null) {
                throw new ApiException("bad_response", "the app sent an empty answer", r.status);
            }
            return value;
        } catch (JsonParseException e) {
            throw new ApiException("bad_response", "the app sent an answer this mod doesn't understand", r.status);
        }
    }

    private static final class Response {
        int status;
        byte[] body;
        String contentDisposition;
    }

    /** One request, retried once with a freshly read connection file if the token was refused. */
    private Response call(String path, Map<String, String> query) throws NotRunningException, ApiException {
        Response r = once(source.get(), path, query);
        if (r.status == 401) {
            r = once(source.get(), path, query);
        }
        if (r.status >= 400) {
            throw error(r);
        }
        return r;
    }

    private Response once(ConnectionInfo info, String path, Map<String, String> query) throws NotRunningException, ApiException {
        HttpURLConnection c;
        try {
            c = (HttpURLConnection) new URL(info.baseUrl + path + queryString(query)).openConnection();
        } catch (IOException e) {
            throw new NotRunningException("the connection file has a bad address", e);
        }
        c.setConnectTimeout(connectTimeoutMs);
        c.setReadTimeout(readTimeoutMs);
        c.setInstanceFollowRedirects(false);
        c.setRequestProperty("Authorization", "Bearer " + info.token);
        c.setRequestProperty("Accept", "application/json, image/png, application/octet-stream");
        try {
            // Failing to even connect to a local server means it isn't running (on Windows a closed
            // port can take ~2 s to refuse, so a connect timeout counts too).
            c.connect();
        } catch (ConnectException | SocketTimeoutException e) {
            throw new NotRunningException("nothing is listening at " + info.baseUrl, e);
        } catch (IOException e) {
            throw new NotRunningException("couldn't connect to the app: " + e.getMessage(), e);
        }
        try {
            Response r = new Response();
            r.status = c.getResponseCode();
            InputStream in = r.status >= 400 ? c.getErrorStream() : c.getInputStream();
            r.body = in == null ? new byte[0] : readAll(in);
            r.contentDisposition = c.getHeaderField("Content-Disposition");
            return r;
        } catch (SocketTimeoutException e) {
            throw new ApiException("timeout", "Schematic Vault didn't answer in time", 0);
        } catch (IOException e) {
            throw new ApiException("io", "the connection to the app failed: " + e.getMessage(), 0);
        } finally {
            c.disconnect();
        }
    }

    private ApiException error(Response r) {
        try {
            JsonObject root = gson.fromJson(new String(r.body, StandardCharsets.UTF_8), JsonObject.class);
            JsonObject err = root.getAsJsonObject("error");
            return new ApiException(err.get("code").getAsString(), err.get("message").getAsString(), r.status);
        } catch (RuntimeException e) {
            return new ApiException("http_" + r.status, "the app answered with status " + r.status, r.status);
        }
    }

    private static String queryString(Map<String, String> query) {
        if (query.isEmpty()) {
            return "";
        }
        StringBuilder b = new StringBuilder();
        for (Map.Entry<String, String> e : query.entrySet()) {
            b.append(b.length() == 0 ? '?' : '&').append(encode(e.getKey())).append('=').append(encode(e.getValue()));
        }
        return b.toString();
    }

    private static String encode(String s) {
        try {
            return URLEncoder.encode(s, "UTF-8");
        } catch (UnsupportedEncodingException e) {
            throw new IllegalStateException(e);
        }
    }

    private static byte[] readAll(InputStream in) throws IOException {
        try (InputStream input = in) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[16384];
            int n;
            while ((n = input.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
            return out.toByteArray();
        }
    }
}
