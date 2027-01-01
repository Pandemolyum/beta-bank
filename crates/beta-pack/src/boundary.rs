//! Everything that this crate exports to TypeScript.
//!
//! Compiled only for `wasm32-unknown-unknown`. JSON texts are the only exchange. The package
//! also has the exports of `beta-core` and its start function, which writes panic messages
//! to the console, so there must be no second one here.

use wasm_bindgen::prelude::*;

use crate::reader::Reader;

/// Answers from a pack, with the texts that the server sends. It lives in Rust's memory, so
/// TypeScript must call `free()`.
#[wasm_bindgen]
pub struct PackReader(Reader);

#[wasm_bindgen]
impl PackReader {
    /// `images` is put before the name of each image. Throws an error with the message
    /// `other format: …` or `damaged: …`.
    pub fn read(pack: &str, images: &str) -> Result<PackReader, JsError> {
        Ok(PackReader(Reader::new(pack, images)?))
    }

    /// `undefined` if the area is not inside.
    pub fn area(&self, id: &str) -> Option<String> {
        self.0.area(id)
    }

    /// `undefined` if the climb is not inside.
    pub fn route(&self, id: &str) -> Option<String> {
        self.0.route(id)
    }

    /// `undefined` if no climb inside has a line on the photo.
    pub fn photo(&self, file: &str) -> Option<String> {
        self.0.photo(file)
    }

    /// What is inside, as JSON. `undefined` if it can't be written.
    pub fn contents(&self) -> Option<String> {
        self.0.contents()
    }
}
