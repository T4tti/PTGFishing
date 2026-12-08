pub const PATTERN_PREFIX: [u8; 6] = [0x20, 0x41, 0xCD, 0xCC, 0x4C, 0x3E];
pub const PATTERN_SUFFIX: [u8; 2] = [0x00, 0x00];
pub const PATTERN_LEN: usize = 14;
pub const OFFSET_BALO: usize = 238;
pub const DEFAULT_CHUNK_SIZE: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryRegion {
    pub base: usize,
    pub size: usize,
    pub protect: u32,
}

pub trait MemoryReader {
    fn read_into(&self, addr: usize, buf: &mut [u8]) -> usize;
}

pub fn scan_bytes_for_balo(base_addr: usize, data: &[u8]) -> Vec<usize> {
    let mut matches = Vec::new();
    if data.len() < PATTERN_LEN {
        return matches;
    }
    let limit = data.len() - PATTERN_LEN;
    let mut pos = 0;
    while pos <= limit {
        let Some(rel_idx) = data[pos..=limit + PATTERN_PREFIX.len() - 1]
            .windows(PATTERN_PREFIX.len())
            .position(|w| w == PATTERN_PREFIX)
        else {
            break;
        };
        let idx = pos + rel_idx;
        if idx > limit {
            break;
        }
        if data[idx + 12..idx + 14] == PATTERN_SUFFIX {
            if let Some(addr) = base_addr
                .checked_add(idx)
                .and_then(|a| a.checked_add(OFFSET_BALO))
            {
                matches.push(addr);
            }
        }
        pos = idx + 1;
    }
    matches
}

pub fn scan_regions_chunked<R: MemoryReader>(
    reader: &R,
    regions: &[MemoryRegion],
    chunk_buf: &mut [u8],
) -> Vec<usize> {
    let chunk_size = chunk_buf.len();
    if chunk_size <= PATTERN_LEN {
        return Vec::new();
    }

    let mut matches = Vec::new();
    for region in regions {
        let Some(reg_end) = region.base.checked_add(region.size) else {
            continue;
        };
        let mut cur = region.base;
        while cur < reg_end {
            let read_len = chunk_size.min(reg_end - cur);
            let n = reader.read_into(cur, &mut chunk_buf[..read_len]);
            if n >= PATTERN_LEN {
                matches.extend(scan_bytes_for_balo(cur, &chunk_buf[..n]));
            }
            if cur + read_len >= reg_end {
                break;
            }
            cur += chunk_size - PATTERN_LEN;
        }
    }

    matches.sort_unstable();
    matches.dedup();
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SliceReader {
        base: usize,
        mem: Vec<u8>,
    }

    impl MemoryReader for SliceReader {
        fn read_into(&self, addr: usize, buf: &mut [u8]) -> usize {
            let Some(offset) = addr.checked_sub(self.base) else {
                return 0;
            };
            if offset >= self.mem.len() {
                return 0;
            }
            let n = buf.len().min(self.mem.len() - offset);
            buf[..n].copy_from_slice(&self.mem[offset..offset + n]);
            n
        }
    }

    fn write_pattern(buf: &mut [u8], idx: usize, fill: u8) {
        buf[idx..idx + 6].copy_from_slice(&PATTERN_PREFIX);
        buf[idx + 6..idx + 12].fill(fill);
        buf[idx + 12..idx + 14].copy_from_slice(&PATTERN_SUFFIX);
    }

    #[test]
    fn test_cross_chunk_boundary_and_no_duplicates() {
        // chunk_buf = 64 bytes -> step = 64 - 14 = 50, overlap window = [50..64]
        let mut mem = vec![0xAA; 150];
        // 1. Inside overlap window [50..64] completely: starts at 50, ends at 64 (would match both chunk 0 and chunk 1 without dedup!)
        write_pattern(&mut mem, 50, 0x11);
        // 2. Straddling chunk 1->2 boundary (chunk 1 starts at 50, covers [50..114]; chunk 2 starts at 100):
        // Place pattern starting at 105 (inside chunk 2 only, straddling 114 if step was naive)
        write_pattern(&mut mem, 108, 0x22);
        // 3. Exactly at end of region: 150 - 14 = 136
        write_pattern(&mut mem, 136, 0x33);

        let reader = SliceReader { base: 0x10000, mem };
        let regions = [MemoryRegion {
            base: 0x10000,
            size: 150,
            protect: 0x40,
        }];
        let mut chunk_buf = vec![0u8; 64];
        let found = scan_regions_chunked(&reader, &regions, &mut chunk_buf);

        assert_eq!(
            found,
            vec![
                0x10000 + 50 + OFFSET_BALO,
                0x10000 + 108 + OFFSET_BALO,
                0x10000 + 136 + OFFSET_BALO,
            ]
        );
    }
}
