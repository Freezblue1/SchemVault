package com.schematicvault.mod.api;

import static org.junit.jupiter.api.Assertions.*;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Collections;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class VaultApiTest {
    @TempDir Path dir;
    HttpServer server;
    /** The token the fake server currently accepts. */
    final AtomicReference<String> token = new AtomicReference<>("t1");
    /** The last query string the fake server saw on /schematics. */
    final AtomicReference<String> lastQuery = new AtomicReference<>();
    /** The last query string the fake server saw on a file download. */
    final AtomicReference<String> fileQuery = new AtomicReference<>();
    int port;

    @BeforeEach
    void start() throws IOException {
        server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        port = server.getAddress().getPort();
        server.createContext("/api/v1/", this::handle);
        server.start();
    }

    @AfterEach
    void stop() {
        server.stop(0);
    }

    private void handle(HttpExchange ex) throws IOException {
        String path = ex.getRequestURI().getPath();
        String query = ex.getRequestURI().getRawQuery();
        if (!("Bearer " + token.get()).equals(ex.getRequestHeaders().getFirst("Authorization"))) {
            send(ex, 401, "{\"error\":{\"code\":\"unauthorized\",\"message\":\"missing or wrong token\"}}");
            return;
        }
        switch (path) {
            case "/api/v1/status":
                send(ex, 200, "{\"app\":\"Schematic Vault\",\"appVersion\":\"0.5.0\",\"apiVersion\":1,\"schematicCount\":2,\"extra\":true}");
                return;
            case "/api/v1/schematics":
                lastQuery.set(query);
                if (query != null && (query.contains("compatibleWith=26.4") || query.contains("compatibleWith=26.1.2"))) {
                    send(ex, 400, "{\"error\":{\"code\":\"bad_request\",\"message\":\"unknown Minecraft version: 26.4\"}}");
                    return;
                }
                send(ex, 200, "{\"items\":[{\"id\":\"a1\",\"name\":\"Iron Farm\",\"author\":\"x\",\"mcVersion\":\"1.21\","
                        + "\"size\":[9,8,7],\"blockCount\":42,\"hasPreview\":false,\"categoryId\":null,\"categoryName\":null,"
                        + "\"favorite\":true,\"fieldValues\":[]}],\"total\":7,\"limit\":1,\"offset\":2}");
                return;
            case "/api/v1/schematics/two":
                send(ex, 200, "{\"id\":\"two\",\"name\":\"Gold Farm\",\"mcVersion\":\"26.2\",\"size\":[1,2,3],"
                        + "\"parts\":[{\"id\":\"p1\",\"name\":\"Overworld\",\"mcVersion\":\"26.2\",\"size\":[10,20,30],\"blockCount\":5},"
                        + "{\"id\":\"p2\",\"name\":\"Nether\",\"mcVersion\":\"26.2\",\"size\":[4,5,6],\"blockCount\":7}],\"partCount\":2}");
                return;
            case "/api/v1/schematics/a1/file":
                fileQuery.set(query);
                ex.getResponseHeaders().add("Content-Disposition",
                        "attachment; filename=\"72k___v2 (Gray).litematic\"; filename*=UTF-8''72k%E5%B2%A9%E6%B5%86%E6%9C%BAv2%20%28Gray%29%2Elitematic");
                sendBytes(ex, 200, new byte[] {1, 2, 3});
                return;
            case "/api/v1/schematics/evil/file":
                ex.getResponseHeaders().add("Content-Disposition", "attachment; filename=\"../../x.litematic\"");
                sendBytes(ex, 200, new byte[] {9});
                return;
            case "/api/v1/schematics/missing":
                send(ex, 404, "{\"error\":{\"code\":\"not_found\",\"message\":\"no schematic with that id\"}}");
                return;
            case "/api/v1/slow":
                try {
                    Thread.sleep(1500);
                } catch (InterruptedException ignored) {
                }
                send(ex, 200, "{}");
                return;
            default:
                send(ex, 404, "{\"error\":{\"code\":\"not_found\",\"message\":\"no such endpoint\"}}");
        }
    }

    private static void send(HttpExchange ex, int status, String json) throws IOException {
        ex.getResponseHeaders().add("Content-Type", "application/json");
        sendBytes(ex, status, json.getBytes(StandardCharsets.UTF_8));
    }

    private static void sendBytes(HttpExchange ex, int status, byte[] body) throws IOException {
        ex.sendResponseHeaders(status, body.length);
        try (OutputStream os = ex.getResponseBody()) {
            os.write(body);
        }
    }

    private Path writeConnection(String tok, long pid) throws IOException {
        Path file = dir.resolve("connection.json");
        String json = "{\"apiVersion\":1,\"baseUrl\":\"http://127.0.0.1:" + port + "/api/v1\",\"port\":" + port
                + ",\"token\":\"" + tok + "\",\"appVersion\":\"0.5.0\",\"pid\":" + pid + ",\"startedAt\":\"2026-12-01T10:00:00Z\"}";
        Files.write(file, json.getBytes(StandardCharsets.UTF_8));
        return file;
    }

    private static long ownPid() {
        return ProcessHandle.current().pid();
    }

    private VaultApi api(Path file) {
        return new VaultApi(() -> ConnectionFile.readChecked(file), 2000, 1000);
    }

    // ---- connection file ----

    @Test
    void reads_connection_file() throws Exception {
        ConnectionInfo info = ConnectionFile.read(writeConnection("t1", ownPid()));
        assertEquals(1, info.apiVersion);
        assertEquals("http://127.0.0.1:" + port + "/api/v1", info.baseUrl);
        assertEquals("t1", info.token);
        assertEquals(ownPid(), info.pid);
    }

    @Test
    void missing_file_means_not_running() {
        assertThrows(NotRunningException.class, () -> ConnectionFile.read(dir.resolve("nope.json")));
        assertThrows(NotRunningException.class, () -> api(dir.resolve("nope.json")).status());
    }

    @Test
    void bad_json_means_not_running() throws IOException {
        Path file = dir.resolve("connection.json");
        Files.write(file, "{not json".getBytes(StandardCharsets.UTF_8));
        assertThrows(NotRunningException.class, () -> ConnectionFile.read(file));
    }

    @Test
    void stale_pid_means_not_running() throws Exception {
        // A pid far above anything Windows or Linux hands out.
        Path file = writeConnection("t1", 4_000_000_000L);
        assertEquals(Boolean.FALSE, ProcessCheck.isRunning(4_000_000_000L));
        assertEquals(Boolean.TRUE, ProcessCheck.isRunning(ownPid()));
        assertThrows(NotRunningException.class, () -> ConnectionFile.readChecked(file));
    }

    @Test
    void refused_connection_means_not_running() throws Exception {
        Path file = writeConnection("t1", ownPid());
        server.stop(0);
        assertThrows(NotRunningException.class, () -> api(file).status());
    }

    @Test
    void token_rotation_retries_once() throws Exception {
        Path file = writeConnection("t1", ownPid());
        VaultApi api = api(file);
        assertEquals(2, api.status().schematicCount);
        // The app restarted with a new token and rewrote the file.
        token.set("t2");
        writeConnection("t2", ownPid());
        assertEquals("Schematic Vault", api.status().app);
        // A token that's still wrong after re-reading gives up with the API's error.
        token.set("t3");
        ApiException e = assertThrows(ApiException.class, api::status);
        assertEquals("unauthorized", e.code);
        assertEquals(401, e.status);
    }

    // ---- requests ----

    @Test
    void search_sends_parameters_and_parses_page() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        SearchParams p = new SearchParams();
        p.search = "iron farm";
        p.category = "none";
        p.savedFilter = "s1";
        p.compatibleWith = "1.21.11";
        p.limit = 1;
        p.offset = 2;
        Models.Page page = api.search(p);
        String q = lastQuery.get();
        assertTrue(q.contains("search=iron+farm") || q.contains("search=iron%20farm"), q);
        assertTrue(q.contains("category=none"), q);
        assertTrue(q.contains("savedFilter=s1"), q);
        assertTrue(q.contains("compatibleWith=1.21.11"), q);
        assertTrue(q.contains("limit=1") && q.contains("offset=2"), q);
        assertEquals(7, page.total);
        assertEquals(1, page.items.size());
        Models.SchematicSummary s = page.items.get(0);
        assertEquals("Iron Farm", s.name);
        assertArrayEquals(new int[] {9, 8, 7}, s.size);
        assertTrue(s.favorite);
        assertFalse(page.compatibilityDropped);
    }

    @Test
    void unknown_version_label_falls_back() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        SearchParams p = new SearchParams();
        p.compatibleWith = "26.4";
        Models.Page page = api.search(p);
        assertTrue(page.compatibilityDropped);
        assertNull(page.compatibleWithUsed);
        assertEquals(7, page.total);
        assertFalse(lastQuery.get() != null && lastQuery.get().contains("compatibleWith"), lastQuery.get());
    }

    @Test
    void version_label_falls_back_to_line() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        SearchParams p = new SearchParams();
        p.compatibleWith = "26.1.2";
        Models.Page page = api.search(p);
        assertFalse(page.compatibilityDropped);
        assertEquals("26.1.x", page.compatibleWithUsed);
        assertTrue(lastQuery.get().contains("compatibleWith=26.1.x"), lastQuery.get());
    }

    @Test
    void download_writes_file_with_server_name() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        Path vault = dir.resolve("Vault");
        Path saved = api.download("a1", "builtin:gray", vault);
        assertEquals(vault.resolve("72k岩浆机v2 (Gray).litematic"), saved);
        assertArrayEquals(new byte[] {1, 2, 3}, Files.readAllBytes(saved));
        // Downloading again replaces it, leaving no temp files behind.
        api.download("a1", "builtin:gray", vault);
        assertEquals(1, Files.list(vault).count());
    }

    @Test
    void download_name_cannot_escape_folder() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        Path vault = dir.resolve("Vault");
        Path saved = api.download("evil", null, vault);
        assertEquals(vault, saved.getParent());
        assertEquals("x.litematic", saved.getFileName().toString());
        assertEquals("x.litematic", FileNames.fromContentDisposition("attachment; filename=\"..\\..\\x.litematic\""));
        assertEquals("a_b.litematic", FileNames.fromContentDisposition("attachment; filename=\"a:b\""));
        assertEquals("schematic.litematic", FileNames.fromContentDisposition(null));
        assertEquals("schematic.litematic", FileNames.fromContentDisposition("attachment; filename=\"..\""));
    }

    @Test
    void api_error_carries_code_and_message() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        ApiException e = assertThrows(ApiException.class, () -> api.schematic("missing"));
        assertEquals("not_found", e.code);
        assertEquals(404, e.status);
        assertEquals("no schematic with that id", e.getMessage());
    }

    @Test
    void slow_server_times_out() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        ApiException e = assertThrows(ApiException.class, () -> api.getJson("/slow", Collections.emptyMap(), Object.class));
        assertEquals("timeout", e.code);
    }

    @Test
    void parts_are_parsed() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        Models.SchematicDetail d = api.schematic("two");
        assertEquals(2, d.parts.size());
        assertEquals("p2", d.parts.get(1).id);
        assertEquals("Nether", d.parts.get(1).name);
        assertArrayEquals(new int[] {4, 5, 6}, d.parts.get(1).size);
        assertEquals(7, d.parts.get(1).blockCount);
    }

    @Test
    void download_passes_the_part() throws Exception {
        VaultApi api = api(writeConnection("t1", ownPid()));
        api.download("a1", "builtin:gray", "p2", dir.resolve("Vault"));
        String q = fileQuery.get();
        assertTrue(q.contains("part=p2") && q.contains("scheme=builtin%3Agray"), q);
        api.download("a1", null, null, dir.resolve("Vault"));
        assertTrue(fileQuery.get() == null || !fileQuery.get().contains("part="), fileQuery.get());
    }
}
