use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use shared::data::indexed_key::IndexedKey;
use std::hash::Hash;

use crate::game::utils::json::LoadJsonFromFile;

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(transparent)]
#[serde(bound(
    serialize = "K: Serialize, T: Serialize",
    deserialize = "K: serde::de::DeserializeOwned + Eq + Hash, T: serde::de::DeserializeOwned"
))]
pub struct IndexedStore<K, T>(IndexMap<IndexedKey<K>, T>);

impl<K, T> IndexedStore<K, T>
where
    K: Clone + Eq + Hash,
{
    pub fn iter(&self) -> indexmap::map::Iter<'_, IndexedKey<K>, T> {
        self.0.iter()
    }

    pub fn values(&self) -> indexmap::map::Values<'_, IndexedKey<K>, T> {
        self.0.values()
    }

    pub fn get(&self, id: &IndexedKey<K>) -> Option<&T> {
        if let Some(key) = id.key()
            && let Some((_stored_id, value)) = self.0.get_index(key)
        // TODO: Trust and remove for faster speed?
        // && stored_id == id
        {
            return Some(value);
        }

        self.0.get(id)
    }

    pub fn attach_key(&self, id: &mut IndexedKey<K>) {
        if let Some(key) = id.key()
            && let Some((stored_id, _)) = self.0.get_index(key)
            && *stored_id == *id
        {
            return;
        }

        if let Some(key) = self.0.get_index_of(id) {
            id.attach_key(key)
        }
    }

    pub fn id_with_key(&self, mut id: IndexedKey<K>) -> IndexedKey<K> {
        self.attach_key(&mut id);
        id
    }

    pub fn into_indexed_keys(self) -> Self {
        self.0
            .into_iter()
            .enumerate()
            .map(|(key, (id, value))| (id.with_key(key), value))
            .collect()
    }

    pub fn contains_key(&self, id: &IndexedKey<K>) -> bool {
        if let Some(key) = id.key()
            && let Some((stored_id, _)) = self.0.get_index(key)
            && stored_id == id
        {
            return true;
        }

        self.0.contains_key(id)
    }
}

impl<K, T> IntoIterator for IndexedStore<K, T> {
    type Item = (IndexedKey<K>, T);
    type IntoIter = indexmap::map::IntoIter<IndexedKey<K>, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<K, T> FromIterator<(IndexedKey<K>, T)> for IndexedStore<K, T>
where
    K: Eq + Hash,
{
    fn from_iter<I: IntoIterator<Item = (IndexedKey<K>, T)>>(iter: I) -> Self {
        Self(IndexMap::from_iter(iter))
    }
}

impl<K, T> LoadJsonFromFile for IndexedStore<K, T>
where
    K: serde::de::DeserializeOwned + Eq + Hash + Send + Sync + 'static,
    T: LoadJsonFromFile,
{
}
