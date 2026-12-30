//! The records that a compiled circuit takes and gives, as values of Rust.

use circuits::wasm::Record;

/// What stands in one row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row<'a> {
    Thin(&'a [f32]),
    Wide(&'a [f64]),
}

impl Row<'_> {
    /// How many numbers stand in it.
    #[must_use]
    pub fn places(&self) -> usize {
        match self {
            Self::Thin(row) => row.len(),
            Self::Wide(row) => row.len(),
        }
    }
}

/// The numbers that go in or out at a tick, one row after another, in the order in which a [`Record`] has them.
pub trait Flat {
    fn flat<'a>(&'a self, to: &mut Vec<Row<'a>>);
}

impl Flat for f32 {
    fn flat<'a>(&'a self, to: &mut Vec<Row<'a>>) {
        to.push(Row::Thin(std::slice::from_ref(self)));
    }
}

impl Flat for f64 {
    fn flat<'a>(&'a self, to: &mut Vec<Row<'a>>) {
        to.push(Row::Wide(std::slice::from_ref(self)));
    }
}

impl<const N: usize> Flat for [f32; N] {
    fn flat<'a>(&'a self, to: &mut Vec<Row<'a>>) {
        to.push(Row::Thin(self));
    }
}

macro_rules! flat {
    ($($part:ident $at:tt),+) => {
        impl<$($part: Flat),+> Flat for ($($part,)+) {
            fn flat<'a>(&'a self, to: &mut Vec<Row<'a>>) {
                $(self.$at.flat(to);)+
            }
        }
    };
}
flat!(A 0, B 1);
flat!(A 0, B 1, C 2);
flat!(A 0, B 1, C 2, D 3);
flat!(A 0, B 1, C 2, D 3, E 4);
flat!(A 0, B 1, C 2, D 3, E 4, F 5);
flat!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
flat!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);

pub fn rows(values: &impl Flat) -> Vec<Row<'_>> {
    let mut rows = vec![];
    values.flat(&mut rows);
    rows
}

/// The bytes of one tick, as the module takes them.
#[must_use]
pub fn written(values: &impl Flat, record: &Record) -> Vec<u8> {
    let mut bytes = vec![0; record.size];
    for (row, (_, at)) in rows(values).into_iter().zip(&record.rows) {
        let row: Vec<u8> = match row {
            Row::Thin(row) => row.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Row::Wide(row) => row.iter().flat_map(|x| x.to_le_bytes()).collect(),
        };
        bytes[*at..][..row.len()].copy_from_slice(&row);
    }
    bytes
}
