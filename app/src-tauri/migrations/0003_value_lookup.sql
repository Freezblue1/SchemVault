-- Filters and sorts look up one schematic's values for one field. Without this index SQLite
-- picked (field_id, num_value) and read every value of the field for each schematic.
CREATE INDEX field_values_schematic_field ON field_values (schematic_id, field_id);
DROP INDEX field_values_schematic;
