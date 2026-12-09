use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use crate::cli::OpenRequest;
use crate::commands::fs::DirListing;
use crate::settings::Settings;

const CACHE_LIMIT: usize = 64;

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub cache: Mutex<DirCache>,
    pub hotkey_error: Mutex<Option<String>>,
    pub pending_open: Mutex<Option<OpenRequest>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            settings: Mutex::new(Settings::load()),
            cache: Mutex::new(DirCache::default()),
            hotkey_error: Mutex::new(None),
            pending_open: Mutex::new(None),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Default)]
pub struct DirCache {
    order: VecDeque<u64>,
    map: HashMap<u64, DirListing>,
}

impl DirCache {
    pub fn get(&mut self, key: u64) -> Option<DirListing> {
        let hit = self.map.get(&key).cloned()?;
        self.order.retain(|entry| *entry != key);
        self.order.push_back(key);
        Some(hit)
    }

    pub fn put(&mut self, key: u64, value: DirListing) {
        if self.map.insert(key, value).is_none() {
            self.order.push_back(key);
        }
        while self.order.len() > CACHE_LIMIT {
            if let Some(oldest) = self.order.pop_front() {
                self.map.remove(&oldest);
            }
        }
    }

    pub fn clear(&mut self) {
        self.order.clear();
        self.map.clear();
    }
}
