package com.schematicvault.mod.api;

/** The Schematic Vault app isn't running (no connection file, a stale one, or nothing listening). */
public final class NotRunningException extends Exception {
    public NotRunningException(String reason) {
        super(reason);
    }

    public NotRunningException(String reason, Throwable cause) {
        super(reason, cause);
    }
}
