package com.schematicvault.mod.gui;

/** How many result rows the browser shows for a screen size. Kept free of game classes so it can be tested. */
final class Paging {
    static final int NARROW_WIDTH = 560;
    private static final int ROW_HEIGHT = 22;
    private static final int PAGER_SPACE = 52;

    private Paging() {
    }

    /** Where the result list starts: lower on narrow screens, where the filters take two lines. */
    static int listTop(int width) {
        return width < NARROW_WIDTH ? 80 : 56;
    }

    /** Rows that fit between the list's top and the pager; at least three. */
    static int rowsPerPage(int height, int width) {
        return Math.max(3, (height - listTop(width) - PAGER_SPACE) / ROW_HEIGHT);
    }

    /** Whether the page shown (fetched with {@code shownLimit} rows, 0 = none yet) no longer fits. */
    static boolean needsNewPage(int shownLimit, int rows) {
        return shownLimit != 0 && shownLimit != rows;
    }
}
