//! Makes maps and sets without `collect`.
//!
//! `collect` sorts the entries first, and gets its own sorting code for each type. That was
//! more than a fifth of the WASM package. The result is the same: of several entries with the
//! same key, the last one stays.

use std::collections::{BTreeMap, BTreeSet};

pub fn to_map<K: Ord, V>(entries: impl IntoIterator<Item = (K, V)>) -> BTreeMap<K, V> {
    let mut map = BTreeMap::new();
    map.extend(entries);
    map
}

pub fn to_set<T: Ord>(entries: impl IntoIterator<Item = T>) -> BTreeSet<T> {
    let mut set = BTreeSet::new();
    set.extend(entries);
    set
}
