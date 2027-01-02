//! Packing as the parts of a zip have it (method 8, RFC 1951), both ways. A file comes from anywhere, so what is unpacked is held to the size that was said,
//! takes memory only as it comes, and every table and every step back is checked. The packer has one way: it looks back a while for each run, takes the longer
//! of two that begin beside each other, and gives each block of some 32,000 signs its own codes.

use ludwig_math::sorted::sort_by;

/// How far back a run may begin, and the longest one.
const WINDOW: usize = 1 << 15;
const LONGEST: usize = 258;
/// The sign that ends a block.
const END: usize = 256;
/// The order in which the lengths of the codes for lengths are written.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// The shortest run that the sign 257 + `i` stands for, and how many bits say how much longer it is.
fn run_of(i: usize) -> (usize, u32) {
    match i {
        0..8 => (3 + i, 0),
        28 => (LONGEST, 0),
        _ => (3 + ((4 + i % 4) << (i / 4 - 1)), i as u32 / 4 - 1),
    }
}

/// The same for how far back it begins.
fn back_of(i: usize) -> (usize, u32) {
    if i < 4 { (1 + i, 0) } else { (1 + ((2 + i % 2) << (i / 2 - 1)), i as u32 / 2 - 1) }
}

/// The code of each sign from the lengths, as it lies in the bits: the last bit first. `None` where the lengths are no whole set.
fn codes(lengths: &[u8]) -> Option<Vec<u16>> {
    let mut count = [0u32; 16];
    lengths.iter().for_each(|l| count[usize::from(*l)] += 1);
    count[0] = 0;
    let (mut next, mut code) = ([0u32; 16], 0);
    for bits in 1..16 {
        code = (code + count[bits - 1]) << 1;
        next[bits] = code;
    }
    // One code alone may be of one bit, as where all runs begin equally far back.
    let used: u32 = count.iter().sum();
    let room: u32 = (1..16).map(|bits| count[bits] << (15 - bits)).sum();
    if room != 1 << 15 && !(used <= 1 && used == count[1]) {
        return None;
    }
    let of = |l: &u8| {
        let bits = usize::from(*l);
        if bits == 0 {
            return 0;
        }
        next[bits] += 1;
        ((next[bits] - 1) as u16).reverse_bits() >> (16 - bits)
    };
    Some(lengths.iter().map(of).collect())
}

/// What the next bits stand for: by all that the longest code may be, the sign and how many bits it took; 0 bits for none.
struct Table {
    of: Vec<(u16, u8)>,
    bits: u32,
}

impl Table {
    fn new(lengths: &[u8]) -> Result<Self, &'static str> {
        let codes = codes(lengths).ok_or("its codes do not fit together")?;
        let bits = lengths.iter().copied().max().unwrap_or(0).max(1);
        let mut of = vec![(0, 0); 1 << bits];
        for (sign, (code, length)) in codes.iter().zip(lengths).enumerate().filter(|(_, (_, l))| **l > 0) {
            of.iter_mut().skip(usize::from(*code)).step_by(1 << length).for_each(|at| *at = (sign as u16, *length));
        }
        Ok(Self { of, bits: u32::from(bits) })
    }
}

/// What is packed, read bit by bit.
struct Bits<'a> {
    from: &'a [u8],
    at: usize,
    held: u64,
    n: u32,
}

const SHORT: &str = "it ends too early";

impl Bits<'_> {
    fn fill(&mut self) {
        while self.n <= 56
            && let Some(byte) = self.from.get(self.at)
        {
            self.held |= u64::from(*byte) << self.n;
            self.at += 1;
            self.n += 8;
        }
    }

    fn drop(&mut self, bits: u32) -> Result<(), &'static str> {
        self.n = self.n.checked_sub(bits).ok_or(SHORT)?;
        self.held >>= bits;
        Ok(())
    }

    /// The next `bits`, at most 16.
    fn take(&mut self, bits: u32) -> Result<usize, &'static str> {
        self.fill();
        let got = self.held & ((1 << bits) - 1);
        self.drop(bits)?;
        Ok(got as usize)
    }

    fn sign(&mut self, table: &Table) -> Result<usize, &'static str> {
        self.fill();
        let (sign, bits) = table.of[(self.held & ((1 << table.bits) - 1)) as usize];
        if bits == 0 {
            return Err("it has a code that stands for nothing");
        }
        self.drop(u32::from(bits))?;
        Ok(usize::from(sign))
    }
}

/// Unpacks to exactly `size` bytes, or says why not.
pub(super) fn unpack(from: &[u8], size: usize) -> Result<Vec<u8>, &'static str> {
    let mut bits = Bits { from, at: 0, held: 0, n: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => {
                bits.drop(bits.n % 8)?;
                let (long, check) = (bits.take(16)?, bits.take(16)?);
                if long != !check & 0xffff {
                    return Err("a plain piece has two lengths");
                }
                if size - out.len() < long {
                    return Err(LARGE);
                }
                for _ in 0..long {
                    out.push(bits.take(8)? as u8);
                }
            }
            1 => {
                let signs: Vec<u8> = (0..288)
                    .map(|i| {
                        if i < 144 {
                            8
                        } else if i < 256 {
                            9
                        } else if i < 280 {
                            7
                        } else {
                            8
                        }
                    })
                    .collect();
                block(&mut bits, &Table::new(&signs)?, &Table::new(&[5; 32])?, size, &mut out)?;
            }
            2 => {
                let (signs, backs) = tables(&mut bits)?;
                block(&mut bits, &signs, &backs, size, &mut out)?;
            }
            _ => return Err("it has a piece of no known kind"),
        }
        if last {
            break;
        }
    }
    if out.len() != size {
        return Err("it is smaller than it says");
    }
    if bits.at - (bits.n / 8) as usize != from.len() {
        return Err("something follows its end");
    }
    if bits.held & ((1 << (bits.n % 8)) - 1) != 0 {
        return Err("its last bits say something");
    }
    Ok(out)
}

const LARGE: &str = "it is larger than it says";

/// The codes at the head of a block: those of the signs and those of how far back.
fn tables(bits: &mut Bits) -> Result<(Table, Table), &'static str> {
    let (signs, backs, n) = (bits.take(5)? + 257, bits.take(5)? + 1, bits.take(4)? + 4);
    let mut lengths = [0u8; 19];
    for at in &ORDER[..n] {
        lengths[*at] = bits.take(3)? as u8;
    }
    let table = Table::new(&lengths)?;
    let mut all: Vec<u8> = Vec::with_capacity(signs + backs);
    while all.len() < signs + backs {
        let sign = bits.sign(&table)?;
        let (length, times) = match sign {
            16 => (*all.last().ok_or("it repeats a length before the first")?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            _ => (sign as u8, 1),
        };
        all.resize(all.len() + times, length);
    }
    if all.len() > signs + backs || all[END] == 0 {
        return Err("its codes do not fit together");
    }
    let far = all.split_off(signs);
    // No run at all is said with no code at all.
    let far = if far.iter().all(|l| *l == 0) { vec![1] } else { far };
    Ok((Table::new(&all)?, Table::new(&far)?))
}

fn block(bits: &mut Bits, signs: &Table, backs: &Table, size: usize, out: &mut Vec<u8>) -> Result<(), &'static str> {
    loop {
        let sign = bits.sign(signs)?;
        if sign == END {
            return Ok(());
        }
        if sign < END {
            if out.len() == size {
                return Err(LARGE);
            }
            out.push(sign as u8);
            continue;
        }
        let (i, over) = (sign - END - 1, "it has a code that stands for nothing");
        if i > 28 {
            return Err(over);
        }
        let (run, more) = run_of(i);
        let run = run + bits.take(more)?;
        let i = bits.sign(backs)?;
        if i > 29 {
            return Err(over);
        }
        let (back, more) = back_of(i);
        let from = out.len().checked_sub(back + bits.take(more)?).ok_or("a run begins before the start")?;
        if size - out.len() < run {
            return Err(LARGE);
        }
        // It may reach into what it makes itself.
        for at in from..from + run {
            out.push(out[at]);
        }
    }
}

/// A byte as it is, or a run from before: how long, and how far back.
#[derive(Clone, Copy)]
enum Sign {
    Byte(u8),
    Run(u16, u16),
}

/// How many earlier places are looked at for a run, and how many signs share their codes.
const LOOKS: usize = 96;
const BLOCK: usize = 1 << 15;

/// Packs all of it.
pub(super) fn pack(of: &[u8]) -> Vec<u8> {
    let mut out = Packed::default();
    let mut seen = Seen { of, heads: vec![u32::MAX; 1 << 15], before: vec![u32::MAX; of.len().min(WINDOW)] };
    let (mut at, mut signs) = (0, Vec::new());
    let mut found = seen.run(0);
    while at < of.len() {
        let next = if found.0 < LONGEST { seen.run(at + 1) } else { (0, 0) };
        if found.0 < 3 || next.0 > found.0 {
            signs.push(Sign::Byte(of[at]));
            (at, found) = (at + 1, next);
        } else {
            signs.push(Sign::Run(found.0 as u16, found.1 as u16));
            // The place after the first was looked at just now, or is passed over with the others.
            let looked = at + if found.0 < LONGEST { 2 } else { 1 };
            for at in looked..at + found.0 {
                seen.keep(at);
            }
            at += found.0;
            found = seen.run(at);
        }
        if signs.len() == BLOCK {
            out.block(&signs, at == of.len());
            signs.clear();
        }
    }
    if !signs.is_empty() || of.is_empty() {
        out.block(&signs, true);
    }
    out.bits(0, 7);
    out.bytes
}

/// Where each three bytes stood last, and where the same stood before that.
struct Seen<'a> {
    of: &'a [u8],
    heads: Vec<u32>,
    before: Vec<u32>,
}

impl Seen<'_> {
    /// Keeps the place, and gives the last one before it that may begin alike.
    fn keep(&mut self, at: usize) -> Option<usize> {
        let [a, b, c] = *self.of.get(at..at + 3)?.first_chunk()?;
        let sum = (u32::from(a) | u32::from(b) << 8 | u32::from(c) << 16).wrapping_mul(0x9e37_79b1) >> 17;
        let was = std::mem::replace(&mut self.heads[sum as usize], at as u32);
        self.before[at % WINDOW] = was;
        Some(was as usize).filter(|was| *was != u32::MAX as usize)
    }

    /// The longest run that begins at this place, and how far back; it keeps the place.
    fn run(&mut self, at: usize) -> (usize, usize) {
        let mut best = (0, 0);
        let Some(mut from) = self.keep(at) else { return best };
        let here = &self.of[at..self.of.len().min(at + LONGEST)];
        for _ in 0..LOOKS {
            if at - from > WINDOW {
                break;
            }
            let there = &self.of[from..];
            if best.0 < here.len() && there[best.0] == here[best.0] {
                let long = here.iter().zip(there).take_while(|(a, b)| a == b).count();
                if long > best.0 {
                    best = (long, at - from);
                }
            }
            let was = self.before[from % WINDOW] as usize;
            // A place that was overwritten names a later one.
            if best.0 == here.len() || was >= from {
                break;
            }
            from = was;
        }
        if best.0 < 3 { (0, 0) } else { best }
    }
}

/// What is packed, written bit by bit.
#[derive(Default)]
struct Packed {
    bytes: Vec<u8>,
    held: u64,
    n: u32,
}

impl Packed {
    fn bits(&mut self, of: usize, n: u32) {
        self.held |= (of as u64) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.bytes.push(self.held as u8);
            self.held >>= 8;
            self.n -= 8;
        }
    }

    fn block(&mut self, signs: &[Sign], last: bool) {
        // Each set has two codes at least, as a reader may refuse one alone.
        let (mut count, mut far) = ([0u32; 286], [0u32; 30]);
        (count[0], count[END], far[0], far[1]) = (1, 1, 1, 1);
        for sign in signs {
            match *sign {
                Sign::Byte(b) => count[usize::from(b)] += 1,
                Sign::Run(run, back) => {
                    count[END + 1 + nth(run_of, 29, run)] += 1;
                    far[nth(back_of, 30, back)] += 1;
                }
            }
        }
        let (own, backs) = (lengths(&count, 15), lengths(&far, 15));
        let to = |all: &[u8], least: usize| all.iter().rposition(|l| *l > 0).map_or(least, |i| (i + 1).max(least));
        let (n, m) = (to(&own, 257), to(&backs, 1));
        let said = repeats(&[&own[..n], &backs[..m]].concat());
        let mut count = [0u32; 19];
        said.iter().for_each(|(sign, ..)| count[*sign] += 1);
        (count[0], count[18]) = (count[0].max(1), count[18].max(1));
        let heads = lengths(&count, 7);
        let k = ORDER.iter().rposition(|i| heads[*i] > 0).map_or(4, |i| (i + 1).max(4));
        self.bits(usize::from(last) | 2 << 1 | (n - 257) << 3 | (m - 1) << 8 | (k - 4) << 13, 17);
        ORDER[..k].iter().for_each(|i| self.bits(usize::from(heads[*i]), 3));
        let codes_of = |lengths: &[u8]| codes(lengths).unwrap_or_default();
        let (head_codes, own_codes, back_codes) = (codes_of(&heads), codes_of(&own), codes_of(&backs));
        for (sign, more, bits) in said {
            self.bits(usize::from(head_codes[sign]), u32::from(heads[sign]));
            self.bits(more, bits);
        }
        for sign in signs {
            match *sign {
                Sign::Byte(b) => self.bits(usize::from(own_codes[usize::from(b)]), u32::from(own[usize::from(b)])),
                Sign::Run(run, back) => {
                    let (i, j) = (nth(run_of, 29, run), nth(back_of, 30, back));
                    let at = END + 1 + i;
                    self.bits(usize::from(own_codes[at]), u32::from(own[at]));
                    self.bits(usize::from(run) - run_of(i).0, run_of(i).1);
                    self.bits(usize::from(back_codes[j]), u32::from(backs[j]));
                    self.bits(usize::from(back) - back_of(j).0, back_of(j).1);
                }
            }
        }
        self.bits(usize::from(own_codes[END]), u32::from(own[END]));
    }
}

/// Which of the `n` signs stands for `v`: the last that does not begin above it.
fn nth(of: fn(usize) -> (usize, u32), n: usize, v: u16) -> usize {
    let (mut low, mut high) = (0, n);
    while high - low > 1 {
        let mid = (low + high) / 2;
        if of(mid).0 <= usize::from(v) { low = mid } else { high = mid }
    }
    low
}

/// The lengths of the codes as they are written: each, or how often the one before or none comes again; with what says how often, and in how many bits.
fn repeats(lengths: &[u8]) -> Vec<(usize, usize, u32)> {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(length) = lengths.get(at).copied() {
        let times = lengths[at..].iter().take_while(|l| **l == length).count();
        let again = at > 0 && lengths[at - 1] == length;
        let (sign, took, least, bits) = match times {
            11.. if length == 0 => (18, times.min(138), 11, 7),
            3.. if length == 0 => (17, times, 3, 3),
            3.. if again => (16, times.min(6), 3, 2),
            _ => (usize::from(length), 1, 1, 0),
        };
        out.push((sign, took - least, bits));
        at += took;
    }
    out
}

/// How long the code of each sign is, by how often it comes: none for none, and at most `most` bits. Two signs at least are there.
fn lengths(count: &[u32], most: u8) -> Vec<u8> {
    let mut signs: Vec<usize> = (0..count.len()).filter(|i| count[*i] > 0).collect();
    sort_by(&mut signs, |a, b| (count[*a], a).cmp(&(count[*b], b)));
    let n = signs.len();
    // The two rarest are put together until one is left: first the signs, then what was put together, each in its order.
    let (mut weight, mut above): (Vec<u32>, Vec<usize>) =
        (signs.iter().map(|i| count[*i]).collect(), vec![0; 2 * n - 1]);
    let (mut leaf, mut made) = (0, n);
    for to in n..2 * n - 1 {
        let mut least = || {
            let at = if leaf < n && (made == to || weight[leaf] <= weight[made]) { &mut leaf } else { &mut made };
            *at += 1;
            *at - 1
        };
        let (a, b) = (least(), least());
        (above[a], above[b]) = (to, to);
        weight.push(weight[a] + weight[b]);
    }
    let mut deep = vec![0u32; 2 * n - 1];
    (0..2 * n - 2).rev().for_each(|i| deep[i] = deep[above[i]] + 1);
    // What is too long is cut to the most, and others give way for it, the rarest first; what room is left goes to the most frequent.
    let most = u32::from(most);
    let mut own: Vec<u32> = deep[..n].iter().map(|d| (*d).min(most)).collect();
    let mut room: u32 = own.iter().map(|l| 1 << (most - l)).sum();
    while room > 1 << most {
        let Some(at) = (0..n).filter(|i| own[*i] < most).max_by_key(|i| (own[*i], n - i)) else { break };
        own[at] += 1;
        room -= 1 << (most - own[at]);
    }
    for l in own.iter_mut().rev() {
        while *l > 1 && room + (1 << (most - *l)) <= 1 << most {
            room += 1 << (most - *l);
            *l -= 1;
        }
    }
    let mut out = vec![0; count.len()];
    signs.iter().zip(own).for_each(|(i, l)| out[*i] = l as u8);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(mut bits: u64) -> impl FnMut() -> usize {
        move || {
            bits = bits.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (bits >> 33) as usize
        }
    }

    /// Bytes of every kind: nothing, one, the same again and again, text, and no order at all.
    fn samples() -> Vec<Vec<u8>> {
        let mut next = numbers(7);
        let mut all = vec![vec![], vec![7], vec![0; 3], vec![9; 100_000], b"ab".repeat(40_000), (0..=255).collect()];
        all.push((0..70_000).map(|_| next() as u8).collect());
        all.push(
            (0..200_000)
                .flat_map(|i| format!("{{\"x\":{},\"n\":{i}}},", next() % 5_000).into_bytes())
                .take(900_000)
                .collect(),
        );
        for n in 0..300 {
            let (signs, long) = (1 + next() % 9, next() % 600);
            all.push((0..long + n).map(|_| (next() % signs) as u8).collect());
        }
        // Codes as unlike as they can be: each twice as often as the one before.
        let mut rare: Vec<u8> = (0..20u8).flat_map(|i| vec![i; 1 << i]).collect();
        (1..rare.len()).for_each(|i| rare.swap(i, next() % (i + 1)));
        all.push(rare);
        all
    }

    #[test]
    fn what_is_packed_comes_back() {
        for of in samples() {
            let packed = pack(&of);
            assert!(unpack(&packed, of.len()).as_deref() == Ok(&of[..]), "{} bytes", of.len());
            assert_eq!(packed, pack(&of), "the same bytes each time");
            assert!(unpack(&packed, of.len() + 1).is_err());
            assert!(of.is_empty() || unpack(&packed, of.len() - 1).is_err());
            assert!(unpack(&[&packed[..], &[0]].concat(), of.len()).is_err());
            assert!(unpack(&packed[..packed.len() - 1], of.len()).is_err());
        }
    }

    /// The three kinds of piece as others write them.
    #[test]
    fn each_kind_of_piece_is_read() {
        assert_eq!(unpack(&[1, 3, 0, 0xfc, 0xff, b'a', b'b', b'c'], 3).as_deref(), Ok(&b"abc"[..]));
        assert_eq!(
            unpack(&[0x4b, 0x4c, 0x4a, 0x4e, 0x4c, 0x4a, 0x4e, 0x4c, 0x4a, 0x06, 0x00], 9).as_deref(),
            Ok(&b"abcabcabc"[..])
        );
        assert_eq!(unpack(&[0x4b, 0x04, 0x02, 0x00], 1).ok(), None);
        assert_eq!(unpack(&[7], 0), Err("it has a piece of no known kind"));
        assert_eq!(unpack(&[1, 3, 0, 0, 0], 3), Err("a plain piece has two lengths"));
        assert_eq!(unpack(&[], 0), Err(SHORT));
    }

    /// Whatever the bytes are, the answer is bytes of the size that was said, or a reason.
    #[test]
    fn damage_ends_in_a_reason() {
        let mut next = numbers(11);
        let of: Vec<u8> = (0..3_000).flat_map(|i| format!("{},", next() % (i + 2)).into_bytes()).collect();
        let packed = pack(&of);
        for at in 0..packed.len().min(4_000) {
            let mut bad = packed.clone();
            bad[at] ^= 1 << (next() % 8);
            assert!(
                unpack(&bad, of.len()).is_err_and(|why| !why.is_empty())
                    || unpack(&bad, of.len()).unwrap().len() == of.len()
            );
        }
        for _ in 0..20_000 {
            let bad: Vec<u8> = (0..next() % 90).map(|_| next() as u8).collect();
            let size = next() % 500;
            assert!(unpack(&bad, size).is_err() || unpack(&bad, size).unwrap().len() == size);
        }
    }
}
