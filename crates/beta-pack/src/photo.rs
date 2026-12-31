//! A photo, and where to load it.

use beta_core::photo::Photo;

/// One size of a photo, and where to load it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadedPhoto {
    pub photo: Photo,
    /// From small to large.
    pub images: Vec<Image>,
}
