CREATE TABLE tree_link (
    child      uuid NOT NULL REFERENCES climbing_id,
    -- Empty for an area with nothing above it.
    parent     uuid REFERENCES climbing_id,
    -- The order along the wall. Any number that OpenBeta can have.
    wall_order bigint,
    is_placed  boolean NOT NULL,
    UNIQUE NULLS NOT DISTINCT (child, parent)
);
CREATE INDEX tree_link_parent ON tree_link (parent);
-- To load all objects of an ID.
CREATE INDEX source_link_id ON source_link (id);

COMMENT ON TABLE tree_link IS
    'Calculated from OpenBeta and © OpenStreetMap contributors, ODbL 1.0, https://opendatacommons.org/licenses/odbl/1-0/';
