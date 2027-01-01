use super::LARGEST;
use base64::{Engine as _, prelude::BASE64_STANDARD};
use futures::{
    StreamExt as _,
    stream::{self, BoxStream},
};
use ring::digest;
use smol::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpStream,
};

pub type Request = http::Request<()>;

pub async fn request(stream: &mut TcpStream) -> Option<Request> {
    let mut data = [0; 16384];
    let mut used = 0;
    while !data[..used].ends_with(b"\r\n\r\n") {
        let count = stream.read(&mut data[used..]).await.ok()?;
        if count == 0 {
            return None;
        }
        used += count;
    }
    let mut lines = std::str::from_utf8(&data[..used - 4]).ok()?.split("\r\n");
    let path = lines
        .next()?
        .strip_prefix("GET ")?
        .strip_suffix(" HTTP/1.1")?;
    if !path.starts_with('/') {
        return None;
    }
    let mut request = Request::get(path);
    for line in lines {
        let (name, value) = line.split_once(':')?;
        request = request.header(name, value.trim_matches([' ', '\t']));
    }
    request.body(()).ok()
}

pub enum Message {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Pong,
    Close,
}

pub struct Socket {
    stream: TcpStream,
    incoming: BoxStream<'static, Message>,
}

impl Socket {
    pub async fn upgrade(mut stream: TcpStream, request: &Request) -> Option<Self> {
        let headers = request.headers();
        let has = |name: &str, expected: &str| {
            headers
                .get_all(name)
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|value| value.split(','))
                .any(|value| value.trim().eq_ignore_ascii_case(expected))
        };
        if !has("upgrade", "websocket")
            || !has("connection", "upgrade")
            || headers.get("sec-websocket-version")? != "13"
        {
            return None;
        }
        let key = headers.get("sec-websocket-key")?.to_str().ok()?;
        if BASE64_STANDARD.decode(key).ok()?.len() != 16 {
            return None;
        }
        let challenge = format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
        let proof = BASE64_STANDARD.encode(digest::digest(
            &digest::SHA1_FOR_LEGACY_USE_ONLY,
            challenge.as_bytes(),
        ));
        let response = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {proof}\r\n\r\n"
        );
        stream.write_all(response.as_bytes()).await.ok()?;
        let input = Input {
            stream: stream.clone(),
            kind: 0,
            pending: Vec::new(),
        };
        let incoming = stream::unfold(input, |mut input| async move {
            Some((input.read().await?, input))
        })
        .boxed();
        Some(Self { stream, incoming })
    }

    pub async fn next(&mut self) -> Option<Message> {
        self.incoming.next().await
    }

    pub async fn text(&mut self, text: &str) -> Option<()> {
        self.send(1, text.as_bytes()).await
    }

    pub async fn send(&mut self, kind: u8, bytes: &[u8]) -> Option<()> {
        let mut head = vec![0x80 | kind];
        match bytes.len() {
            len @ 0..=125 => head.push(len as u8),
            len @ 126..=65535 => {
                head.push(126);
                head.extend((len as u16).to_be_bytes());
            }
            len => {
                head.push(127);
                head.extend((len as u64).to_be_bytes());
            }
        }
        self.stream.write_all(&head).await.ok()?;
        self.stream.write_all(bytes).await.ok()
    }
}

struct Input {
    stream: TcpStream,
    kind: u8,
    pending: Vec<u8>,
}

impl Input {
    async fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut bytes = [0; N];
        self.stream.read_exact(&mut bytes).await.ok()?;
        Some(bytes)
    }

    async fn read(&mut self) -> Option<Message> {
        loop {
            let [tag, size] = self.take().await?;
            let last = tag & 128 != 0;
            let kind = tag & 15;
            if tag & 112 != 0 || size & 128 == 0 {
                return None;
            }
            let length = match size & 127 {
                126 => u16::from_be_bytes(self.take().await?) as usize,
                127 => usize::try_from(u64::from_be_bytes(self.take().await?)).ok()?,
                n => n as usize,
            };
            if kind >= 8 {
                if !last || length > 125 {
                    return None;
                }
            } else {
                match (self.kind, kind) {
                    (0, 1 | 2) => self.kind = kind,
                    (1 | 2, 0) => {}
                    _ => return None,
                }
                let limit = if self.kind == 1 {
                    1 << 20
                } else {
                    LARGEST + (1 << 20)
                };
                if length > limit - self.pending.len() {
                    return None;
                }
            }
            let mask = self.take::<4>().await?;
            let mut control = Vec::new();
            let bytes = if kind >= 8 {
                &mut control
            } else {
                &mut self.pending
            };
            let at = bytes.len();
            bytes.resize(at + length, 0);
            self.stream.read_exact(&mut bytes[at..]).await.ok()?;
            for (i, b) in bytes[at..].iter_mut().enumerate() {
                *b ^= mask[i % 4];
            }
            match kind {
                8 => return Some(Message::Close),
                9 => return Some(Message::Ping(control)),
                10 => return Some(Message::Pong),
                0..=2 if !last => continue,
                0..=2 => {
                    let bytes = std::mem::take(&mut self.pending);
                    return Some(if std::mem::take(&mut self.kind) == 1 {
                        Message::Text(String::from_utf8(bytes).ok()?)
                    } else {
                        Message::Binary(bytes)
                    });
                }
                _ => return None,
            }
        }
    }
}
