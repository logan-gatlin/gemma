use super::still::{BAD, Result, floats, pixels};
use flate2::read::ZlibDecoder;
use image::{DynamicImage, ImageBuffer};
use std::io::{Read, Seek};

fn bytes<const N: usize>(file: &mut impl Read) -> Result<[u8; N]> {
    let mut value = [0; N];
    file.read_exact(&mut value)?;
    Ok(value)
}

fn unpack(mut source: &[u8], line: &mut [u8]) -> Result<()> {
    let mut at = 0;
    while at < line.len() {
        let [n] = bytes(&mut source)?;
        match n {
            0..=127 => {
                let end = at + usize::from(n) + 1;
                source.read_exact(line.get_mut(at..end).ok_or(BAD)?)?;
                at = end;
            }
            128 => {}
            _ => {
                let end = at + 257 - usize::from(n);
                line.get_mut(at..end)
                    .ok_or(BAD)?
                    .fill(bytes::<1>(&mut source)?[0]);
                at = end;
            }
        }
    }
    Ok(())
}

pub(super) fn read(mut file: impl Read + Seek) -> Result<DynamicImage> {
    let head: [u8; 26] = bytes(&mut file)?;
    let large = match head[5] {
        1 => false,
        2 => true,
        _ => return Err(BAD.into()),
    };
    let height = u32::from_be_bytes(head[14..18].try_into()?);
    let width = u32::from_be_bytes(head[18..22].try_into()?);
    let n = pixels(width, height)?;
    let channels = usize::from(u16::from_be_bytes([head[12], head[13]]));
    let colors = match head[25] {
        1 => 1,
        3 => 3,
        _ => return Err("This Photoshop file needs RGB or gray colors.".into()),
    };
    let step = match head[23] {
        8 => 1,
        16 => 2,
        32 => 4,
        _ => return Err(BAD.into()),
    };
    if !(colors..=56).contains(&channels) {
        return Err(BAD.into());
    }
    for long in [false, false, large] {
        let len = if long {
            i64::try_from(u64::from_be_bytes(bytes(&mut file)?))?
        } else {
            i64::from(u32::from_be_bytes(bytes(&mut file)?))
        };
        file.seek_relative(len)?;
    }
    let compression = u16::from_be_bytes(bytes(&mut file)?);
    let rows = channels * height as usize;
    let length = width as usize * step;
    let mut sizes = Vec::new();
    if compression == 1 {
        if rows > 8_000_000 {
            return Err(BAD.into());
        }
        for _ in 0..rows {
            sizes.push(if large {
                u32::from_be_bytes(bytes(&mut file)?) as usize
            } else {
                usize::from(u16::from_be_bytes(bytes(&mut file)?))
            });
        }
    }
    let count = channels.min(colors + 1);
    if n * count * step > 1 << 30 || compression > 3 {
        return Err(BAD.into());
    }
    let mut source: Box<dyn Read + '_> = if compression >= 2 {
        Box::new(ZlibDecoder::new(file))
    } else {
        Box::new(file)
    };
    let mut line = vec![0; length];
    let mut rgba = vec![u16::MAX; n * 4];
    let mut hdr = if step == 4 { vec![1f32; n * 4] } else { vec![] };
    for c in 0..count {
        for y in 0..height as usize {
            if compression == 1 {
                let size = sizes[c * height as usize + y];
                if size > 2 * length + 2 {
                    return Err(BAD.into());
                }
                let mut packed = vec![0; size];
                source.read_exact(&mut packed)?;
                unpack(&packed, &mut line)?;
            } else {
                source.read_exact(&mut line)?;
                if compression == 3 {
                    if step == 2 {
                        let mut sum = 0u16;
                        for word in line.as_chunks_mut::<2>().0 {
                            sum = sum.wrapping_add(u16::from_be_bytes(*word));
                            *word = sum.to_be_bytes();
                        }
                    } else {
                        for i in 1..length {
                            line[i] = line[i].wrapping_add(line[i - 1]);
                        }
                    }
                }
            }
            for x in 0..width as usize {
                let at = (y * width as usize + x) * 4;
                let start = at + if c == colors { 3 } else { c };
                let end = if colors == 1 && c == 0 {
                    at + 3
                } else {
                    start + 1
                };
                if step == 4 {
                    let sample = std::array::from_fn(|i| {
                        line[if compression == 3 {
                            x + i * width as usize
                        } else {
                            x * 4 + i
                        }]
                    });
                    hdr[start..end].fill(f32::from_be_bytes(sample));
                } else {
                    let sample = if step == 1 {
                        [line[x]; 2]
                    } else {
                        [line[2 * x], line[2 * x + 1]]
                    };
                    rgba[start..end].fill(u16::from_be_bytes(sample));
                }
            }
        }
    }
    if step == 4 {
        return floats(width, height, 4, &hdr);
    }
    Ok(DynamicImage::ImageRgba16(
        ImageBuffer::from_raw(width, height, rgba).ok_or(BAD)?,
    ))
}
