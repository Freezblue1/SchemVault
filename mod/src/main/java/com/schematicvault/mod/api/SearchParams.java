package com.schematicvault.mod.api;

import java.util.LinkedHashMap;
import java.util.Map;

/** Query parameters for {@code GET /schematics}; null means "not set". */
public final class SearchParams {
    public String search;
    /** A category id, or {@code none}. */
    public String category;
    public String savedFilter;
    /** A version label such as {@code 1.21.11} or {@code 26.2}. */
    public String compatibleWith;
    public String sort;
    public Integer limit;
    public Integer offset;

    public SearchParams copy() {
        SearchParams p = new SearchParams();
        p.search = search;
        p.category = category;
        p.savedFilter = savedFilter;
        p.compatibleWith = compatibleWith;
        p.sort = sort;
        p.limit = limit;
        p.offset = offset;
        return p;
    }

    Map<String, String> toQuery() {
        Map<String, String> q = new LinkedHashMap<>();
        put(q, "search", search);
        put(q, "category", category);
        put(q, "savedFilter", savedFilter);
        put(q, "compatibleWith", compatibleWith);
        put(q, "sort", sort);
        if (limit != null) {
            q.put("limit", String.valueOf(limit));
        }
        if (offset != null) {
            q.put("offset", String.valueOf(offset));
        }
        return q;
    }

    private static void put(Map<String, String> q, String key, String value) {
        if (value != null && !value.trim().isEmpty()) {
            q.put(key, value.trim());
        }
    }
}
