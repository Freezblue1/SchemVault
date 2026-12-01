package com.schematicvault.mod.api;

/** The contents of the app's connection.json (see docs/api.md). */
public final class ConnectionInfo {
    public int apiVersion;
    /** e.g. {@code http://127.0.0.1:51234/api/v1} */
    public String baseUrl;
    public int port;
    public String token;
    public String appVersion;
    public long pid;
    public String startedAt;
}
