#!/usr/bin/env bash
set -euo pipefail
rm -rf "$2" "$3"
mkdir -p "$2/lib/pkgconfig" "$3"
here=$(realpath "$(dirname "$0")") sources=$(realpath "$1") work=$(realpath "$2") out=$(realpath "$3")
export PKG_CONFIG_PATH="$work/lib/pkgconfig:$work/lib/x86_64-linux-gnu/pkgconfig"
cd "$work"
for source in "$sources"/*; do tar xf "$source"; done
jobs=$(nproc)

gcc -O2 -fPIC -c "$here/va.c" -o va.o
ar rcs lib/libva.a va.o
for name in libva libva-drm; do
  printf 'Name: %s\nDescription: %s\nVersion: %s\nLibs: -L%s/lib -lva -ldl\n' \
    "$name" "$name" "$(pkg-config --modversion "$name")" "$work" > "$name.pc"
done
mv libva.pc libva-drm.pc lib/pkgconfig
cp /usr/lib/x86_64-linux-gnu/libz.a lib
make -C nv-codec-headers-* PREFIX="$work" install

meson setup dav1d dav1d-* --prefix="$work" --libdir=lib --buildtype=release --default-library=static \
  -Denable_tools=false -Denable_tests=false
ninja -C dav1d install

mkdir vpx
(cd vpx && ../libvpx-*/configure --prefix="$work" --enable-pic --enable-vp9-highbitdepth --as=nasm \
  --disable-examples --disable-tools --disable-docs --disable-unit-tests --disable-vp8-encoder --disable-vp9-encoder && make -j"$jobs" install)

(cd x264-* && ./configure --prefix="$work" --enable-static --enable-pic --disable-cli --disable-opencl && make -j"$jobs" install)

common=(--pkg-config-flags=--static --extra-cflags="-I$work/include" --extra-ldflags="-L$work/lib"
  --disable-autodetect --disable-doc --disable-network --disable-debug --disable-avdevice)

mkdir read write
(cd read && ../ffmpeg-*/configure --prefix="$work/read" "${common[@]}" --enable-shared --disable-static \
  --disable-programs --disable-avfilter --disable-encoders --disable-muxers \
  --enable-zlib --enable-libdav1d --enable-libvpx --enable-ffnvcodec --enable-cuvid --enable-nvdec --enable-vaapi)
make -C read -j"$jobs" install

(cd write && ../ffmpeg-*/configure "${common[@]}" --enable-gpl --enable-libx264 --disable-everything \
  --disable-ffplay --disable-ffprobe --enable-zlib --enable-libdav1d --enable-ffnvcodec --enable-nvenc --enable-vaapi --enable-protocol=fd,file,pipe \
  --enable-demuxer=rawvideo,pcm_f32le,mov,matroska,avi --enable-parser=av1,h264,hevc,mjpeg,mpeg4video,mpegvideo,vp8,vp9 \
  --enable-decoder=rawvideo,pcm_f32le,h264,hevc,vp8,vp9,libdav1d,mpeg4,mpeg2video,mjpeg,prores,dnxhd,png,qtrle \
  --enable-encoder=libx264,h264_nvenc,h264_vaapi,aac,png --enable-muxer=mp4,ipod,image2pipe \
  --enable-filter=scale,crop,format,setparams,hwupload,null,aformat,anull,aresample,rotate,transpose,hflip,vflip)
make -C write -j"$jobs" ffmpeg

mkdir "$out/lib"
for name in avcodec avformat avutil swresample swscale; do
  file=$(readlink -f "$work/read/lib/lib$name.so")
  [[ -f $file ]] || continue
  own=$out/lib/$(objdump -p "$file" | awk '/SONAME/ { print $2 }')
  strip -o "$own" "$file"
  patchelf --set-rpath '$ORIGIN' "$own"
done
strip -o "$out/ffmpeg" write/ffmpeg
