//! Everything that this crate exports to TypeScript.
//!
//! Compiled only for `wasm32-unknown-unknown`. JSON texts are the only exchange. The package
//! also has the exports of `beta-core` and its start function, which writes panic messages
//! to the console, so there must be no second one here.

use wasm_bindgen::prelude::*;

use crate::reader::Reader;
use crate::search::{Question, SearchIndex};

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

/// Finds climbs and areas in several packs, with the texts that the server sends. It keeps what
/// it needs, so the packs can be freed. TypeScript must call `free()`.
#[wasm_bindgen]
pub struct PackSearch(SearchIndex);

#[wasm_bindgen]
impl PackSearch {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> PackSearch {
        PackSearch(SearchIndex::default())
    }

    /// What an earlier pack already has is skipped, so add the newest one first.
    pub fn add(&mut self, pack: &PackReader) {
        pack.0.add_to(&mut self.0);
    }

    /// `question` is the part of an address after `?`, as for `/v1/search`. `undefined` if it
    /// can't be read.
    pub fn answer(&self, question: &str) -> Option<String> {
        self.0.answer(&Question::read(question)?)
    }
}
