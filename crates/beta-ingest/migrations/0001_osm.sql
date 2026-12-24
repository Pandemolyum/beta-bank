-- A new database does not have the extension, also not in this image.
CREATE EXTENSION IF NOT EXISTS postgis;

CREATE TABLE import_run (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    region      text NOT NULL,
    data_time   timestamptz NOT NULL,
    imported_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE osm_object (
    kind          text NOT NULL CHECK (kind IN ('node', 'way', 'relation')),
    osm_id        bigint NOT NULL,
    version       integer NOT NULL,
    edited_at     timestamptz NOT NULL,
    tags          jsonb NOT NULL,
    place         geometry(Point, 4326) NOT NULL,
    node_ids      bigint[] NOT NULL,
    synced_at     timestamptz NOT NULL,
    missing_since timestamptz,
    PRIMARY KEY (kind, osm_id)
);
CREATE INDEX osm_object_place ON osm_object USING gist (place);

-- A member can be an object that is not in osm_object, so there is no foreign key.
CREATE TABLE osm_member (
    relation_id bigint NOT NULL,
    position    integer NOT NULL,
    kind        text NOT NULL CHECK (kind IN ('node', 'way', 'relation')),
    osm_id      bigint NOT NULL,
    role        text NOT NULL,
    PRIMARY KEY (relation_id, position)
);

CREATE TABLE climbing_id (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    what       text NOT NULL CHECK (what IN ('route', 'area')),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE source_link (
    source  text NOT NULL,
    id      uuid NOT NULL REFERENCES climbing_id,
    is_main boolean NOT NULL,
    PRIMARY KEY (source, id)
);
CREATE UNIQUE INDEX source_link_main_source ON source_link (source) WHERE is_main;
CREATE UNIQUE INDEX source_link_main_id ON source_link (id) WHERE is_main;
