//! SHA-256 封装（RustCrypto sha2：x86/x86_64 运行期 SHA-NI 加速 + 软件回退）。

use sha2::Digest;

#[derive(Clone)]
pub struct Sha256 {
    inner: sha2::Sha256,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            inner: sha2::Sha256::new(),
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        self.inner.update(data);
    }

    pub fn finalize(self) -> [u8; 32] {
        let digest = self.inner.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    }

    pub fn finalize_hex(self) -> String {
        let digest = self.finalize();
        let mut out = String::with_capacity(64);
        for byte in digest {
            use std::fmt::Write;
            let _ = write!(out, "{byte:02x}");
        }
        out
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize_hex()
}

/// 仅测试编译的旧标量参考实现：用于与 `sha2` 后端逐字节差分对拍，生产构建不包含。
#[cfg(test)]
mod legacy_reference {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    #[derive(Clone)]
    pub(super) struct LegacySha256 {
        state: [u32; 8],
        buffer: [u8; 64],
        buffer_len: usize,
        total_len: u64,
    }

    impl LegacySha256 {
        pub(super) fn new() -> Self {
            Self {
                state: [
                    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
                    0x1f83d9ab, 0x5be0cd19,
                ],
                buffer: [0u8; 64],
                buffer_len: 0,
                total_len: 0,
            }
        }

        fn compress(&mut self, block: &[u8; 64]) {
            let mut w = [0u32; 64];
            for (i, item) in w.iter_mut().take(16).enumerate() {
                let j = i * 4;
                *item = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let temp1 = h
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let temp2 = s0.wrapping_add(maj);
                h = g;
                g = f;
                f = e;
                e = d.wrapping_add(temp1);
                d = c;
                c = b;
                b = a;
                a = temp1.wrapping_add(temp2);
            }
            self.state[0] = self.state[0].wrapping_add(a);
            self.state[1] = self.state[1].wrapping_add(b);
            self.state[2] = self.state[2].wrapping_add(c);
            self.state[3] = self.state[3].wrapping_add(d);
            self.state[4] = self.state[4].wrapping_add(e);
            self.state[5] = self.state[5].wrapping_add(f);
            self.state[6] = self.state[6].wrapping_add(g);
            self.state[7] = self.state[7].wrapping_add(h);
        }

        pub(super) fn update(&mut self, mut data: &[u8]) {
            self.total_len = self.total_len.wrapping_add(data.len() as u64);
            if self.buffer_len > 0 {
                let take = (64 - self.buffer_len).min(data.len());
                self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
                self.buffer_len += take;
                data = &data[take..];
                if self.buffer_len == 64 {
                    let block = self.buffer;
                    self.compress(&block);
                    self.buffer_len = 0;
                }
            }
            while data.len() >= 64 {
                let mut block = [0u8; 64];
                block.copy_from_slice(&data[..64]);
                self.compress(&block);
                data = &data[64..];
            }
            if !data.is_empty() {
                self.buffer[..data.len()].copy_from_slice(data);
                self.buffer_len = data.len();
            }
        }

        pub(super) fn finalize(mut self) -> [u8; 32] {
            let bit_len = self.total_len.wrapping_mul(8);
            let index = self.buffer_len;
            self.buffer[index] = 0x80;
            self.buffer_len += 1;
            if self.buffer_len > 56 {
                self.buffer[self.buffer_len..].fill(0);
                let block = self.buffer;
                self.compress(&block);
                self.buffer = [0u8; 64];
                self.buffer_len = 0;
            }
            self.buffer[self.buffer_len..56].fill(0);
            self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
            let block = self.buffer;
            self.compress(&block);
            let mut out = [0u8; 32];
            for (i, word) in self.state.iter().enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
            }
            out
        }

        pub(super) fn finalize_hex(self) -> String {
            let digest = self.finalize();
            let mut out = String::with_capacity(64);
            for byte in digest {
                use std::fmt::Write;
                let _ = write!(out, "{byte:02x}");
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::legacy_reference::LegacySha256;
    use super::*;

    fn deterministic_data(len: usize) -> Vec<u8> {
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            out.push((x >> 33) as u8);
        }
        out
    }

    fn reference_bytes(data: &[u8]) -> [u8; 32] {
        let mut h = LegacySha256::new();
        h.update(data);
        h.finalize()
    }

    fn reference_hex(data: &[u8]) -> String {
        let mut h = LegacySha256::new();
        h.update(data);
        h.finalize_hex()
    }

    fn wrapper_hex(data: &[u8]) -> String {
        sha256_hex(data)
    }

    fn assert_hex_64_lowercase(hex: &str) {
        assert_eq!(hex.len(), 64);
        assert!(hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    }

    #[test]
    fn known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let mut h = Sha256::new();
        h.update(b"a");
        h.update(b"bc");
        assert_eq!(
            h.finalize_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
        for sample in [&b""[..], &b"abc"[..], &b"a".repeat(1_000_000)[..]] {
            let hex = sha256_hex(sample);
            assert_hex_64_lowercase(&hex);
            assert_eq!(hex, reference_hex(sample));
            let mut h = Sha256::new();
            h.update(sample);
            let bytes = h.finalize();
            let mut h = Sha256::new();
            h.update(sample);
            let hex_from_bytes: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(hex, h.finalize_hex());
            assert_eq!(hex, hex_from_bytes);
        }
    }

    #[test]
    fn sha2_crate_digest_matches_wrapper() {
        use sha2::{Digest, Sha256 as Sha2Sha256};

        let samples = vec![
            Vec::new(),
            b"abc".to_vec(),
            deterministic_data(1),
            deterministic_data(63),
            deterministic_data(64),
            deterministic_data(65),
            deterministic_data(1000),
        ];
        for data in &samples {
            let direct = Sha2Sha256::digest(data);
            let mut direct_hex = String::with_capacity(64);
            for b in direct {
                use std::fmt::Write;
                let _ = write!(direct_hex, "{b:02x}");
            }
            assert_eq!(wrapper_hex(data), direct_hex);
            assert_eq!(wrapper_hex(data), reference_hex(data));
            let mut wrapper = Sha256::new();
            wrapper.update(&data[..data.len() / 2]);
            wrapper.update(&data[data.len() / 2..]);
            assert_eq!(wrapper.finalize_hex(), direct_hex);
        }
    }

    #[test]
    fn all_lengths_0_to_130_match_reference() {
        let data = deterministic_data(2048);
        for len in 0..=130 {
            let sample = &data[..len];
            let hex = wrapper_hex(sample);
            assert_hex_64_lowercase(&hex);
            assert_eq!(hex, reference_hex(sample), "hex mismatch at len {len}");
            let mut h = Sha256::new();
            h.update(sample);
            let bytes = h.finalize();
            assert_eq!(
                bytes,
                reference_bytes(sample),
                "bytes mismatch at len {len}"
            );
        }
    }

    #[test]
    fn large_inputs_match_reference() {
        let data = deterministic_data(8 * 1024 * 1024);
        for len in [1024usize, 1024 * 1024, 8 * 1024 * 1024] {
            let sample = &data[..len];
            assert_eq!(wrapper_hex(sample), reference_hex(sample), "len {len}");
            let mut h = Sha256::new();
            h.update(sample);
            assert_eq!(h.finalize(), reference_bytes(sample), "bytes len {len}");
            // 1MiB 分块流式与一次性一致
            let mut streamed = Sha256::new();
            for chunk in sample.chunks(1024 * 1024) {
                streamed.update(chunk);
            }
            assert_eq!(streamed.finalize_hex(), reference_hex(sample));
        }
    }

    #[test]
    fn streaming_splits_match_reference() {
        let data = deterministic_data(70_001);
        let expected = reference_hex(&data);
        let splits = vec![
            0usize, 1, 2, 55, 56, 63, 64, 65, 127, 128, 129, 1000, 70_001,
        ];
        for split in &splits {
            let mut h = Sha256::new();
            h.update(&data[..*split]);
            h.update(&data[*split..]);
            assert_eq!(h.finalize_hex(), expected, "split {split}");
        }
        // 小数据所有切分点（两段）
        let small = deterministic_data(130);
        let small_expected = reference_hex(&small);
        for split in 0..=small.len() {
            let mut h = Sha256::new();
            h.update(&small[..split]);
            h.update(&[]);
            h.update(&small[split..]);
            assert_eq!(h.finalize_hex(), small_expected, "small split {split}");
        }
        // 多段 + 空 update
        let mut h = Sha256::new();
        h.update(&[]);
        let mut offset = 0usize;
        for seg in [1usize, 7, 13, 64, 65, 129, 1024] {
            let end = (offset + seg).min(data.len());
            h.update(&data[offset..end]);
            h.update(&[]);
            offset = end;
        }
        h.update(&data[offset..]);
        assert_eq!(h.finalize_hex(), expected);
        // 逐字节喂入
        let mut h = Sha256::new();
        for byte in &small {
            h.update(std::slice::from_ref(byte));
        }
        assert_eq!(h.finalize_hex(), small_expected);
    }

    #[test]
    fn clone_preserves_intermediate_state() {
        let data = deterministic_data(500);
        for prefix_len in [0usize, 1, 55, 56, 63, 64, 65, 100, 128, 129, 500] {
            let mut h = Sha256::new();
            h.update(&data[..prefix_len]);
            let a = h.clone();
            let mut b = h;
            let prefix_expected = reference_hex(&data[..prefix_len]);
            assert_eq!(
                a.clone().finalize_hex(),
                prefix_expected,
                "prefix {prefix_len}"
            );
            let mut suffix = data[prefix_len..].to_vec();
            suffix.extend_from_slice(b"tail");
            b.update(&suffix);
            assert_eq!(a.finalize_hex(), prefix_expected, "clone a {prefix_len}");
            let mut expanded = data[..prefix_len].to_vec();
            expanded.extend_from_slice(&suffix);
            assert_eq!(
                b.finalize_hex(),
                reference_hex(&expanded),
                "clone b {prefix_len}"
            );
        }
        let data = deterministic_data(100);
        let mut default_hasher = Sha256::default();
        let mut new_hasher = Sha256::new();
        default_hasher.update(&data);
        new_hasher.update(&data);
        assert_eq!(default_hasher.finalize(), new_hasher.finalize());
        assert_eq!(reference_bytes(&data), {
            let mut h = Sha256::new();
            h.update(&data);
            h.finalize()
        });
    }

    fn expected_fingerprint_hex(data: &[u8]) -> String {
        let len = data.len();
        if len <= 512 * 1024 {
            return sha256_hex(data);
        }
        let window = 16 * 1024;
        let mut sampled = Vec::with_capacity(544 * 1024);
        sampled.extend_from_slice(&data[..window]);
        sampled.extend_from_slice(&data[len - window..]);
        for slot in 1..32usize {
            let center = len * slot / 32;
            let start = center
                .saturating_sub(window / 2)
                .min(len.saturating_sub(window));
            sampled.extend_from_slice(&data[start..start + window]);
        }
        sha256_hex(&sampled)
    }

    #[test]
    fn fingerprint_sampling_matches_sha256_hex() {
        use crate::source::{content_fingerprint, file_content_fingerprint};
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        let dir = tempfile::tempdir().expect("tempdir");
        // ≤512KiB 全量哈希
        let small = deterministic_data(4096);
        assert_eq!(content_fingerprint(&small), sha256_hex(&small));
        let small_path = dir.path().join("small.log");
        std::fs::write(&small_path, &small).unwrap();
        assert_eq!(
            file_content_fingerprint(&small_path).unwrap(),
            sha256_hex(&small)
        );
        // >512KiB 544KiB 采样（头尾 + 31 窗口）
        let large = deterministic_data(600 * 1024);
        assert_eq!(
            content_fingerprint(&large),
            expected_fingerprint_hex(&large)
        );
        let large_path = dir.path().join("large.log");
        std::fs::write(&large_path, &large).unwrap();
        assert_eq!(
            file_content_fingerprint(&large_path).unwrap(),
            expected_fingerprint_hex(&large)
        );
        // gzip 源 ≤512KiB 时指纹等于源 gz 字节全量 SHA-256，materialize 缓存路径重复命中一致
        let gz_path = dir.path().join("sample.log.gz");
        let gz_bytes = {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(b"hello gzip log line\r\n").unwrap();
            enc.finish().unwrap()
        };
        std::fs::write(&gz_path, &gz_bytes).unwrap();
        assert_eq!(
            file_content_fingerprint(&gz_path).unwrap(),
            sha256_hex(&gz_bytes)
        );
        let workspace = tempfile::tempdir().expect("workspace");
        let first = crate::compressed::materialize_gzip(&gz_path, Some(workspace.path())).unwrap();
        let second = crate::compressed::materialize_gzip(&gz_path, Some(workspace.path())).unwrap();
        assert_eq!(first, second);
        assert!(first.is_file());
    }

    #[test]
    fn inspect_and_convert_hashes_match_wrapper() {
        let dir = tempfile::tempdir().expect("tempdir");
        let source = dir.path().join("input.log");
        let content = b"alpha\r\nbeta\r\ngamma\r\n";
        std::fs::write(&source, content).unwrap();
        let inspection =
            crate::text_validation::inspect_log_file(&source, None, None).expect("inspect");
        let snapshot = inspection.snapshot.clone().expect("snapshot");
        assert_eq!(snapshot.sha256, sha256_hex(content));
        let out_dir = dir.path().join("converted");
        let record = crate::text_validation::convert_log_file_snapshot(
            &source,
            &snapshot,
            Some("utf-8"),
            "replace-invalid-nul-v1",
            &out_dir,
            None,
        )
        .expect("convert");
        assert_eq!(record.snapshot.sha256, sha256_hex(content));
        let output_bytes = std::fs::read(&record.output_path).unwrap();
        assert_eq!(record.output_sha256, sha256_hex(&output_bytes));
    }

    #[test]
    fn concurrent_hashing_matches_reference() {
        let data = deterministic_data(1_000_000);
        let expected = reference_hex(&data);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..5 {
                        assert_eq!(wrapper_hex(&data), expected);
                    }
                });
            }
        });
        // 不同线程并发不同数据（中间状态混用）
        let data2 = deterministic_data(4096);
        let expected2 = reference_hex(&data2);
        std::thread::scope(|scope| {
            let h1 = scope.spawn(|| wrapper_hex(&data));
            let h2 = scope.spawn(|| wrapper_hex(&data2));
            assert_eq!(h1.join().unwrap(), expected);
            assert_eq!(h2.join().unwrap(), expected2);
        });
    }
}
