use serde::{Deserialize, Serialize};

pub const DEFAULT_CONNECTIONS: usize = 4;
pub const MAX_CONNECTIONS: usize = 8;
pub const MIN_SPLIT_FILE_SIZE: u64 = 4 * 1024 * 1024;
pub const MIN_SEGMENT_SIZE: u64 = 1024 * 1024;
pub const IO_BUFFER_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SegmentState {
    pub id: u32,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
    pub done: bool,
}

impl SegmentState {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn len(&self) -> u64 {
        if self.end == u64::MAX || self.end < self.start {
            0
        } else {
            self.end - self.start + 1
        }
    }

    pub fn current_offset(&self) -> u64 {
        self.start.saturating_add(self.downloaded)
    }

    pub fn remaining(&self) -> u64 {
        if self.done || self.end == u64::MAX {
            return 0;
        }
        let cur = self.current_offset();
        if cur > self.end {
            0
        } else {
            self.end - cur + 1
        }
    }

    pub fn is_unbounded(&self) -> bool {
        self.end == u64::MAX
    }
}

/// Plans initial segments for a download.
/// - Unknown total size: 1 unbounded segment (`end = u64::MAX`)
/// - Known `0` bytes: empty list (already finished)
/// - `< 4 MB` or `!supports_range`: 1 segment covering `[0, total_size - 1]`
/// - Otherwise: `1..=8` segments each `>= 1 MB`
pub fn plan_segments(
    total_size: Option<u64>,
    connections: usize,
    supports_range: bool,
) -> (Vec<SegmentState>, u32) {
    let Some(size) = total_size else {
        return (
            vec![SegmentState {
                id: 0,
                start: 0,
                end: u64::MAX,
                downloaded: 0,
                done: false,
            }],
            1,
        );
    };

    if size == 0 {
        return (Vec::new(), 0);
    }

    if !supports_range || size < MIN_SPLIT_FILE_SIZE || connections <= 1 {
        return (
            vec![SegmentState {
                id: 0,
                start: 0,
                end: size - 1,
                downloaded: 0,
                done: false,
            }],
            1,
        );
    }

    let max_by_min_size = (size / MIN_SEGMENT_SIZE).max(1) as usize;
    let count = connections
        .clamp(1, MAX_CONNECTIONS)
        .min(max_by_min_size)
        .max(1);
    let base = size / count as u64;
    let extra = size % count as u64;

    let mut segments = Vec::with_capacity(count);
    let mut cursor = 0u64;
    for idx in 0..count {
        let len = base + if (idx as u64) < extra { 1 } else { 0 };
        let start = cursor;
        let end = start + len - 1;
        cursor = end + 1;
        segments.push(SegmentState {
            id: idx as u32,
            start,
            end,
            downloaded: 0,
            done: false,
        });
    }

    (segments, count as u32)
}

/// Splits the largest remaining active/pending segment in half when a worker finishes early.
/// Returns the new segment ID if a split happened (`remaining >= 2 * MIN_SEGMENT_SIZE`).
pub fn steal_largest_remaining(
    segments: &mut Vec<SegmentState>,
    next_id: &mut u32,
) -> Option<SegmentState> {
    let mut best_idx: Option<usize> = None;
    let mut best_rem = 0u64;

    for (idx, seg) in segments.iter().enumerate() {
        let rem = seg.remaining();
        if rem >= 2 * MIN_SEGMENT_SIZE && rem > best_rem {
            best_rem = rem;
            best_idx = Some(idx);
        }
    }

    let idx = best_idx?;
    let seg = &mut segments[idx];
    let cur = seg.current_offset();
    let old_end = seg.end;
    let rem = old_end - cur + 1;
    let left_rem = rem / 2;
    let mid = cur + left_rem - 1;

    seg.end = mid;

    let new_seg = SegmentState {
        id: *next_id,
        start: mid + 1,
        end: old_end,
        downloaded: 0,
        done: false,
    };
    *next_id = next_id.saturating_add(1);
    segments.push(new_seg.clone());
    Some(new_seg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_or_non_range_files_use_single_segment() {
        let (segs, next_id) = plan_segments(Some(3 * 1024 * 1024), 4, true);
        assert_eq!(segs.len(), 1);
        assert_eq!(next_id, 1);
        assert_eq!(segs[0].start, 0);
        assert_eq!(segs[0].end, 3 * 1024 * 1024 - 1);

        let (no_range, _) = plan_segments(Some(20 * 1024 * 1024), 8, false);
        assert_eq!(no_range.len(), 1);

        let (unknown, _) = plan_segments(None, 4, true);
        assert_eq!(unknown.len(), 1);
        assert!(unknown[0].is_unbounded());
    }

    #[test]
    fn segmented_plan_covers_exact_bytes_up_to_max_8() {
        let size = 10_500_123u64;
        let (segs, _) = plan_segments(Some(size), 12, true);
        assert_eq!(segs.len(), MAX_CONNECTIONS);
        let mut expected = 0u64;
        for s in &segs {
            assert_eq!(s.start, expected);
            assert!(s.len() >= MIN_SEGMENT_SIZE);
            expected = s.end + 1;
        }
        assert_eq!(expected, size);
    }

    #[test]
    fn mock_work_stealing_and_offline_resume_reconstructs_exact_payload() {
        let total = 16 * 1024 * 1024u64;
        let source: Vec<u8> = (0..total as usize)
            .map(|i| ((i * 31 + (i >> 8)) & 0xff) as u8)
            .collect();
        let mut output = vec![0u8; total as usize];

        let (mut segs, mut next_id) = plan_segments(Some(total), 4, true);
        assert_eq!(segs.len(), 4);

        // Worker 0 finishes its 4MB segment; worker 1 has written 512KB of its 4MB segment
        let s0_range = (segs[0].start as usize)..=(segs[0].end as usize);
        output[s0_range.clone()].copy_from_slice(&source[s0_range]);
        segs[0].downloaded = segs[0].len();
        segs[0].done = true;

        let w1_partial = 512 * 1024usize;
        let w1_start = segs[1].start as usize;
        output[w1_start..w1_start + w1_partial]
            .copy_from_slice(&source[w1_start..w1_start + w1_partial]);
        segs[1].downloaded = w1_partial as u64;

        // Steal from remaining (largest is seg 2/3 at 4MB -> splits into two 2MB segments)
        let stolen = steal_largest_remaining(&mut segs, &mut next_id).expect("split succeeded");
        assert!(stolen.len() >= MIN_SEGMENT_SIZE);

        // Steal again until no segment >= 2MB remains
        while steal_largest_remaining(&mut segs, &mut next_id).is_some() {}

        // Complete all remaining offsets cleanly as workers would (only up to each seg.end!)
        for seg in &mut segs {
            if !seg.done && seg.remaining() > 0 {
                let from = seg.current_offset() as usize;
                let to = seg.end as usize;
                output[from..=to].copy_from_slice(&source[from..=to]);
                seg.downloaded += (to - from + 1) as u64;
                seg.done = true;
            }
        }

        // Verify zero gaps, zero overlaps, exact byte-for-byte reconstruction
        let sum_downloaded: u64 = segs.iter().map(|s| s.downloaded).sum();
        assert_eq!(sum_downloaded, total);
        assert_eq!(output, source);
    }
}
