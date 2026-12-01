package com.schematicvault.mod.api;

import java.lang.reflect.Method;
import java.util.Optional;

/** Whether a process is still running. Uses Java 9's ProcessHandle when present (not on Java 8). */
public final class ProcessCheck {
    private ProcessCheck() {
    }

    /** {@code TRUE} or {@code FALSE}, or {@code null} when this Java can't tell (or the pid is unknown). */
    public static Boolean isRunning(long pid) {
        if (pid <= 0) {
            return null;
        }
        try {
            Class<?> handle = Class.forName("java.lang.ProcessHandle");
            Optional<?> found = (Optional<?>) handle.getMethod("of", long.class).invoke(null, pid);
            if (!found.isPresent()) {
                return Boolean.FALSE;
            }
            Method alive = handle.getMethod("isAlive");
            return (Boolean) alive.invoke(found.get());
        } catch (ReflectiveOperationException | RuntimeException e) {
            return null;
        }
    }
}
