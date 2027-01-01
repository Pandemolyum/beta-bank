-- The current map file of each region. The file is in the folder BETA_MAPS.
CREATE TABLE map_file (
    region      text PRIMARY KEY,
    -- The region, the time of the data and the SHA-256 value of the content.
    name        text NOT NULL,
    bytes       integer NOT NULL CHECK (bytes > 0),
    south       double precision NOT NULL,
    west        double precision NOT NULL,
    north       double precision NOT NULL,
    east        double precision NOT NULL,
    -- Of the OSM data in it.
    data_time   timestamptz NOT NULL,
    -- The Protomaps build that it was cut from, such as 20270101.pmtiles.
    build       text NOT NULL,
    imported_at timestamptz NOT NULL DEFAULT now()
);

COMMENT ON TABLE map_file IS
    'Cuts of Protomaps builds. Contains information from OpenStreetMap, © OpenStreetMap contributors, ODbL 1.0, and ESA WorldCover, CC BY 4.0.';
