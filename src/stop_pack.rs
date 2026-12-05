//! Shared reader for the built-in pack and its offline generator.
//! SW01 contains independent [language, count, raw length, compressed length,
//! LZ4 block] records. Each header field occupies two bytes, integers are LE.
//! Each decoded word has a one-byte length followed by the original UTF-8 bytes.
pub const MAGIC: &[u8; 4] = b"SW01";
const EMPTY: u16 = u16::MAX;

pub struct Words {
    bytes: Box<[u8]>,
    slots: Box<[u16]>,
    longest: usize,
}

// FNV-1a with high bits mixed into the low bits used by the power-of-two table.
// Only fixed, trusted dictionary words can populate the table. Compare every hit.
fn hash(word: &[u8]) -> usize {
    let h = word.iter().fold(0x811c9dc5u32, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x01000193)
    });
    (h ^ (h >> 16)) as usize
}

fn number(pair: &[u8]) -> usize {
    u16::from_le_bytes([pair[0], pair[1]]) as usize
}

impl Words {
    pub fn open(pack: &[u8], language: &str) -> Option<Self> {
        let mut rest = pack.strip_prefix(MAGIC)?;
        while !rest.is_empty() {
            let (header, body) = rest.split_at_checked(8)?;
            let (compressed, next) = body.split_at_checked(number(&header[6..]))?;
            rest = next;
            if &header[..2] != language.as_bytes() {
                continue;
            }
            let count = number(&header[2..]);
            let len = number(&header[4..]);
            if count == 0 || count > len / 2 {
                return None;
            }
            let mut bytes = vec![0; len].into_boxed_slice();
            if lz4_flex::block::decompress_into(compressed, &mut bytes).ok()? != len {
                return None;
            }
            let mut slots = vec![EMPTY; (count * 2).next_power_of_two()].into_boxed_slice();
            let mut offset = 0;
            let mut longest = 0;
            for _ in 0..count {
                let size = usize::from(*bytes.get(offset)?);
                if size == 0 {
                    return None;
                }
                let end = offset + 1 + size;
                let word = bytes.get(offset + 1..end)?;
                longest = longest.max(size);
                let mask = slots.len() - 1;
                let mut i = hash(word) & mask;
                while slots[i] != EMPTY {
                    i = (i + 1) & mask;
                }
                // The block length fits in u16, so no valid offset equals EMPTY.
                slots[i] = offset as u16;
                offset = end;
            }
            return (offset == len).then_some(Self {
                bytes,
                slots,
                longest,
            });
        }
        None
    }

    pub fn contains(&self, word: &str) -> bool {
        if word.is_empty() || word.len() > self.longest {
            return false;
        }
        let mask = self.slots.len() - 1;
        let mut i = hash(word.as_bytes()) & mask;
        loop {
            let offset = self.slots[i];
            if offset == EMPTY {
                return false;
            }
            let start = usize::from(offset);
            if self.bytes[start] as usize == word.len()
                && &self.bytes[start + 1..start + 1 + word.len()] == word.as_bytes()
            {
                return true;
            }
            i = (i + 1) & mask;
        }
    }
}
