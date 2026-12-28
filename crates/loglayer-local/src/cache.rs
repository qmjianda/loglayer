//! 内存查询结果缓存：按字节预算 LRU 淘汰，键含源版本/计划/引擎版本。
//! 缓存只影响性能，不持有活动会话结果；淘汰不影响当前视图。

use loglayer_core::plan::PlanResult;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub entries: usize,
    pub used_bytes: u64,
    pub capacity_bytes: u64,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

struct CacheEntry {
    value: Arc<PlanResult>,
    bytes: u64,
    last_used: u64,
}

/// 单条缓存记录的固定开销估算：条目/键/Arc 控制块/分配器元数据。
/// 必须计入预算，否则空结果（位图字节数为 0）会被当作零占用导致缓存无界增长。
const ENTRY_FIXED_BYTES: u64 = std::mem::size_of::<CacheEntry>() as u64
    + std::mem::size_of::<String>() as u64
    + std::mem::size_of::<PlanResult>() as u64
    + 128;
const MAP_BUCKET_OVERHEAD_BYTES: u64 = 32;

fn entry_bytes(key: &str, value: &PlanResult) -> u64 {
    ENTRY_FIXED_BYTES
        .saturating_add(MAP_BUCKET_OVERHEAD_BYTES)
        .saturating_add(key.len() as u64)
        .saturating_add(value.byte_size())
}

pub struct PlanCache {
    capacity_bytes: u64,
    used_bytes: u64,
    clock: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
    entries: HashMap<String, CacheEntry>,
}

impl PlanCache {
    pub fn new(capacity_bytes: u64) -> Self {
        Self {
            capacity_bytes,
            used_bytes: 0,
            clock: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
            entries: HashMap::new(),
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock = self.clock.wrapping_add(1);
        self.clock
    }

    pub fn set_capacity_bytes(&mut self, capacity_bytes: u64) {
        self.capacity_bytes = capacity_bytes;
        self.evict_over_budget();
    }

    pub fn get(&mut self, key: &str) -> Option<Arc<PlanResult>> {
        let now = self.tick();
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_used = now;
            let value = entry.value.clone();
            self.hits += 1;
            Some(value)
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn insert(&mut self, key: String, value: Arc<PlanResult>) {
        let bytes = entry_bytes(&key, &value);
        if bytes > self.capacity_bytes {
            // 超大结果不进入缓存（活动会话仍持有它），但必须淘汰其余旧结果：
            // 当前活动结果已是预算内唯一应保留的最小结果集。
            let mut evicted = 0u64;
            if self.entries.remove(&key).is_some() {
                evicted += 1;
            }
            evicted += self.entries.len() as u64;
            self.entries.clear();
            self.used_bytes = 0;
            self.evictions = self.evictions.saturating_add(evicted);
            return;
        }
        if let Some(replaced) = self.entries.remove(&key) {
            self.used_bytes = self.used_bytes.saturating_sub(replaced.bytes);
        }
        let now = self.tick();
        self.entries.insert(
            key,
            CacheEntry {
                value,
                bytes,
                last_used: now,
            },
        );
        self.used_bytes = self.used_bytes.saturating_add(bytes);
        self.evict_over_budget();
    }

    fn evict_over_budget(&mut self) {
        while self.used_bytes > self.capacity_bytes {
            let oldest_key = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| key.clone());
            let Some(key) = oldest_key else { break };
            if let Some(evicted) = self.entries.remove(&key) {
                self.used_bytes = self.used_bytes.saturating_sub(evicted.bytes);
                self.evictions += 1;
            }
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.used_bytes = 0;
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            entries: self.entries.len(),
            used_bytes: self.used_bytes,
            capacity_bytes: self.capacity_bytes,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loglayer_core::bitmap::LineBitmap;

    fn plan_of(matches: Vec<u64>, universe: u64) -> Arc<PlanResult> {
        Arc::new(PlanResult {
            universe,
            base: None,
            matches: Arc::new(LineBitmap::from_sorted_indices(universe, matches)),
            visible: None,
            visible_len: universe,
        })
    }

    #[test]
    fn lru_evicts_oldest_and_keeps_active_results() {
        let sample = plan_of((0..1000).step_by(4).collect(), 4000);
        let bytes = entry_bytes("a", &sample);
        assert!(bytes > 0);
        let mut cache = PlanCache::new(bytes * 2);
        let active = sample.clone();
        cache.insert("a".into(), plan_of((0..1000).step_by(4).collect(), 4000));
        cache.insert("b".into(), plan_of((1..1000).step_by(4).collect(), 4000));
        assert_eq!(cache.stats().entries, 2);
        assert!(cache.get("a").is_some());
        assert!(cache.get("a").is_some());
        cache.insert("c".into(), plan_of((2..1000).step_by(4).collect(), 4000));
        let stats = cache.stats();
        assert_eq!(stats.entries, 2);
        assert_eq!(stats.evictions, 1);
        assert!(stats.used_bytes <= stats.capacity_bytes);
        // 最近使用的 a 仍命中，最久未用 b 被淘汰
        assert!(cache.get("a").is_some());
        assert!(cache.get("b").is_none());
        assert_eq!(cache.stats().misses, 1);
        // 活动会话结果不受淘汰影响
        assert_eq!(active.matches.count(), 250);
    }

    #[test]
    fn version_keys_miss_and_capacity_shrink_evicts() {
        let mut cache = PlanCache::new(1024 * 1024);
        cache.insert("v1|plan".into(), plan_of(vec![1, 2, 3], 100));
        cache.insert("v2|plan".into(), plan_of(vec![1, 2, 3], 100));
        assert!(cache.get("v1|plan").is_some());
        assert!(cache.get("v2|plan").is_some());
        cache.set_capacity_bytes(0);
        let stats = cache.stats();
        assert_eq!(stats.entries, 0);
        assert_eq!(stats.used_bytes, 0);
        assert!(stats.evictions >= 2);
        cache.clear();
        assert_eq!(cache.stats().entries, 0);
    }

    #[test]
    fn oversized_result_is_not_cached() {
        let mut cache = PlanCache::new(16);
        let entry = plan_of((0..100).collect(), 100);
        assert!(entry.byte_size() > 16);
        cache.insert("big".into(), entry.clone());
        assert!(cache.get("big").is_none());
        assert_eq!(cache.stats().used_bytes, 0);
        // 仍可被活动会话持有
        assert_eq!(entry.matches.count(), 100);
    }

    #[test]
    fn zero_byte_plan_results_are_accounted_and_evicted() {
        let empty = || plan_of(Vec::new(), 1000);
        assert_eq!(empty().byte_size(), 0, "空位图自身字节数为 0 是本用例前提");
        let mut cache = PlanCache::new(512);
        for index in 0..20 {
            cache.insert(format!("empty-key-{index}"), empty());
        }
        let stats = cache.stats();
        assert!(
            stats.entries <= 1,
            "空结果也必须按条目开销计入预算并触发淘汰，实际 entries={}",
            stats.entries
        );
        assert!(stats.used_bytes <= stats.capacity_bytes);
        assert!(stats.evictions >= 19, "实际 evictions={}", stats.evictions);
        assert!(cache.get("empty-key-19").is_some());
        assert!(cache.get("empty-key-0").is_none());
    }

    #[test]
    fn oversized_active_result_evicts_stale_entries() {
        let small = plan_of(vec![1, 2, 3], 100);
        let mut cache = PlanCache::new(400);
        cache.insert("small".into(), small);
        assert_eq!(cache.stats().entries, 1);

        let big = plan_of((0..2000).collect(), 4000);
        assert!(big.byte_size() > 400);
        cache.insert("big".into(), big);

        let stats = cache.stats();
        assert_eq!(stats.entries, 0, "活动结果超限时须淘汰其余旧结果");
        assert_eq!(stats.used_bytes, 0);
        assert_eq!(stats.evictions, 1);
        assert!(cache.get("small").is_none());
    }

    #[test]
    fn cache_budget_counts_entry_and_key_overhead() {
        let value = plan_of(vec![1, 2, 3], 100);
        let mut cache = PlanCache::new(1024);
        cache.insert("k".into(), value.clone());
        let stats = cache.stats();
        assert!(
            stats.used_bytes > value.byte_size(),
            "缓存占用必须包含条目/键/Arc 固定开销：used={} payload={}",
            stats.used_bytes,
            value.byte_size()
        );
        assert!(stats.used_bytes <= stats.capacity_bytes);
    }
}
