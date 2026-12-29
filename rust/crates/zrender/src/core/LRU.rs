// Ported from zrender/src/core/LRU.ts — keep in sync with upstream
//! LRU Cache

use std::collections::HashMap;

/// upstream keeps a linked list. Here each entry knows when it was last used, and a full cache looks for the oldest one.
pub struct LRU<T> {
    _map: HashMap<Box<str>, (T, u64)>,
    _maxSize: usize,
    _clock: u64,
}

impl<T: Clone> LRU<T> {
    pub fn new(maxSize: usize) -> LRU<T> {
        LRU { _map: HashMap::new(), _maxSize: maxSize, _clock: 0 }
    }

    /// Returns the removed value.
    pub fn put(&mut self, key: &str, value: T) -> Option<T> {
        if self._map.contains_key(key) {
            return None;
        }
        let mut removed = None;
        if self._map.len() >= self._maxSize {
            // Remove the least recently used
            let oldest = self._map.iter().min_by_key(|(_, (_, used))| *used).map(|(k, _)| k.clone());
            removed = oldest.and_then(|k| self._map.remove(&k)).map(|(v, _)| v);
        }
        self._clock += 1;
        self._map.insert(key.into(), (value, self._clock));
        removed
    }

    pub fn get(&mut self, key: &str) -> Option<T> {
        let (value, used) = self._map.get_mut(key)?;
        // Mark as latest used
        self._clock += 1;
        *used = self._clock;
        Some(value.clone())
    }

    pub fn clear(&mut self) {
        self._map.clear();
    }

    pub fn len(&self) -> usize {
        self._map.len()
    }

    pub fn is_empty(&self) -> bool {
        self._map.is_empty()
    }
}
