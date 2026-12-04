package com.schematicvault.mod.api;

import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.List;

/** JSON shapes from docs/api.md. Unknown fields are ignored, so newer apps stay compatible. */
public final class Models {
    private Models() {
    }

    public static final class Status {
        public String app;
        public String appVersion;
        public int apiVersion;
        public int schematicCount;
    }

    public static final class Category {
        public String id;
        public String name;
        public int sortOrder;
        public int schematicCount;
    }

    public static final class Option {
        public String id;
        public String label;
        public String color;
        public String iconItem;
    }

    public static final class Field {
        public String id;
        public String categoryId;
        public String name;
        public String kind;
        public List<Option> options = new ArrayList<>();
    }

    public static final class SavedFilter {
        public String id;
        public String name;
        public int sortOrder;
    }

    public static final class SchematicSummary {
        public String id;
        public String name;
        public String author;
        public String mcVersion;
        public int[] size = new int[3];
        public long blockCount;
        public boolean hasPreview;
        public String categoryId;
        public String categoryName;
        public boolean favorite;
    }

    public static final class Page {
        public List<SchematicSummary> items = new ArrayList<>();
        public int total;
        public int limit;
        public int offset;
        /** Set by the client: the app didn't know this game version, so it was searched without one. */
        public transient boolean compatibilityDropped;
        /** Set by the client: the version label actually used (e.g. "26.1.x" for 26.1.2), or null. */
        public transient String compatibleWithUsed;
    }

    public static final class Material {
        public String itemId;
        public long count;
    }

    public static final class FieldValueEntry {
        public String fieldId;
        /** {@code {"kind": …, "value": …}} */
        public JsonObject value;
    }

    /** One file of a farm that has several (for example one per dimension). */
    public static final class Part {
        public String id;
        public String name;
        public String mcVersion;
        public int[] size = new int[3];
        public long blockCount;
    }

    public static final class SchematicDetail {
        public String id;
        public String name;
        public String author;
        public String description;
        public String notes;
        public String mcVersion;
        public int mcDataVersion;
        public int[] size = new int[3];
        public long blockCount;
        public int regionCount;
        public String originalFilename;
        public String categoryId;
        public String categoryName;
        public boolean favorite;
        public List<Material> materials = new ArrayList<>();
        public List<FieldValueEntry> fieldValues = new ArrayList<>();
        /** The farm's parts (one file each); one for most farms. */
        public List<Part> parts = new ArrayList<>();
        /** A path under the API's server, or null. */
        public String previewUrl;
    }

    public static final class SchemeLine {
        public String source;
        public String target;
        public String fallback;
    }

    public static final class Scheme {
        public String key;
        public String name;
        public boolean builtin;
        public List<SchemeLine> lines = new ArrayList<>();
    }

    public static final class Outcome {
        /** replaced, fallback, keptMissing, protected or notPresent */
        public String kind;
        public String target;
    }

    public static final class Warning {
        /** changes or notChecked */
        public String kind;
        public String what;
        public String from;
        public String to;
        public String block;
    }

    public static final class Change {
        public String source;
        public long count;
        public Outcome outcome;
        public List<Warning> warnings = new ArrayList<>();
    }

    public static final class RecolorPlan {
        public String tableVersion;
        public String tableNote;
        public List<Change> changes = new ArrayList<>();
    }
}
