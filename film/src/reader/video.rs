use super::*;
use std::{
    ffi::OsString,
    io::{Read as _, Write as _, stdin, stdout},
};

pub fn play(mut words: impl Iterator<Item = OsString>) -> Option<()> {
    let width: i32 = words.next()?.to_str()?.parse().ok()?;
    let height: i32 = words.next()?.to_str()?.parse().ok()?;
    if !(16..=8192).contains(&width) || !(16..=8192).contains(&height) {
        return None;
    }
    let mut input = stdin().lock();
    let mut output = stdout().lock();
    let hardware = words.next()?.to_str()? == "card";
    unsafe {
        av_log_set_level(AV_LOG_QUIET);
        let h264 = avcodec_find_decoder(AVCodecID::AV_CODEC_ID_H264);
        if h264.is_null() {
            return None;
        }
        let codec = Codec(avcodec_alloc_context3(h264));
        let context = codec.0.as_mut()?;
        context.max_pixels = i64::from((width + 63) * (height + 63));
        context.thread_count = 8;
        context.thread_type = FF_THREAD_SLICE;
        context.flags |= AV_CODEC_FLAG_LOW_DELAY as i32;
        if hardware {
            context.hw_device_ctx = device(h264)?;
            context.get_format = Some(choose);
            context.thread_count = 1;
        }
        let codec = codec.open()?;
        let (packet, frame, plain, rgba) =
            (Packet::new(), Frame::new(), Frame::new(), Frame::new());
        struct Scale(*mut SwsContext);
        impl Drop for Scale {
            fn drop(&mut self) {
                unsafe { sws_free_context(&mut self.0) }
            }
        }
        let scaler = Scale(sws_alloc_context());
        if scaler.0.is_null() {
            return None;
        }
        av_opt_set_int(scaler.0.cast(), c"threads".as_ptr(), 4, 0);
        loop {
            let mut size = [0; 4];
            input.read_exact(&mut size).ok()?;
            let size = i32::from_le_bytes(size);
            av_packet_unref(packet.0);
            if !(1..=128 << 20).contains(&size) || av_new_packet(packet.0, size) < 0 {
                return None;
            }
            let data = slice::from_raw_parts_mut((*packet.0).data, size as usize);
            input.read_exact(data).ok()?;
            if codec.send(Some(&packet)) < 0
                || codec.receive(&frame) < 0
                || ((*frame.0).width, (*frame.0).height) != (width, height)
            {
                return None;
            }
            let source = if hardware {
                av_frame_unref(plain.0);
                if (*frame.0).hw_frames_ctx.is_null()
                    || av_hwframe_transfer_data(plain.0, frame.0, 0) < 0
                {
                    return None;
                }
                av_frame_copy_props(plain.0, frame.0);
                plain.0
            } else {
                frame.0
            };
            (*rgba.0).format = AVPixelFormat::AV_PIX_FMT_RGBA as i32;
            ((*rgba.0).width, (*rgba.0).height) = (width, height);
            if sws_scale_frame(scaler.0, rgba.0, source) < 0 {
                return None;
            }
            let stride = (*rgba.0).linesize[0];
            let pixels = (*rgba.0).data[0];
            if stride == width * 4 {
                output.write_all(bytes(pixels, stride * height)).ok()?;
            } else {
                for row in 0..height {
                    output
                        .write_all(bytes(pixels.offset((row * stride) as isize), width * 4))
                        .ok()?;
                }
            }
            output.flush().ok()?;
        }
    }
}
