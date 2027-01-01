//! Every operation against its definition on single numbers.

use super::{Factors, I16x8, I32x4, Pairs, transposed};
use core::array::from_fn;

/// Random lanes, with the ends of the range more often than chance has them.
struct Lanes(u32);

impl Lanes {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn short(&mut self) -> i16 {
        match self.next() % 8 {
            0 => i16::MIN,
            1 => i16::MAX,
            _ => self.next() as i16,
        }
    }

    fn shorts(&mut self) -> [i16; 8] {
        from_fn(|_| self.short())
    }

    /// Sums the decoder can reach: a few times a product of two 16-bit numbers.
    fn long(&mut self) -> i32 {
        (self.next() as i32) >> (self.next() % 24)
    }
}

/// The lanes of `v`, by way of products with one.
fn shorts(v: I16x8) -> [i16; 8] {
    let [low, high] = Pairs::zip(v, I16x8::zero()).map(|p| times(p, 1, 0));
    from_fn(|i| if i < 4 { low[i] } else { high[i - 4] } as i16)
}

/// The sums `p.0 * a + p.1 * b`.
fn times(p: Pairs, a: i16, b: i16) -> [i32; 4] {
    p.mul_add(Factors::new(a, b), I32x4::splat(0)).to_array()
}

/// Four lanes of any 32-bit numbers, put together from 16-bit ones.
fn longs(v: [i32; 4]) -> I32x4 {
    let low = Pairs::new(v.map(|v| (v & 0x7fff) as i16), v.map(|v| (v >> 17) as i16));
    let rest = Pairs::new(v.map(|v| (v >> 15 & 3) as i16), [0; 4]);
    let mut sum = low.mul_add(Factors::new(1, 0), I32x4::splat(0));
    for _ in 0..8 {
        sum = low.mul_add(Factors::new(0, 1 << 14), sum);
    }
    let rest = rest.mul_add(Factors::new(1 << 14, 0), I32x4::splat(0));
    sum + rest + rest
}

#[test]
fn rearranging_moves_every_lane_where_it_says() {
    let mut rng = Lanes(7);
    for _ in 0..200 {
        let (a, b) = (rng.shorts(), rng.shorts());
        let (x, y) = (I16x8::load(&a), I16x8::load(&b));
        assert_eq!(shorts(x), a);
        assert_eq!(shorts(I16x8::zero()), [0; 8]);
        let both = |p: Pairs| (times(p, 1, 0), times(p, 0, 1));
        let four = |v: &[i16; 8], at: usize| from_fn(|i| i32::from(v[at + i]));
        let [low, high] = Pairs::zip(x, y);
        assert_eq!(both(low), (four(&a, 0), four(&b, 0)));
        assert_eq!(both(high), (four(&a, 4), four(&b, 4)));
        assert_eq!(both(Pairs::zip_halves(x)), (four(&a, 0), four(&a, 4)));

        let one = Pairs::new([1, 0, 1, 0], [0, 1, 0, 1]);
        let factors = |f: Factors| {
            let [p, q, ..] = one.mul_add(f, I32x4::splat(0)).to_array();
            (p as i16, q as i16)
        };
        let want = |at: [(usize, usize); 4]| at.map(|(i, j)| (a[i], a[j]));
        assert_eq!(
            x.even_and_odd_factors().map(factors),
            want([(0, 2), (4, 6), (1, 3), (5, 7)])
        );
        assert_eq!(
            x.neighbour_factors().map(factors),
            want([(0, 1), (2, 3), (4, 5), (6, 7)])
        );
    }
}

#[test]
fn arithmetic_matches_single_numbers() {
    let mut rng = Lanes(9);
    for _ in 0..2000 {
        let a = rng.shorts();
        // The one sum of two products that leaves 32 bits is not asked for.
        let (f, g) = (rng.short().max(-32767), rng.short().max(-32767));
        let sum: [i32; 4] =
            from_fn(|i| i32::from(a[i]) * i32::from(f) + i32::from(a[4 + i]) * i32::from(g));
        assert_eq!(times(Pairs::zip_halves(I16x8::load(&a)), f, g), sum);

        let (p, q): ([i32; 4], [i32; 4]) = (from_fn(|_| rng.long()), from_fn(|_| rng.long()));
        let (x, y) = (longs(p), longs(q));
        assert_eq!(x.to_array(), p);
        assert_eq!((x + y).to_array(), from_fn(|i| p[i].wrapping_add(q[i])));
        assert_eq!((x - y).to_array(), from_fn(|i| p[i].wrapping_sub(q[i])));
        assert_eq!(x.shr(12).to_array(), p.map(|v| v >> 12));
        assert_eq!(x.reverse().to_array(), from_fn(|i| p[3 - i]));
        assert_eq!(I32x4::splat(p[0]).to_array(), [p[0]; 4]);
        let all: [i32; 8] = from_fn(|i| if i < 4 { p[i] } else { q[i - 4] });
        assert_eq!(
            shorts(x.narrow(y)),
            all.map(|v| v.clamp(-32768, 32767) as i16)
        );

        let max = ((1u32 << (8 + rng.next() % 9)) - 1) as u16;
        let row: [u16; 8] = from_fn(|_| rng.next() as u16 & max);
        let small = |v: i32| v >> 8;
        let (x, y) = (longs(p.map(small)), longs(q.map(small)));
        let want: [u16; 8] =
            from_fn(|i| (i32::from(row[i]) + small(all[i])).clamp(0, i32::from(max)) as u16);
        let mut got = row;
        x.add_to_row(y, &mut got, max);
        assert_eq!(got, want);
        let mut got = [row[0], row[1], row[2], row[3]];
        x.add_to_four(&mut got, max);
        assert_eq!(got, want[..4]);
    }
}

#[test]
fn filter_operations_match_single_numbers() {
    let mut rng = Lanes(11);
    for _ in 0..500 {
        let rows: [[u16; 8]; 4] = from_fn(|_| from_fn(|_| rng.next() as u16));
        let columns = I32x4::columns(rows);
        let want: [[i32; 4]; 8] = from_fn(|j| rows.map(|r| i32::from(r[j])));
        assert_eq!(columns.map(I32x4::to_array), want);
        assert_eq!(I32x4::rows(columns), rows);
        assert_eq!(columns[3].rows_2(columns[6]), rows.map(|r| [r[3], r[6]]));
        let four = rows.map(|r| [r[0], r[1], r[2], r[3]]);
        assert_eq!(I32x4::columns_4(four).map(I32x4::to_array), want[..4]);

        let v = I32x4::load_four(&four[0]);
        assert_eq!(v.to_array(), four[0].map(i32::from));
        let mut back = [0; 4];
        v.store_four(&mut back);
        assert_eq!(back, four[0]);

        let [a, b, c, d]: [[i32; 4]; 4] = from_fn(|_| from_fn(|_| rng.long()));
        let [x, y, z, w] = [a, b, c, d].map(longs);
        assert_eq!(x.ends(), (a[0], a[3]));
        assert_eq!(x.abs().to_array(), a.map(i32::wrapping_abs));
        let clip = |i: usize| a[i].max(b[i]).min(c[i]);
        assert_eq!(x.clip(y, z).to_array(), from_fn(clip));
        let pick = |i: usize| if a[i] < b[i] { c[i] } else { d[i] };
        assert_eq!(x.if_below(y, z, w).to_array(), from_fn(pick));
    }
}

#[test]
fn transposing_exchanges_rows_and_columns() {
    let rows: [[u16; 8]; 8] = from_fn(|y| from_fn(|x| (100 * y + x) as u16));
    let turned = transposed(rows);
    assert_eq!(turned, from_fn(|y| from_fn(|x| (100 * x + y) as u16)));
}
