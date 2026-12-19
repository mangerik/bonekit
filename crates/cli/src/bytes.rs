//! Base64 and SHA-256, as the Model Context Protocol asks for them. Too little for a library of its own.

pub fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let at = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
        let word = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            let sign = SIGNS[(word >> (18 - 6 * i) & 63) as usize];
            out.push(if i <= three.len() { sign.into() } else { '=' });
        }
    }
    out
}

/// FIPS 180-4, as hexadecimal digits.
pub fn sha256(bytes: &[u8]) -> String {
    let (first, rounds) = constants();
    let mut sum = first;
    let mut padded = bytes.to_vec();
    padded.push(0x80);
    padded.resize(padded.len().next_multiple_of(64), 0);
    if padded.len() - bytes.len() < 9 {
        padded.resize(padded.len() + 64, 0);
    }
    let end = padded.len() - 8;
    padded[end..].copy_from_slice(&(bytes.len() as u64 * 8).to_be_bytes());
    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (w, four) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *w = u32::from_be_bytes(*four);
        }
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let a = a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3;
            let b = b.rotate_right(17) ^ b.rotate_right(19) ^ b >> 10;
            w[i] = w[i - 16]
                .wrapping_add(a)
                .wrapping_add(w[i - 7])
                .wrapping_add(b);
        }
        let mut v = sum;
        for i in 0..64 {
            let [a, b, c, d, e, f, g, h] = v;
            let mixed = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let one = h.wrapping_add(mixed).wrapping_add(e & f ^ !e & g);
            let one = one.wrapping_add(rounds[i]).wrapping_add(w[i]);
            let mixed = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let two = mixed.wrapping_add(a & b ^ a & c ^ b & c);
            v = [one.wrapping_add(two), a, b, c, d.wrapping_add(one), e, f, g];
        }
        sum.iter_mut()
            .zip(v)
            .for_each(|(s, v)| *s = s.wrapping_add(v));
    }
    sum.iter().map(|s| format!("{s:08x}")).collect()
}

/// The first 32 bits behind the point of the square roots of the first 8 primes, and of the cube roots of the first 64.
fn constants() -> ([u32; 8], [u32; 64]) {
    let is_prime = |n: &u128| {
        (2..*n)
            .take_while(|d| d * d <= *n)
            .all(|d| !n.is_multiple_of(d))
    };
    let primes: Vec<u128> = (2..).filter(is_prime).take(64).collect();
    // The largest whole number whose power is not above the prime, both moved 32 bits to the left.
    let root = |prime: u128, power: u32| {
        let mut low = 0u128;
        for bit in (0..36).rev() {
            let next = low | 1 << bit;
            if next.pow(power) <= prime << (32 * power) {
                low = next;
            }
        }
        low as u32
    };
    let squares = std::array::from_fn(|i| root(primes[i], 2));
    (squares, std::array::from_fn(|i| root(primes[i], 3)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_that_of_rfc_4648() {
        let cases = ["", "f", "fo", "foo", "foob", "fooba", "foobar"];
        let wanted = [
            "", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy",
        ];
        assert_eq!(cases.map(|c| base64(c.as_bytes())), wanted);
    }

    #[test]
    fn sha256_is_that_of_fips_180_4() {
        let cases = [
            (
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ];
        for (text, sum) in cases {
            assert_eq!(sha256(text.as_bytes()), sum);
        }
    }
}
