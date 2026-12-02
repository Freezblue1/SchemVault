package com.schematicvault.mod.util;

import static org.junit.jupiter.api.Assertions.*;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.jupiter.api.Test;

class TasksTest {
    @Test
    void a_slow_request_does_not_hold_up_a_quick_one() throws Exception {
        CountDownLatch releaseSlow = new CountDownLatch(1);
        CountDownLatch quickDone = new CountDownLatch(1);
        // A download that takes a while...
        Tasks.run(() -> {
            releaseSlow.await(10, TimeUnit.SECONDS);
            return "slow";
        }, v -> { }, e -> { }, Runnable::run);
        // ...and a search started after it.
        Tasks.run(() -> "quick", v -> quickDone.countDown(), e -> { }, Runnable::run);
        try {
            assertTrue(quickDone.await(2, TimeUnit.SECONDS), "the quick request waited for the slow one");
        } finally {
            releaseSlow.countDown();
        }
    }

    @Test
    void errors_reach_the_error_handler() throws Exception {
        CountDownLatch done = new CountDownLatch(1);
        AtomicReference<Throwable> seen = new AtomicReference<>();
        Tasks.run(() -> {
            throw new IllegalStateException("boom");
        }, v -> { }, e -> {
            seen.set(e);
            done.countDown();
        }, Runnable::run);
        assertTrue(done.await(2, TimeUnit.SECONDS));
        assertEquals("boom", seen.get().getMessage());
    }
}
