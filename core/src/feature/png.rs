//! A 16×16 solid-colour PNG for placeholder textures. Synthetic, never copied from Minecraft.

const SIZE: u32 = 16;

#[must_use]
pub fn solid_png(rgb: [u8; 3]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((SIZE * (1 + SIZE * 3)) as usize);
    for _ in 0..SIZE {
        raw.push(0); // filter: none
        for _ in 0..SIZE {
            raw.extend_from_slice(&rgb);
        }
    }
    // zlib stream with one stored (uncompressed) deflate block; 784 bytes fit in one block.
    let len = u16::try_from(raw.len()).expect("16x16 RGB fits a stored block");
    let mut idat = vec![0x78, 0x01, 0x01];
    idat.extend_from_slice(&len.to_le_bytes());
    idat.extend_from_slice(&(!len).to_le_bytes());
    idat.extend_from_slice(&raw);
    idat.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&SIZE.to_be_bytes());
    ihdr.extend_from_slice(&SIZE.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB, deflate, no filter, no interlace

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [(b"IHDR", ihdr), (b"IDAT", idat), (b"IEND", Vec::new())] {
        png.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
        let start = png.len();
        png.extend_from_slice(kind);
        png.extend_from_slice(&data);
        let crc = crc32(&png[start..]);
        png.extend_from_slice(&crc.to_be_bytes());
    }
    png
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    for &x in bytes {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn be32(b: &[u8]) -> u32 {
        u32::from_be_bytes([b[0], b[1], b[2], b[3]])
    }

    #[test]
    fn checksums_match_known_answers() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn solid_png_is_valid() {
        let png = solid_png([0x12, 0x34, 0x56]);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let mut at = 8;
        let mut kinds = Vec::new();
        let mut idat = Vec::new();
        while at < png.len() {
            let len = be32(&png[at..]) as usize;
            let kind = &png[at + 4..at + 8];
            let data = &png[at + 8..at + 8 + len];
            let crc = be32(&png[at + 8 + len..]);
            assert_eq!(crc32(&png[at + 4..at + 8 + len]), crc, "bad CRC");
            if kind == b"IHDR" {
                assert_eq!(be32(data), 16);
                assert_eq!(be32(&data[4..]), 16);
                assert_eq!(&data[8..10], &[8, 2]);
            }
            if kind == b"IDAT" {
                idat.extend_from_slice(data);
            }
            kinds.push(String::from_utf8_lossy(kind).into_owned());
            at += 12 + len;
        }
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
        // zlib header, one stored block, Adler-32 of the raw scanlines.
        assert_eq!(&idat[..3], &[0x78, 0x01, 0x01]);
        let raw = &idat[7..idat.len() - 4];
        assert_eq!(raw.len(), 16 * (1 + 16 * 3));
        assert!(raw
            .chunks(49)
            .all(|row| row[0] == 0 && row[1..4] == [0x12, 0x34, 0x56]));
        assert_eq!(adler32(raw), be32(&idat[idat.len() - 4..]));
    }

    #[test]
    fn a_flipped_byte_breaks_the_crc() {
        let mut png = solid_png([1, 2, 3]);
        png[20] ^= 0xFF; // inside IHDR data
        assert_ne!(crc32(&png[12..29]), be32(&png[29..]));
    }
}
