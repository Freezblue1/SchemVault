package com.schematicvault.mod.gui;

import static org.junit.jupiter.api.Assertions.*;

import org.junit.jupiter.api.Test;

class PagingTest {
    @Test
    void rows_fit_the_height_and_layout() {
        // Wide: the list starts at 56, the pager takes the bottom 52, rows are 22 high.
        assertEquals(15, Paging.rowsPerPage(440, 854));
        // Narrow windows put the filters on two lines, so the list starts lower.
        assertEquals(14, Paging.rowsPerPage(440, 500));
        // Never fewer than three.
        assertEquals(3, Paging.rowsPerPage(100, 854));
    }

    @Test
    void a_resize_that_changes_the_rows_needs_a_new_page() {
        assertTrue(Paging.needsNewPage(15, Paging.rowsPerPage(300, 854)));
        assertTrue(Paging.needsNewPage(15, Paging.rowsPerPage(600, 854)));
        assertFalse(Paging.needsNewPage(15, Paging.rowsPerPage(445, 854)));
        // Nothing searched yet: the first search happens anyway.
        assertFalse(Paging.needsNewPage(0, 15));
    }
}
