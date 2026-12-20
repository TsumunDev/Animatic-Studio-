//! Lossless storage for a 16³ section. The high bit of an ID can carry an exclusion.
use std::ops::Index;

#[derive(Hash)]
pub enum Section {
    Single(u16),
    Pairs(Box<[u8; 2048]>, Box<[u16]>),
    Bytes(Box<[u8; 4096]>, Box<[u16]>),
    Wide(Box<[u16; 4096]>),
}

impl Section {
    pub fn pack(values: Box<[u16; 4096]>, lookup: &mut [u16]) -> Self {
        let first = values[0];
        if values.iter().all(|&x| x == first) {
            return Self::Single(first);
        }
        let mut palette = Vec::new();
        let mut ids = Box::new([0u8; 4096]);
        for (&value, id) in values.iter().zip(ids.iter_mut()) {
            let code = &mut lookup[value as usize];
            if *code == 0 {
                palette.push(value);
                if palette.len() > 256 {
                    break;
                }
                *code = palette.len() as u16;
            }
            *id = (*code - 1) as u8;
        }
        for &v in &palette {
            lookup[v as usize] = 0;
        }
        match palette.len() {
            0..=16 => {
                let mut packed = Box::new([0u8; 2048]);
                for (pair, dst) in ids.as_chunks::<2>().0.iter().zip(packed.iter_mut()) {
                    *dst = pair[0] | pair[1] << 4;
                }
                Self::Pairs(packed, palette.into_boxed_slice())
            }
            17..=256 => Self::Bytes(ids, palette.into_boxed_slice()),
            _ => Self::Wide(values),
        }
    }

    pub fn all(&self, predicate: impl Fn(u16) -> bool) -> bool {
        match self {
            Self::Single(id) => predicate(*id),
            Self::Pairs(_, table) | Self::Bytes(_, table) => table.iter().copied().all(predicate),
            Self::Wide(values) => values.iter().copied().all(predicate),
        }
    }

    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + match self {
                Self::Single(_) => 0,
                Self::Pairs(_, table) => 2048 + 2 * table.len(),
                Self::Bytes(_, table) => 4096 + 2 * table.len(),
                Self::Wide(_) => 8192,
            }
    }

    pub fn unpack(&self, out: &mut [u16; 4096]) {
        match self {
            Self::Single(x) => out.fill(*x),
            Self::Pairs(bytes, table) => {
                for (&byte, pair) in bytes.iter().zip(out.as_chunks_mut::<2>().0.iter_mut()) {
                    pair[0] = table[(byte & 15) as usize];
                    pair[1] = table[(byte >> 4) as usize];
                }
            }
            Self::Bytes(bytes, table) => {
                for (&byte, dst) in bytes.iter().zip(out.iter_mut()) {
                    *dst = table[byte as usize];
                }
            }
            Self::Wide(values) => out.copy_from_slice(&**values),
        }
    }
}

impl Index<usize> for Section {
    type Output = u16;
    fn index(&self, i: usize) -> &u16 {
        match self {
            Self::Single(x) => x,
            Self::Pairs(bytes, table) => &table[((bytes[i / 2] >> ((i & 1) * 4)) & 15) as usize],
            Self::Bytes(bytes, table) => &table[bytes[i] as usize],
            Self::Wide(values) => &values[i],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_palette_boundaries_and_flags() {
        let mut scratch = vec![0; 65536];
        for n in [1, 2, 16, 17, 255, 256, 257, 4096, 16] {
            let values = Box::new(std::array::from_fn(|i| {
                (i % n) as u16 | if i % n == 0 { 0x8000 } else { 0 }
            }));
            let packed = Section::pack(values.clone(), &mut scratch);
            let mut out = [0; 4096];
            packed.unpack(&mut out);
            assert_eq!(out, *values);
            for (i, &id) in values.iter().enumerate() {
                assert_eq!(packed[i], id);
            }
            assert!(scratch.iter().all(|&x| x == 0));
            if n <= 16 {
                assert!(packed.bytes() < 2200);
            }
        }
    }
}
