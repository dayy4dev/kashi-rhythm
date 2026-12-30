use crate::colors::mix_rgb;

pub(super) fn flow_palette(
    base: [[u8; 3]; 3],
    is_chorus: bool,
    is_interlude: bool,
) -> [[u8; 3]; 3] {
    if is_interlude {
        [
            mix_rgb(base[1], base[2], 0.45),
            mix_rgb(base[2], base[0], 0.35),
            mix_rgb(base[0], base[1], 0.30),
        ]
    } else if is_chorus {
        [
            mix_rgb(base[0], base[1], 0.38),
            mix_rgb(base[1], base[2], 0.42),
            mix_rgb(base[2], base[0], 0.28),
        ]
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_palette_distinguishes_verse_chorus_and_interlude() {
        let base = [[220, 80, 90], [60, 180, 240], [250, 220, 120]];
        assert_eq!(flow_palette(base, false, false), base);
        let chorus = flow_palette(base, true, false);
        let interlude = flow_palette(base, false, true);
        assert_ne!(chorus, base);
        assert_ne!(interlude, base);
        assert_ne!(chorus, interlude);
    }
}
