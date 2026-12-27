ALTER TABLE osm_object ADD COLUMN region text;
UPDATE osm_object SET region = 'red-river-gorge';
ALTER TABLE osm_object ALTER COLUMN region SET NOT NULL;
CREATE INDEX osm_object_region ON osm_object (region);

-- Empty for the areas above a region, because several regions can share them.
ALTER TABLE tree_link ADD COLUMN region text;
UPDATE tree_link t SET region = 'red-river-gorge' WHERE NOT EXISTS (
    SELECT FROM source_link l
    JOIN openbeta_object o ON l.source = 'openbeta/' || o.kind || '/' || o.uuid
    WHERE l.id = t.child AND l.is_main AND o.kind = 'area' AND o.region IS NULL
);
CREATE INDEX tree_link_region ON tree_link (region);
