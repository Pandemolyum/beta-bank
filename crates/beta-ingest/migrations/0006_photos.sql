CREATE TABLE photo_link (
    -- As beta-core writes it, without "File:".
    file   text NOT NULL,
    climb  uuid NOT NULL REFERENCES climbing_id,
    region text NOT NULL,
    PRIMARY KEY (file, climb)
);
CREATE INDEX photo_link_region ON photo_link (region);

CREATE TABLE commons_photo (
    -- The name that OSM uses.
    file          text PRIMARY KEY,
    uploaded_at   timestamptz NOT NULL,
    width         integer NOT NULL,
    height        integer NOT NULL,
    -- [{ "width": 960, "height": 341, "url": "https://…" }], from small to large.
    images        jsonb NOT NULL,
    -- The fields for the credit, unchanged. They contain HTML.
    metadata      jsonb NOT NULL,
    synced_at     timestamptz NOT NULL,
    missing_since timestamptz
);

ALTER TABLE import_run DROP CONSTRAINT import_run_source_check;
ALTER TABLE import_run ADD CONSTRAINT import_run_source_check
    CHECK (source IN ('osm', 'openbeta', 'commons'));

COMMENT ON TABLE photo_link IS
    'Calculated from © OpenStreetMap contributors, ODbL 1.0, https://opendatacommons.org/licenses/odbl/1-0/';
COMMENT ON TABLE commons_photo IS
    'From Wikimedia Commons. Each photo has its own author and license, in the column metadata.';
