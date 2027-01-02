type Color = [u8; 4];

pub(super) fn product(a: u8, b: u8) -> u8 {
    ((u16::from(a) * u16::from(b) + 127) / 255) as u8
}

fn component(mode: u16, a: u8, b: u8) -> u8 {
    let light = |a, b| 255 - product(255 - a, 255 - b);
    let hard = |a, b| {
        if b < 128 {
            product(a, b * 2)
        } else {
            light(a, (b - 128) * 2 + 1)
        }
    };
    let divide = |a: u8, b: u8| {
        if a == 0 {
            0
        } else if a >= b {
            255
        } else {
            ((u16::from(a) * 255 + u16::from(b) / 2) / u16::from(b)) as u8
        }
    };
    match mode {
        1 => product(a, b),
        2 => light(a, b),
        3 => hard(b, a),
        4 => a.min(b),
        5 => a.max(b),
        6 => divide(a, 255 - b),
        7 => 255 - divide(255 - a, b),
        8 => hard(a, b),
        9 => {
            let (a, b) = (f64::from(a) / 255., f64::from(b) / 255.);
            let d = if a <= 0.25 {
                ((16. * a - 12.) * a + 4.) * a
            } else {
                a.sqrt()
            };
            let value = a + (2. * b - 1.) * if b <= 0.5 { a * (1. - a) } else { d - a };
            (value * 255.).round() as u8
        }
        10 => a.abs_diff(b),
        11 => (i32::from(a) + i32::from(b) - 2 * i32::from(product(a, b))) as u8,
        16 => a.saturating_add(b),
        17 => a.saturating_sub(b),
        18 => divide(a, b),
        _ => b,
    }
}

fn tint(mode: u16, a: Color, b: Color) -> [u8; 3] {
    let rgb = |[r, g, b, _]: Color| [r, g, b].map(|v| f64::from(v) / 255.);
    let low = |v: [f64; 3]| v.into_iter().fold(f64::INFINITY, f64::min);
    let high = |v: [f64; 3]| v.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let lum = |[r, g, b]: [f64; 3]| 0.3 * r + 0.59 * g + 0.11 * b;
    let (a, b) = (rgb(a), rgb(b));
    let mut color = if matches!(mode, 12 | 14) { b } else { a };
    if matches!(mode, 12 | 13) {
        let reference = if mode == 12 { a } else { b };
        let range = high(color) - low(color);
        let saturation = high(reference) - low(reference);
        let [r, g, b] = color;
        color = if r == g && g < b {
            [r, 0., saturation]
        } else if g == b && r > g {
            [saturation, g, 0.]
        } else if r == g && g == b {
            [r, 0., 0.]
        } else {
            color.map(|x| {
                if x == high(color) {
                    saturation
                } else {
                    (x - low(color)) * saturation / range
                }
            })
        };
    }
    let target = lum(if mode == 15 { b } else { a });
    let shift = target - lum(color);
    color = color.map(|x| x + shift);
    let (min, max, l) = (low(color), high(color), lum(color));
    if min < 0. {
        color = color.map(|x| l + (x - l) * l / (l - min));
    }
    if max > 1. {
        color = color.map(|x| l + (x - l) * (1. - l) / (max - l));
    }
    color.map(|x| (x * 255.) as u8)
}

pub(super) fn over(dst: &mut Color, src: Color, opacity: u8, mode: u16) {
    let a = product(src[3], opacity);
    let b = dst[3];
    if a == 0 {
        return;
    }
    if b == 0 {
        *dst = [src[0], src[1], src[2], a];
        return;
    }
    let both = product(a, b);
    let total = a + (b - both);
    let mix = |x: u8, y: u8, t: u8| {
        (i32::from(x) + (i32::from(y) - i32::from(x)) * i32::from(t) / i32::from(total)) as u8
    };
    let tint = if (12..=15).contains(&mode) {
        tint(mode, *dst, src)
    } else {
        std::array::from_fn(|i| component(mode, dst[i], src[i]))
    };
    for i in 0..3 {
        let base = mix(dst[i], src[i], a);
        dst[i] = if mode == 0 {
            base
        } else {
            let blend = mix(dst[i], tint[i], a);
            let lerp = |x: u8, y: u8, t: u8| {
                let v = (i32::from(y) - i32::from(x)) * i32::from(t) + 128;
                (i32::from(x) + ((v + (v >> 8)) >> 8)) as u8
            };
            lerp(lerp(base, blend, b), blend, both)
        };
    }
    dst[3] = total;
}
