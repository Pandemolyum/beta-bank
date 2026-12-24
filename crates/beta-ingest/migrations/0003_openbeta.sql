CREATE TABLE openbeta_object (
    kind          text NOT NULL CHECK (kind IN ('area', 'climb')),
    uuid          uuid NOT NULL,
    -- The area that contains it. Empty for a country.
    parent        uuid,
    -- Empty for the areas above a region.
    region        text,
    fields        jsonb NOT NULL,
    place         geometry(Point, 4326),
    synced_at     timestamptz NOT NULL,
    missing_since timestamptz,
    PRIMARY KEY (kind, uuid)
);

ALTER TABLE import_run ADD COLUMN source text NOT NULL DEFAULT 'osm'
    CHECK (source IN ('osm', 'openbeta'));
ALTER TABLE import_run ALTER COLUMN source DROP DEFAULT;

COMMENT ON TABLE openbeta_object IS
    'OpenBeta, CC0 1.0, https://creativecommons.org/publicdomain/zero/1.0/';
COMMENT ON TABLE source_link IS
    'Contains matches calculated from OpenBeta and © OpenStreetMap contributors, ODbL 1.0, https://opendatacommons.org/licenses/odbl/1-0/';
