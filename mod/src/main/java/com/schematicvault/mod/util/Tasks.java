package com.schematicvault.mod.util;

import java.util.concurrent.Callable;
import java.util.concurrent.Executor;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;

/** Runs API calls off the game's threads and hands results back on the client thread. */
public final class Tasks {
    /** A few threads, so a long download doesn't hold up searches; callers drop out-of-date answers. */
    private static final int THREADS = 3;
    private static final AtomicInteger COUNT = new AtomicInteger();
    private static final ExecutorService BACKGROUND = Executors.newFixedThreadPool(THREADS, r -> {
        Thread t = new Thread(r, "Schematic Vault API " + COUNT.incrementAndGet());
        t.setDaemon(true);
        return t;
    });

    private Tasks() {
    }

    /**
     * Runs {@code work} in the background, then {@code onSuccess} or {@code onError} through
     * {@code clientThread} (the game's main-thread executor; a direct executor in tests).
     */
    public static <T> void run(Callable<T> work, Consumer<T> onSuccess, Consumer<Throwable> onError, Executor clientThread) {
        BACKGROUND.execute(() -> {
            try {
                T value = work.call();
                clientThread.execute(() -> onSuccess.accept(value));
            } catch (Throwable t) {
                clientThread.execute(() -> onError.accept(t));
            }
        });
    }
}
