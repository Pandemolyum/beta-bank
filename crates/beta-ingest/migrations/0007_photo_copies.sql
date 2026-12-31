CREATE TABLE photo_copy (
    file        text PRIMARY KEY REFERENCES commons_photo,
    -- The version of the photo that the copy shows. It is sent only if this is
    -- commons_photo.uploaded_at.
    uploaded_at timestamptz NOT NULL,
    -- The SHA-256 value of the content, and the ending: "<64 digits>.jpg".
    name        text NOT NULL,
    width       integer NOT NULL,
    height      integer NOT NULL,
    bytes       integer NOT NULL
);
CREATE INDEX photo_copy_name ON photo_copy (name);

COMMENT ON TABLE photo_copy IS
    'Copies of photos from Wikimedia Commons. Each photo has its own author and license, in commons_photo.metadata.';
