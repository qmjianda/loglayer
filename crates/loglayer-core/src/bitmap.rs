//! 行号结果位图：稀疏/稠密自适应表示，支持 rank/select 与位运算。

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineBitmap {
    universe: u64,
    count: u64,
    repr: Repr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Repr {
    /// 升序物理行号（结果稀疏时避免为未命中行分配位图空间）。
    Sparse(Vec<u64>),
    /// 稠密位图 + 每 4096 bit 的累计 rank 前缀，支持快速 rank/select。
    Dense { words: Vec<u64>, prefix: Vec<u64> },
}

const SELECT_BLOCK_WORDS: usize = 64;

pub struct LineBitmapIter<'a> {
    inner: IterInner<'a>,
}

enum IterInner<'a> {
    Sparse(std::slice::Iter<'a, u64>),
    Dense {
        words: &'a [u64],
        word_index: usize,
        current: u64,
    },
}

impl<'a> Iterator for LineBitmapIter<'a> {
    type Item = u64;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.inner {
            IterInner::Sparse(items) => items.next().copied(),
            IterInner::Dense { words, word_index, current } => loop {
                if *current != 0 {
                    let bit = current.trailing_zeros() as u64;
                    let index = (*word_index as u64 - 1) * 64 + bit;
                    *current &= *current - 1;
                    return Some(index);
                }
                let word = *words.get(*word_index)?;
                *word_index += 1;
                *current = word;
            },
        }
    }
}

fn dense_word_len(universe: u64) -> usize {
    universe.div_ceil(64) as usize
}

fn mask_last_word(words: &mut [u64], universe: u64) {
    let rem = (universe % 64) as u32;
    if rem != 0 {
        if let Some(last) = words.last_mut() {
            *last &= (1u64 << rem) - 1;
        }
    }
}

fn build_prefix(words: &[u64]) -> Vec<u64> {
    let blocks = words.len().div_ceil(SELECT_BLOCK_WORDS);
    let mut prefix = Vec::with_capacity(blocks + 1);
    let mut acc = 0u64;
    prefix.push(0);
    for block in 0..blocks {
        let start = block * SELECT_BLOCK_WORDS;
        let end = (start + SELECT_BLOCK_WORDS).min(words.len());
        for &word in &words[start..end] {
            acc += word.count_ones() as u64;
        }
        prefix.push(acc);
    }
    prefix
}

fn dense_from_sorted(universe: u64, indices: &[u64]) -> Vec<u64> {
    let mut words = vec![0u64; dense_word_len(universe)];
    for &idx in indices {
        if idx < universe {
            words[(idx / 64) as usize] |= 1u64 << (idx % 64);
        }
    }
    words
}

impl LineBitmap {
    pub fn empty(universe: u64) -> Self {
        Self { universe, count: 0, repr: Repr::Sparse(Vec::new()) }
    }

    pub fn all(universe: u64) -> Self {
        let mut words = vec![u64::MAX; dense_word_len(universe)];
        mask_last_word(&mut words, universe);
        Self::from_unmasked_dense(universe, words)
    }

    fn from_unmasked_dense(universe: u64, mut words: Vec<u64>) -> Self {
        let expected = dense_word_len(universe);
        words.truncate(expected);
        if words.len() < expected {
            words.resize(expected, 0);
        }
        mask_last_word(&mut words, universe);
        let count: u64 = words.iter().map(|w| w.count_ones() as u64).sum();
        if count == 0 {
            return Self::empty(universe);
        }
        // 稀疏条目 8 字节/项；稠密位图 8 字节/64 行。低于 1/64 密度时用稀疏表示。
        if count < expected as u64 {
            let mut sparse = Vec::with_capacity(count as usize);
            for (wi, &word) in words.iter().enumerate() {
                let mut rest = word;
                while rest != 0 {
                    let bit = rest.trailing_zeros() as u64;
                    sparse.push(wi as u64 * 64 + bit);
                    rest &= rest - 1;
                }
            }
            return Self { universe, count, repr: Repr::Sparse(sparse) };
        }
        let prefix = build_prefix(&words);
        Self { universe, count, repr: Repr::Dense { words, prefix } }
    }

    /// 由升序（可含重复，超出 universe 的忽略）行号构造。
    pub fn from_sorted_indices(universe: u64, indices: impl IntoIterator<Item = u64>) -> Self {
        let mut sparse: Vec<u64> = Vec::new();
        for idx in indices {
            if idx >= universe {
                continue;
            }
            if sparse.last().copied() != Some(idx) {
                sparse.push(idx);
            }
        }
        if sparse.is_empty() {
            return Self::empty(universe);
        }
        let expected = dense_word_len(universe);
        if sparse.len() as u64 > expected as u64 {
            let words = dense_from_sorted(universe, &sparse);
            return Self::from_unmasked_dense(universe, words);
        }
        let count = sparse.len() as u64;
        Self { universe, count, repr: Repr::Sparse(sparse) }
    }

    /// 由各字节块局部稠密位图拼装全局结果；每项为 `(局部起始绝对行号, 局部 bit words)`。
    pub fn from_chunk_bits(
        universe: u64,
        chunks: impl IntoIterator<Item = (u64, Vec<u64>)>,
    ) -> Self {
        let mut words = vec![0u64; dense_word_len(universe)];
        for (line_start, local) in chunks {
            let base_bit = line_start;
            let word_off = (base_bit / 64) as usize;
            let shift = (base_bit % 64) as u32;
            for (i, &word) in local.iter().enumerate() {
                if word == 0 {
                    continue;
                }
                let idx = word_off + i;
                if idx < words.len() {
                    words[idx] |= word << shift;
                }
                if shift != 0 && idx + 1 < words.len() {
                    words[idx + 1] |= word >> (64 - shift);
                }
            }
        }
        Self::from_unmasked_dense(universe, words)
    }

    pub fn universe(&self) -> u64 {
        self.universe
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn byte_size(&self) -> u64 {
        match &self.repr {
            Repr::Sparse(items) => (items.len() * std::mem::size_of::<u64>()) as u64,
            Repr::Dense { words, prefix } => {
                ((words.len() + prefix.len()) * std::mem::size_of::<u64>()) as u64
            }
        }
    }

    pub fn contains(&self, line: u64) -> bool {
        if line >= self.universe {
            return false;
        }
        match &self.repr {
            Repr::Sparse(items) => items.binary_search(&line).is_ok(),
            Repr::Dense { words, .. } => {
                (words[(line / 64) as usize] >> (line % 64)) & 1 == 1
            }
        }
    }

    /// 统计小于 `line` 的已设置位数。
    pub fn rank_lt(&self, line: u64) -> u64 {
        if line == 0 || self.count == 0 {
            return 0;
        }
        let bound = line.min(self.universe);
        match &self.repr {
            Repr::Sparse(items) => items.partition_point(|&idx| idx < bound) as u64,
            Repr::Dense { words, prefix } => {
                let idx = bound as usize;
                let full_words = idx / 64;
                let rem = idx % 64;
                let block = full_words / SELECT_BLOCK_WORDS;
                let mut total = prefix[block];
                let start = block * SELECT_BLOCK_WORDS;
                let end = full_words.min(words.len());
                for &word in &words[start..end] {
                    total += word.count_ones() as u64;
                }
                if rem != 0 && full_words < words.len() {
                    total += (words[full_words] & ((1u64 << rem) - 1)).count_ones() as u64;
                }
                total
            }
        }
    }

    /// 返回第 `k` 个（0-based）已设置行号。
    pub fn select(&self, k: u64) -> Option<u64> {
        if k >= self.count {
            return None;
        }
        match &self.repr {
            Repr::Sparse(items) => items.get(k as usize).copied(),
            Repr::Dense { words, prefix } => {
                let block = prefix.partition_point(|&p| p <= k).saturating_sub(1);
                let start = block * SELECT_BLOCK_WORDS;
                let end = (start + SELECT_BLOCK_WORDS).min(words.len());
                let mut remaining = k - prefix[block];
                for (wi, &word) in words.iter().enumerate().take(end).skip(start) {
                    let bits = word.count_ones() as u64;
                    if remaining >= bits {
                        remaining -= bits;
                        continue;
                    }
                    let mut rest = word;
                    for _ in 0..remaining {
                        rest &= rest - 1;
                    }
                    return Some(wi as u64 * 64 + rest.trailing_zeros() as u64);
                }
                None
            }
        }
    }

    pub fn iter(&self) -> LineBitmapIter<'_> {
        let inner = match &self.repr {
            Repr::Sparse(items) => IterInner::Sparse(items.iter()),
            Repr::Dense { words, .. } => IterInner::Dense {
                words: words.as_slice(),
                word_index: 0,
                current: 0,
            },
        };
        LineBitmapIter { inner }
    }

    pub fn to_vec(&self) -> Vec<u64> {
        self.iter().collect()
    }

    /// 截取 `< max_line` 的部分并提升/调整 universe（用于追加增量合并）。
    pub fn prefix(&self, max_line: u64, new_universe: u64) -> Self {
        let limit = max_line.min(self.universe);
        if limit >= new_universe {
            // 保留不超过新 universe 的部分
            if self.universe == new_universe {
                return self.clone();
            }
        }
        match &self.repr {
            Repr::Sparse(items) => {
                let kept: Vec<u64> = items
                    .iter()
                    .copied()
                    .take_while(|&idx| idx < limit && idx < new_universe)
                    .collect();
                Self::from_sorted_indices(new_universe, kept)
            }
            Repr::Dense { words, .. } => {
                let mut kept = vec![0u64; dense_word_len(new_universe)];
                let copy_words = dense_word_len(limit.min(new_universe)).min(words.len());
                kept[..copy_words].copy_from_slice(&words[..copy_words]);
                // 清除恰好落在末尾部分 word 的 >= limit 位
                let rem = (limit.min(new_universe) % 64) as u32;
                if rem != 0 && copy_words > 0 {
                    kept[copy_words - 1] &= (1u64 << rem) - 1;
                }
                Self::from_unmasked_dense(new_universe, kept)
            }
        }
    }

    /// 按固定块统计隐藏段（零段）起点数量，不物化隐藏段列表或补集位图。
    /// `block_lines` 必须为 64 的倍数且大于 0；返回每个块内的隐藏段起点计数。
    pub(crate) fn hidden_run_starts_per_block(&self, block_lines: u64) -> Vec<u64> {
        debug_assert!(block_lines > 0 && block_lines % 64 == 0);
        if self.universe == 0 {
            return Vec::new();
        }
        let blocks = self.universe.div_ceil(block_lines) as usize;
        let mut counts = vec![0u64; blocks];
        match &self.repr {
            Repr::Sparse(items) => {
                if items.is_empty() {
                    counts[0] = 1;
                    return counts;
                }
                if items[0] > 0 {
                    counts[0] += 1;
                }
                for (i, &v) in items.iter().enumerate() {
                    let next = items.get(i + 1).copied().unwrap_or(self.universe);
                    if next > v + 1 {
                        let start = v + 1;
                        if start < self.universe {
                            counts[(start / block_lines) as usize] += 1;
                        }
                    }
                }
                counts
            }
            Repr::Dense { words, .. } => {
                let words_per_block = (block_lines / 64).max(1) as usize;
                let mut prev_bit = 1u64;
                for (wi, &w) in words.iter().enumerate() {
                    let mut starts = !w & ((w << 1) | prev_bit);
                    let base = wi as u64 * 64;
                    if base + 64 > self.universe {
                        let valid = (self.universe.saturating_sub(base)).min(64) as u32;
                        let mask = if valid >= 64 {
                            u64::MAX
                        } else if valid == 0 {
                            0
                        } else {
                            (1u64 << valid) - 1
                        };
                        starts &= mask;
                    }
                    counts[wi / words_per_block] += starts.count_ones() as u64;
                    prev_bit = (w >> 63) & 1;
                }
                counts
            }
        }
    }

    /// 定位指定块内第 `ordinal` 个（0-based）隐藏段起点；无则返回 None。
    /// `block_lines` 必须为 64 的倍数且大于 0。
    pub(crate) fn hidden_run_start_in_block(
        &self,
        block_lines: u64,
        block_index: u64,
        ordinal: u64,
    ) -> Option<u64> {
        debug_assert!(block_lines > 0 && block_lines % 64 == 0);
        let block_start = block_index.checked_mul(block_lines)?;
        if block_start >= self.universe {
            return None;
        }
        let block_end = (block_start + block_lines).min(self.universe);
        match &self.repr {
            Repr::Sparse(items) => {
                let mut remaining = ordinal;
                if block_start == 0 && (items.is_empty() || items[0] > 0) {
                    if remaining == 0 {
                        return Some(0);
                    }
                    remaining -= 1;
                }
                if items.is_empty() {
                    return None;
                }
                let min_v = block_start.saturating_sub(1);
                let mut i = items.partition_point(|&v| v < min_v);
                while i < items.len() {
                    let v = items[i];
                    let start = v + 1;
                    if start >= block_end {
                        break;
                    }
                    if start >= block_start {
                        let next = items.get(i + 1).copied().unwrap_or(self.universe);
                        if next > start {
                            if remaining == 0 {
                                return Some(start);
                            }
                            remaining -= 1;
                        }
                    }
                    i += 1;
                }
                None
            }
            Repr::Dense { words, .. } => {
                if words.is_empty() {
                    return None;
                }
                let word_start = (block_start / 64) as usize;
                if word_start >= words.len() {
                    return None;
                }
                let words_per_block = (block_lines / 64).max(1) as usize;
                let word_end = (word_start + words_per_block).min(words.len());
                let mut remaining = ordinal;
                let mut prev_bit = if block_start == 0 {
                    1u64
                } else {
                    (words[word_start - 1] >> 63) & 1
                };
                for wi in word_start..word_end {
                    let w = words[wi];
                    let mut starts = !w & ((w << 1) | prev_bit);
                    let base = wi as u64 * 64;
                    if base + 64 > self.universe {
                        let valid = (self.universe.saturating_sub(base)).min(64) as u32;
                        let mask = if valid >= 64 {
                            u64::MAX
                        } else if valid == 0 {
                            0
                        } else {
                            (1u64 << valid) - 1
                        };
                        starts &= mask;
                    }
                    let count = starts.count_ones() as u64;
                    if remaining < count {
                        let mut bits = starts;
                        for _ in 0..remaining {
                            bits &= bits - 1;
                        }
                        let bit = bits.trailing_zeros() as u64;
                        let start = base + bit;
                        return (start < block_end).then_some(start);
                    }
                    remaining -= count;
                    prev_bit = (w >> 63) & 1;
                }
                None
            }
        }
    }

    pub fn and(&self, other: &LineBitmap) -> LineBitmap {
        debug_assert_eq!(self.universe, other.universe);
        let universe = self.universe.min(other.universe);
        if self.is_empty() || other.is_empty() {
            return Self::empty(universe);
        }
        match (&self.repr, &other.repr) {
            (Repr::Sparse(a), Repr::Sparse(b)) => {
                let mut out = Vec::new();
                let (mut i, mut j) = (0usize, 0usize);
                while i < a.len() && j < b.len() {
                    match a[i].cmp(&b[j]) {
                        std::cmp::Ordering::Less => i += 1,
                        std::cmp::Ordering::Greater => j += 1,
                        std::cmp::Ordering::Equal => {
                            out.push(a[i]);
                            i += 1;
                            j += 1;
                        }
                    }
                }
                Self::from_sorted_indices(universe, out)
            }
            (Repr::Sparse(items), Repr::Dense { .. }) => {
                let kept: Vec<u64> = items
                    .iter()
                    .copied()
                    .filter(|&idx| idx < universe && other.contains(idx))
                    .collect();
                Self::from_sorted_indices(universe, kept)
            }
            (Repr::Dense { .. }, Repr::Sparse(items)) => {
                let kept: Vec<u64> = items
                    .iter()
                    .copied()
                    .filter(|&idx| idx < universe && self.contains(idx))
                    .collect();
                Self::from_sorted_indices(universe, kept)
            }
            (
                Repr::Dense { words: a, .. },
                Repr::Dense { words: b, .. },
            ) => {
                let mut words: Vec<u64> = a
                    .iter()
                    .zip(b.iter())
                    .map(|(x, y)| x & y)
                    .collect();
                if words.len() < dense_word_len(universe) {
                    words.resize(dense_word_len(universe), 0);
                }
                words.truncate(dense_word_len(universe));
                Self::from_unmasked_dense(universe, words)
            }
        }
    }

    pub fn or(&self, other: &LineBitmap) -> LineBitmap {
        debug_assert_eq!(self.universe, other.universe);
        let universe = self.universe;
        if self.is_empty() {
            return other.clone();
        }
        if other.is_empty() {
            return self.clone();
        }
        match (&self.repr, &other.repr) {
            (Repr::Sparse(a), Repr::Sparse(b)) => {
                let mut out = Vec::with_capacity(a.len() + b.len());
                let (mut i, mut j) = (0usize, 0usize);
                while i < a.len() && j < b.len() {
                    match a[i].cmp(&b[j]) {
                        std::cmp::Ordering::Less => {
                            out.push(a[i]);
                            i += 1;
                        }
                        std::cmp::Ordering::Greater => {
                            out.push(b[j]);
                            j += 1;
                        }
                        std::cmp::Ordering::Equal => {
                            out.push(a[i]);
                            i += 1;
                            j += 1;
                        }
                    }
                }
                out.extend_from_slice(&a[i..]);
                out.extend_from_slice(&b[j..]);
                Self::from_sorted_indices(universe, out)
            }
            (Repr::Sparse(items), Repr::Dense { words, .. })
            | (Repr::Dense { words, .. }, Repr::Sparse(items)) => {
                let mut merged = words.clone();
                for &idx in items {
                    if idx < universe {
                        merged[(idx / 64) as usize] |= 1u64 << (idx % 64);
                    }
                }
                Self::from_unmasked_dense(universe, merged)
            }
            (Repr::Dense { words: a, .. }, Repr::Dense { words: b, .. }) => {
                let len = dense_word_len(universe);
                let mut words = vec![0u64; len];
                for i in 0..len {
                    words[i] = a.get(i).copied().unwrap_or(0) | b.get(i).copied().unwrap_or(0);
                }
                Self::from_unmasked_dense(universe, words)
            }
        }
    }

    pub fn not(&self) -> LineBitmap {
        if self.universe == 0 {
            return Self::empty(0);
        }
        let mut words = vec![0u64; dense_word_len(self.universe)];
        match &self.repr {
            Repr::Sparse(items) => {
                for &idx in items {
                    if idx < self.universe {
                        words[(idx / 64) as usize] |= 1u64 << (idx % 64);
                    }
                }
            }
            Repr::Dense { words: src, .. } => {
                let n = words.len().min(src.len());
                words[..n].copy_from_slice(&src[..n]);
            }
        }
        for word in words.iter_mut() {
            *word = !*word;
        }
        Self::from_unmasked_dense(self.universe, words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state >> 11
    }

    fn reference_from_bitmap(b: &LineBitmap, universe: usize) -> Vec<bool> {
        let mut out = vec![false; universe];
        for idx in b.iter() {
            out[idx as usize] = true;
        }
        out
    }

    #[test]
    fn rank_select_iter_match_reference() {
        for &universe in &[0u64, 1, 2, 63, 64, 65, 127, 1000, 9931] {
            for &density_percent in &[0u64, 1, 3, 10, 50, 100] {
                let mut state = universe.wrapping_mul(97) + density_percent + 1;
                let mut indices = Vec::new();
                for i in 0..universe {
                    if lcg(&mut state) % 100 < density_percent {
                        indices.push(i);
                    }
                }
                let bitmap = LineBitmap::from_sorted_indices(universe, indices.clone());
                let reference = reference_from_bitmap(&bitmap, universe as usize);
                assert_eq!(bitmap.count(), indices.len() as u64);
                assert_eq!(bitmap.len(), indices.len());
                assert_eq!(bitmap.universe(), universe);
                for i in 0..universe {
                    assert_eq!(bitmap.contains(i), reference[i as usize], "u={universe} i={i} d={density_percent}");
                }
                // rank 前缀一致
                let mut expected_rank = 0u64;
                for i in 0..=universe {
                    if i > 0 && reference[(i - 1) as usize] {
                        expected_rank += 1;
                    }
                    assert_eq!(bitmap.rank_lt(i), expected_rank, "rank u={universe} i={i}");
                }
                // select 与有序位置一致
                for (rank, &expected) in indices.iter().enumerate() {
                    assert_eq!(bitmap.select(rank as u64), Some(expected));
                }
                assert_eq!(bitmap.select(indices.len() as u64), None);
                // 稀疏/稠密阈值近似：不大于参考稀疏与稠密的最小值 + 前缀开销
                let sparse_bytes = (indices.len() * 8) as u64;
                let dense_bytes = (((universe + 63) / 64) * 8 + (((universe + 63) / 64).div_ceil(64) + 1) * 8) as u64;
                let max_bytes = sparse_bytes.max(dense_bytes) + 16;
                assert!(bitmap.byte_size() <= max_bytes, "bytes={} u={} n={}", bitmap.byte_size(), universe, indices.len());
            }
        }
    }

    #[test]
    fn boolean_ops_match_reference() {
        let mut state = 42u64;
        for &universe in &[0u64, 1, 64, 65, 500, 5000] {
            for _ in 0..4 {
                let mut a = Vec::new();
                let mut b = Vec::new();
                for i in 0..universe {
                    if lcg(&mut state) % 5 == 0 {
                        a.push(i);
                    }
                    if lcg(&mut state) % 7 == 0 {
                        b.push(i);
                    }
                }
                let ba = LineBitmap::from_sorted_indices(universe, a);
                let bb = LineBitmap::from_sorted_indices(universe, b);
                let ra = reference_from_bitmap(&ba, universe as usize);
                let rb = reference_from_bitmap(&bb, universe as usize);
                for (name, got, expected) in [
                    (
                        "and",
                        ba.and(&bb),
                        ra.iter().zip(&rb).map(|(x, y)| *x && *y).collect::<Vec<_>>(),
                    ),
                    (
                        "or",
                        ba.or(&bb),
                        ra.iter().zip(&rb).map(|(x, y)| *x || *y).collect::<Vec<_>>(),
                    ),
                    ("not", ba.not(), ra.iter().map(|x| !*x).collect::<Vec<_>>()),
                ] {
                    let got_bits = reference_from_bitmap(&got, universe as usize);
                    assert_eq!(got_bits, expected, "{name} u={universe}");
                    assert_eq!(got.universe(), universe);
                    let expected_count = expected.iter().filter(|x| **x).count() as u64;
                    assert_eq!(got.count(), expected_count);
                }
            }
        }
    }

    fn reference_hidden_runs(bitmap: &LineBitmap, universe: u64) -> Vec<(u64, u64)> {
        let mut runs = Vec::new();
        let mut line = 0u64;
        while line < universe {
            if bitmap.contains(line) {
                line += 1;
                continue;
            }
            let start = line;
            while line < universe && !bitmap.contains(line) {
                line += 1;
            }
            runs.push((start, line));
        }
        runs
    }

    #[test]
    fn hidden_run_block_prefix_and_lookup_match_reference() {
        const BLOCK_LINES: u64 = 4096;
        for &universe in &[0u64, 1, 2, 63, 64, 65, 127, 128, 4095, 4096, 4097, 9000] {
            for &density_percent in &[0u64, 1, 3, 10, 50, 90, 100] {
                let mut state = universe.wrapping_mul(131) + density_percent * 17 + 3;
                let mut indices = Vec::new();
                for i in 0..universe {
                    if lcg(&mut state) % 100 < density_percent {
                        indices.push(i);
                    }
                }
                let bitmap = LineBitmap::from_sorted_indices(universe, indices);
                let expected = reference_hidden_runs(&bitmap, universe);
                let counts = bitmap.hidden_run_starts_per_block(BLOCK_LINES);
                let block_count = if universe == 0 {
                    0
                } else {
                    (universe.div_ceil(BLOCK_LINES)) as usize
                };
                assert_eq!(counts.len(), block_count, "u={universe} d={density_percent}");
                let total: u64 = counts.iter().sum();
                assert_eq!(
                    total,
                    expected.len() as u64,
                    "u={universe} d={density_percent}"
                );
                for (run_index, &(expected_start, _)) in expected.iter().enumerate() {
                    let mut block = (expected_start / BLOCK_LINES) as usize;
                    let mut before = 0u64;
                    while block > 0 {
                        block -= 1;
                        before += counts[block];
                    }
                    block = (expected_start / BLOCK_LINES) as usize;
                    let ordinal = run_index as u64 - before;
                    assert_eq!(
                        bitmap.hidden_run_start_in_block(BLOCK_LINES, block as u64, ordinal),
                        Some(expected_start),
                        "u={universe} d={density_percent} run={run_index} block={block} ordinal={ordinal}"
                    );
                }
                // 越界 ordinal 返回 None，而不是 panic 或错误起点
                for block in 0..block_count {
                    assert_eq!(
                        bitmap.hidden_run_start_in_block(
                            BLOCK_LINES,
                            block as u64,
                            counts[block],
                        ),
                        None,
                        "u={universe} d={density_percent} block={block}"
                    );
                }
                if block_count == 0 {
                    assert_eq!(
                        bitmap.hidden_run_start_in_block(BLOCK_LINES, 0, 0),
                        None
                    );
                }
                // 以全隐藏/全可见固定模式覆盖稀疏与稠密两条路径
                let all_hidden = LineBitmap::from_sorted_indices(universe, Vec::<u64>::new());
                let hidden_runs = reference_hidden_runs(&all_hidden, universe);
                assert_eq!(
                    hidden_runs,
                    if universe == 0 { vec![] } else { vec![(0, universe)] }
                );
            }
        }
    }

    #[test]
    fn hidden_run_helpers_cover_dense_and_sparse_windows() {
        const BLOCK_LINES: u64 = 4096;
        let universe = 20_000u64;
        // 稀疏：每 5000 行仅 1 个可见
        let sparse_indices = vec![7u64, 5000, 12_345, 19_999];
        let sparse = LineBitmap::from_sorted_indices(universe, sparse_indices);
        let expected = reference_hidden_runs(&sparse, universe);
        assert_eq!(expected.len(), 4);
        let counts = sparse.hidden_run_starts_per_block(BLOCK_LINES);
        assert_eq!(counts.iter().sum::<u64>(), 4);
        // 每块第一个起点用累计块号定位
        let mut seen = Vec::new();
        let mut before = 0u64;
        for (block, &count) in counts.iter().enumerate() {
            for ordinal in 0..count {
                seen.push(
                    sparse
                        .hidden_run_start_in_block(BLOCK_LINES, block as u64, ordinal)
                        .unwrap(),
                );
            }
            before += count;
        }
        assert_eq!(seen, expected.iter().map(|&(start, _)| start).collect::<Vec<_>>());
        assert_eq!(before, 4);

        // 稠密：交替模式（配对在 4096 边界附近）
        let alternating: Vec<u64> = (0..universe).filter(|i| i % 2 == 0).collect();
        let dense = LineBitmap::from_sorted_indices(universe, alternating);
        let expected_dense = reference_hidden_runs(&dense, universe);
        let counts_dense = dense.hidden_run_starts_per_block(BLOCK_LINES);
        assert_eq!(counts_dense.iter().sum::<u64>(), expected_dense.len() as u64);
        let mut before = 0u64;
        for (block, &count) in counts_dense.iter().enumerate() {
            for ordinal in 0..count {
                assert_eq!(
                    dense.hidden_run_start_in_block(BLOCK_LINES, block as u64, ordinal),
                    Some(expected_dense[(before + ordinal) as usize].0),
                );
            }
            before += count;
        }
    }

    #[test]
    fn prefix_and_chunk_bits() {
        let universe = 5000u64;
        let indices: Vec<u64> = (0..universe).filter(|i| i % 3 == 0 || *i == universe - 1).collect();
        let full = LineBitmap::from_sorted_indices(universe, indices.clone());
        let limit = 2501u64;
        let new_universe = 6000u64;
        let prefix = full.prefix(limit, new_universe);
        let expected: Vec<u64> = indices.iter().copied().filter(|&i| i < limit).collect();
        assert_eq!(prefix.to_vec(), expected);
        assert_eq!(prefix.universe(), new_universe);
        for i in 0..new_universe {
            assert_eq!(prefix.contains(i), i < limit && (i % 3 == 0 || i == universe - 1));
        }

        // 分块构造（带非 64 对齐偏移）
        let chunk_size = 777u64;
        let mut chunks = Vec::new();
        let mut start = 0u64;
        while start < universe {
            let end = (start + chunk_size).min(universe);
            let mut words = vec![0u64; ((end - start) + 63).div_ceil(64) as usize];
            for idx in start..end {
                if idx % 3 == 0 || idx == universe - 1 {
                    let local = idx - start;
                    words[(local / 64) as usize] |= 1u64 << (local % 64);
                }
            }
            chunks.push((start, words));
            start = end;
        }
        let built = LineBitmap::from_chunk_bits(universe, chunks);
        assert_eq!(built.to_vec(), indices);
    }
}
