use half::f16;
use std::{borrow::Cow, sync::LazyLock};

pub fn opaque(data: &[u8], linear: bool) -> Option<Cow<'_, [u8]>> {
    if !linear {
        let alpha = data.as_chunks::<4>().0.iter().fold(255, |a, p| a & p[3]);
        return (alpha == 255).then_some(Cow::Borrowed(data));
    }
    static DISPLAY: LazyLock<Vec<u8>> = LazyLock::new(|| {
        (0..=0x3c00)
            .map(|bits| {
                let c = f16::from_bits(bits).to_f32();
                let d = if c <= 0.0031308 {
                    c * 12.92
                } else {
                    1.055 * c.powf(1. / 2.4) - 0.055
                };
                (255. * d + 0.5) as u8
            })
            .collect()
    });
    let display = &*DISPLAY;
    let mut out = Vec::with_capacity(data.len() / 2);
    for pixel in data.as_chunks::<8>().0 {
        if pixel[6..] != [0, 0x3c] {
            return None;
        }
        for c in pixel[..6].as_chunks::<2>().0 {
            out.push(*display.get(u16::from_le_bytes(*c) as usize)?);
        }
        out.push(255);
    }
    Some(Cow::Owned(out))
}

pub fn linear(rgba: &[u8], out: &mut Vec<u8>) {
    static LIGHT: LazyLock<[[u8; 2]; 256]> = LazyLock::new(|| {
        std::array::from_fn(|i| {
            let c = i as f32 / 255.;
            let l = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
            f16::from_f32(l).to_le_bytes()
        })
    });
    let light = &*LIGHT;
    out.reserve(rgba.len() * 2);
    for c in rgba {
        out.extend_from_slice(&light[*c as usize]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_opaque_display_colours_can_travel_as_video() {
        let mut bytes = [4, 16, 250, 255, 64, 128, 192, 255];
        let mut light = Vec::new();
        linear(&bytes, &mut light);
        assert_eq!(opaque(&light, true).unwrap().as_ref(), bytes);
        bytes[7] = 254;
        assert!(opaque(&bytes, false).is_none());
        light[14..].copy_from_slice(&f16::from_f32(0.999).to_le_bytes());
        assert!(opaque(&light, true).is_none());
        light[14..].copy_from_slice(&f16::ONE.to_le_bytes());
        for value in [1.001, -0.01, f32::INFINITY, f32::NAN] {
            light[10..12].copy_from_slice(&f16::from_f32(value).to_le_bytes());
            assert!(opaque(&light, true).is_none());
        }
    }
}
