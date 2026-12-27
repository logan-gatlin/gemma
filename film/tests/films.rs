use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, PoisonError},
};

pub const RATE: f64 = 30.;
pub const FRAMES: u32 = 90;
pub const LENGTH: f64 = 3.;
pub const FILMS: [(&str, &str); 14] = [
    (
        "plain.mp4",
        "-c:v libx264 -pix_fmt yuv420p -g 30 -bf 3 -c:a aac",
    ),
    (
        "open.mp4",
        "-an -c:v libx264 -pix_fmt yuv420p -bf 3 -x264-params open-gop=1:keyint=24",
    ),
    (
        "open.mkv",
        "-c:v libx265 -pix_fmt yuv420p10le -x265-params log-level=none:open-gop=1:keyint=24 -c:a libopus",
    ),
    ("late.ts", "-an -c:v libx264 -pix_fmt yuv420p -g 30 -bf 3"),
    (
        "small.webm",
        "-c:v libvpx-vp9 -b:v 0 -crf 30 -g 30 -c:a libvorbis",
    ),
    (
        "single.mov",
        "-c:v prores_ks -profile:v 4444 -c:a pcm_s16le",
    ),
    ("old.avi", "-an -c:v mjpeg -pix_fmt yuvj422p"),
    ("moving.gif", "-an -c:v gif"),
    (
        "noise.mp4",
        "-an -vf noise=alls=30:allf=t -c:v libx264 -g 30 -movflags +faststart",
    ),
    (
        "blue-601.mp4",
        "-an -t 0.1 -vf format=gbrp,drawbox=c=0x3366cc:t=fill,scale=out_color_matrix=bt601:out_range=tv,format=yuv420p,setparams=colorspace=smpte170m:color_primaries=bt709:color_trc=bt709:range=tv -c:v libx264 -qp 5",
    ),
    (
        "blue-709.mp4",
        "-an -t 0.1 -vf format=gbrp,drawbox=c=0x3366cc:t=fill,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv -c:v libx264 -qp 5",
    ),
    (
        "blue-2020.mkv",
        "-an -t 0.1 -vf format=gbrp,drawbox=c=0x3366cc:t=fill,scale=out_color_matrix=bt2020:out_range=tv,format=yuv422p10le,setparams=colorspace=bt2020nc:color_primaries=bt709:color_trc=bt709:range=tv -c:v libx264 -qp 5",
    ),
    (
        "twice.mkv",
        "-an -vf setpts=PTS-eq(N\\,85) -fps_mode passthrough -c:v libx264 -g 30 -bf 3",
    ),
    (
        "one.mp4",
        "-an -frames:v 1 -c:v libx264 -bsf:v filter_units=pass_types=5",
    ),
];

pub fn film(name: &str) -> PathBuf {
    static MAKING: Mutex<()> = Mutex::new(());
    let _one = MAKING.lock().unwrap_or_else(PoisonError::into_inner);
    let number = format!(
        "color=black:s=16x1:r={RATE}:d={LENGTH},format=gray,\
         geq=lum='16+219*mod(floor(N/pow(2,X)),2)',scale=128:16:flags=neighbor:in_range=tv:out_range=tv,\
         pad=128:64:0:0:gray"
    );
    let sound = "sine=440:r=48000:d=3.37";
    let (_, flags) = FILMS.iter().find(|(own, _)| *own == name).unwrap();
    let mut hash = DefaultHasher::new();
    (&number, sound, flags).hash(&mut hash);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file = folder.join(format!("{:x}-{name}", hash.finish()));
    if file.exists() {
        return file;
    }
    let part = folder.join(format!("{}-{name}", std::process::id()));
    let made = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", &number])
        .args(["-f", "lavfi", "-i", sound])
        .args(flags.split_whitespace())
        .arg(&part)
        .status()
        .unwrap();
    assert!(made.success(), "{name}");
    fs::rename(part, &file).unwrap();
    file
}
