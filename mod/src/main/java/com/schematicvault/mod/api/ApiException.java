package com.schematicvault.mod.api;

/** An error answer from the API ({@code {"error": {"code", "message"}}}), a timeout or an I/O failure. */
public final class ApiException extends Exception {
    /** The API's error code, or {@code timeout} / {@code io} for problems on the way. */
    public final String code;
    /** The HTTP status, or 0 when there was no answer. */
    public final int status;

    public ApiException(String code, String message, int status) {
        super(message);
        this.code = code;
        this.status = status;
    }
}
