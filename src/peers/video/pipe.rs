use std::{
    io::{BufRead as _, BufReader, Read, Write},
    process::{ChildStderr, Command, Stdio},
    sync::mpsc::{Sender, channel},
    time::Duration,
};

use super::Shape;

struct Pipe {
    input: Box<dyn Write + Send>,
    output: Box<dyn Read + Send>,
    progress: Sender<()>,
}

impl Pipe {
    fn open(mut command: Command, stats: bool) -> Option<(Self, Option<ChildStderr>)> {
        #[cfg(unix)]
        let (input, output) = {
            use std::os::unix::{io::OwnedFd, net::UnixStream};
            let (here, there) = UnixStream::pair().ok()?;
            command
                .stdin(OwnedFd::from(there.try_clone().ok()?))
                .stdout(OwnedFd::from(there));
            (here.try_clone().ok()?, here)
        };
        #[cfg(not(unix))]
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command
            .stderr(if stats { Stdio::piped() } else { Stdio::null() })
            .spawn()
            .ok()?;
        #[cfg(not(unix))]
        let (input, output) = (child.stdin.take()?, child.stdout.take()?);
        let log = child.stderr.take();
        let (progress, stop) = channel();
        std::thread::spawn(move || {
            while stop.recv_timeout(Duration::from_secs(2)).is_ok() {}
            let _ = child.kill();
            let _ = child.wait();
        });
        Some((
            Self {
                input: Box::new(input),
                output: Box::new(output),
                progress,
            },
            log,
        ))
    }

    fn send(&mut self, data: &[u8]) -> Option<()> {
        self.progress.send(()).ok()?;
        self.input.write_all(data).ok()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Writer {
    Nvidia444,
    Nvidia,
    Vaapi,
    Cpu,
}

impl Writer {
    fn open(self, shape: Shape, rate: u32, intra: bool) -> Option<Encoder> {
        let mut cmd = gemma::helper("ffmpeg");
        cmd.args(["-nostdin", "-v", "quiet", "-filter_threads", "4"]);
        if matches!(self, Self::Nvidia | Self::Nvidia444) {
            #[cfg(target_os = "linux")]
            if !std::path::Path::new("/dev/nvidiactl").exists() {
                return None;
            }
            cmd.args(["-init_hw_device", "cuda"]);
        }
        if self == Self::Vaapi {
            cmd.args(["-init_hw_device", "vaapi=gpu", "-filter_hw_device", "gpu"]);
        }
        let fps = shape.fps();
        cmd.args([
            "-f",
            "rawvideo",
            "-threads",
            "1",
            "-pix_fmt",
            if shape.preview { "bgra" } else { "rgba" },
            "-s",
            &format!("{}x{}", shape.width, shape.height),
            "-framerate",
            &fps.to_string(),
            "-i",
            "pipe:0",
        ]);
        let filter = if self == Self::Vaapi {
            "scale=out_range=full:out_color_matrix=bt709,format=nv12,hwupload"
        } else {
            "scale=out_range=full:out_color_matrix=bt709"
        };
        cmd.args([
            "-vf",
            filter,
            "-color_range",
            "pc",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "iec61966-2-1",
        ]);
        match self {
            Self::Nvidia444 | Self::Nvidia => {
                cmd.args([
                    "-c:v",
                    "h264_nvenc",
                    "-preset",
                    "p1",
                    "-tune",
                    "ull",
                    "-rc-lookahead",
                    "0",
                    "-zerolatency",
                    "1",
                    "-delay",
                    "0",
                    "-rc",
                    "vbr",
                    "-cq",
                    "13",
                    "-pix_fmt",
                    if self == Self::Nvidia444 {
                        "yuv444p"
                    } else {
                        "nv12"
                    },
                ]);
            }
            Self::Vaapi => {
                cmd.args(["-c:v", "h264_vaapi", "-async_depth", "1"]);
            }
            Self::Cpu => {
                cmd.args([
                    "-c:v",
                    "libx264",
                    "-preset",
                    "ultrafast",
                    "-tune",
                    "zerolatency",
                    "-threads",
                    "8",
                    "-pix_fmt",
                    "yuv444p",
                    "-crf",
                    "12",
                ]);
            }
        }
        let group = if intra { 1 } else { fps / 2 };
        cmd.args([
            "-bf",
            "0",
            "-g",
            &group.to_string(),
            "-b:v",
            &rate.to_string(),
            "-maxrate",
            &rate.to_string(),
            "-bufsize",
            &(rate / fps * 3).to_string(),
            "-flush_packets",
            "1",
            "-stats_mux_pre",
            "pipe:2",
            "-stats_mux_pre_fmt",
            "{size} {key}",
            "-f",
            "image2pipe",
            "pipe:1",
        ]);
        let (pipe, stats) = Pipe::open(cmd, true)?;
        Some(Encoder {
            pipe,
            stats: BufReader::new(stats?),
            #[cfg(test)]
            writer: self,
            rate,
        })
    }
}

pub struct Encoder {
    pipe: Pipe,
    stats: BufReader<ChildStderr>,
    #[cfg(test)]
    pub writer: Writer,
    pub rate: u32,
}

pub type Sample = (Vec<u8>, bool);

impl Encoder {
    pub fn start(shape: Shape, rate: u32, pixels: &[u8], intra: bool) -> Option<(Self, Sample)> {
        let writers = [
            Writer::Nvidia444,
            Writer::Nvidia,
            Writer::Vaapi,
            Writer::Cpu,
        ];
        for writer in writers {
            if let Some(mut encoder) = writer.open(shape, rate, intra)
                && let Some(sample) = encoder.write(pixels)
                && sample.1
            {
                return Some((encoder, sample));
            }
        }
        None
    }

    pub fn write(&mut self, pixels: &[u8]) -> Option<Sample> {
        self.pipe.send(pixels)?;
        let mut line = String::new();
        self.stats.read_line(&mut line).ok()?;
        let (length, key) = line.trim().split_once(' ')?;
        let length = length.parse::<usize>().ok()?;
        if length == 0 || length > (pixels.len() * 2).max(65536) {
            return None;
        }
        let mut bytes = vec![0; length];
        self.pipe.output.read_exact(&mut bytes).ok()?;
        Some((bytes, key == "K"))
    }
}

pub struct Decoder {
    pipe: Pipe,
    #[cfg(test)]
    pub card: bool,
}

impl Decoder {
    pub fn start(shape: Shape, sample: &[u8], pixels: &mut [u8]) -> Option<Self> {
        for card in [true, false] {
            let mut cmd = gemma::helper("gemma-film");
            cmd.args([
                "video",
                &shape.width.to_string(),
                &shape.height.to_string(),
                if card { "card" } else { "cpu" },
            ]);
            if let Some((pipe, _)) = Pipe::open(cmd, false) {
                let mut decoder = Self {
                    pipe,
                    #[cfg(test)]
                    card,
                };
                if decoder.read(sample, pixels).is_some() {
                    return Some(decoder);
                }
            }
        }
        None
    }

    pub fn read(&mut self, sample: &[u8], pixels: &mut [u8]) -> Option<()> {
        self.pipe.send(&(sample.len() as u32).to_le_bytes())?;
        self.pipe.send(sample)?;
        self.pipe.output.read_exact(pixels).ok()
    }
}
