//! Pictures in the TGA format, which models have in them.

/// The width, the height and the pixels of a TGA file, four bytes each from the
/// left top; `None` where it is none, or one of a rare kind.
pub(crate) fn read(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let header = bytes.get(..18)?;
    let word = |at: usize| usize::from(u16::from_le_bytes([header[at], header[at + 1]]));
    let (width, height) = (word(12), word(14));
    let size = match header[16] {
        8 => 1,
        24 => 3,
        32 => 4,
        _ => return None,
    };
    // Colors as they are, or shades of gray; both may be packed.
    let packed = match (header[2], size) {
        (2, 3 | 4) | (3, 1) => false,
        (10, 3 | 4) | (11, 1) => true,
        _ => return None,
    };
    let count = width.checked_mul(height).filter(|&count| count > 0)?;
    let mut rest = bytes.get(18 + usize::from(header[0])..)?;
    let mut rgba = Vec::with_capacity(count * 4);
    let mut push = |pixel: &[u8]| {
        rgba.extend_from_slice(&match *pixel {
            [gray] => [gray, gray, gray, 255],
            [blue, green, red] => [red, green, blue, 255],
            [blue, green, red, alpha] => [red, green, blue, alpha],
            _ => [0; 4],
        });
    };
    if packed {
        let mut done = 0;
        while done < count {
            let (&head, tail) = rest.split_first()?;
            let run = usize::from(head & 0x7f) + 1;
            let run = run.min(count - done);
            let same = head & 0x80 != 0;
            let used = if same { size } else { run * size };
            let (pixels, tail) = tail.split_at_checked(used)?;
            match same {
                true => (0..run).for_each(|_| push(pixels)),
                false => pixels.chunks_exact(size).for_each(&mut push),
            }
            rest = tail;
            done += run;
        }
    } else {
        rest.get(..count * size)?
            .chunks_exact(size)
            .for_each(&mut push);
    }
    // Rows go from the bottom up unless it says otherwise.
    if header[17] & 0x20 == 0 {
        let row = width * 4;
        for upper in 0..height / 2 {
            let lower = height - 1 - upper;
            let (above, below) = rgba.split_at_mut(lower * row);
            above[upper * row..][..row].swap_with_slice(&mut below[..row]);
        }
    }
    Some((width as u32, height as u32, rgba))
}

#[cfg(test)]
mod tests {
    use super::read;

    fn file(kind: u8, bits: u8, from_top: bool, pixels: &[u8]) -> Vec<u8> {
        let mut file = vec![0; 18];
        file[2] = kind;
        file[12] = 2;
        file[14] = 2;
        file[16] = bits;
        file[17] = if from_top { 0x20 } else { 0 };
        file.extend_from_slice(pixels);
        file
    }

    #[test]
    fn pictures_are_read_from_the_left_top() {
        let colors = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let (width, height, rgba) = read(&file(2, 24, true, &colors)).unwrap();
        assert_eq!((width, height), (2, 2));
        let expected = [3, 2, 1, 255, 6, 5, 4, 255, 9, 8, 7, 255, 12, 11, 10, 255];
        assert_eq!(rgba, expected);
        let (_, _, turned) = read(&file(2, 24, false, &colors)).unwrap();
        assert_eq!(turned[..8], expected[8..]);
    }

    #[test]
    fn packed_pictures_are_unpacked() {
        // Three of one pixel, and one of another.
        let packed = [0x82, 1, 2, 3, 4, 0x00, 5, 6, 7, 8];
        let (_, _, rgba) = read(&file(10, 32, true, &packed)).unwrap();
        assert_eq!(rgba[..4], rgba[8..12]);
        assert_eq!(rgba[12..], [7, 6, 5, 8]);
        assert_eq!(read(&file(10, 32, true, &packed[..5])), None);
        assert_eq!(read(b"no picture"), None);
    }
}
