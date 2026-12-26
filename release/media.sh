#!/usr/bin/env bash
set -eo pipefail
rm -rf "$2" "$3"
mkdir -p "$2/lib/pkgconfig" "$2/include" "$3/lib"
here=$(realpath "$(dirname "$0")") sources=$(realpath "$1") work=$(realpath "$2") out=$(realpath "$3") system=$4
export PKG_CONFIG_PATH="$work/lib/pkgconfig"
cd "$work"
for source in "$sources"/*; do tar xf "$source"; done
jobs=$(nproc 2>/dev/null || sysctl -n hw.ncpu)
nvidia=(--enable-ffnvcodec --enable-cuvid --enable-nvdec) nvenc=(--enable-ffnvcodec --enable-nvenc --enable-encoder=h264_nvenc)

if [[ $system == windows ]]; then
  host=x86_64-w64-mingw32
  tool=$host- vpx=(--target=x86_64-win64-gcc --as=nasm)
  reads=("${nvidia[@]}" --enable-d3d11va --enable-dxva2) writes=("${nvenc[@]}")
  cross=(--enable-cross-compile --target-os=mingw32 --arch=x86_64 "--cross-prefix=$tool" --pkg-config=pkg-config)
  printf "[binaries]\nc = '${tool}gcc'\nar = '${tool}ar'\nstrip = '${tool}strip'\nwindres = '${tool}windres'\n[host_machine]\nsystem = 'windows'\ncpu_family = 'x86_64'\ncpu = 'x86_64'\nendian = 'little'\n" > cross.ini
  dav1d=(--cross-file cross.ini) x264=("--host=$host" "--cross-prefix=$tool") loose="-static -Wl,--no-insert-timestamp"
elif [[ $system == macos ]]; then
  tool= vpx=(--target=arm64-darwin22-gcc) dav1d=() x264=() loose= cross=()
  reads=(--enable-videotoolbox --install-name-dir=@rpath) writes=()
else
  tool= vpx=(--target=x86_64-linux-gcc --as=nasm) dav1d=() x264=() loose= cross=()
  reads=("${nvidia[@]}" --enable-vaapi) writes=("${nvenc[@]}" --enable-vaapi --enable-encoder=h264_vaapi)
  export PKG_CONFIG_PATH="$PKG_CONFIG_PATH:$work/lib/x86_64-linux-gnu/pkgconfig"
  gcc -O2 -fPIC -c "$here/va.c" -o va.o
  ar rcs lib/libva.a va.o
  for name in libva libva-drm; do
    printf 'Name: %s\nDescription: %s\nVersion: %s\nLibs: -L%s/lib -lva -ldl\n' \
      "$name" "$name" "$(pkg-config --modversion "$name")" "$work" > "$name.pc"
  done
  mv libva.pc libva-drm.pc lib/pkgconfig
fi

(cd zlib-* && rm gz*.c && "${tool}gcc" -O2 -fPIC -c ./*.c && "${tool}ar" rcs "$work/lib/libz.a" ./*.o && cp zlib.h zconf.h "$work/include")
make -C nv-codec-headers-* PREFIX="$work" install

meson setup dav1d dav1d-* "${dav1d[@]}" --prefix="$work" --libdir=lib --buildtype=release --default-library=static \
  -Denable_tools=false -Denable_tests=false
ninja -C dav1d install

mkdir vpx
(cd vpx && CROSS=$tool ../libvpx-*/configure "${vpx[@]}" --prefix="$work" --enable-pic --enable-vp9-highbitdepth \
  --disable-examples --disable-tools --disable-docs --disable-unit-tests --disable-vp8-encoder --disable-vp9-encoder && make -j"$jobs" install)

(cd x264-* && ./configure "${x264[@]}" --prefix="$work" --enable-static --enable-pic --disable-cli --disable-opencl && make -j"$jobs" install)

common=("${cross[@]}" --pkg-config-flags=--static --extra-cflags="-I$work/include" --extra-ldflags="-L$work/lib $loose"
  --disable-autodetect --disable-doc --disable-network --disable-debug --disable-avdevice)

mkdir read write
(cd read && ../ffmpeg-*/configure --prefix="$work/read" "${common[@]}" --enable-shared --disable-static \
  --disable-programs --disable-avfilter --disable-encoders --disable-muxers \
  --enable-zlib --enable-libdav1d --enable-libvpx "${reads[@]}")
make -C read -j"$jobs" install

(cd write && ../ffmpeg-*/configure "${common[@]}" --enable-gpl --enable-libx264 --disable-everything \
  --disable-ffplay --disable-ffprobe --enable-zlib --enable-libdav1d --enable-protocol=fd,file,pipe \
  --enable-demuxer=rawvideo,pcm_f32le,mov,matroska,avi --enable-parser=av1,h264,hevc,mjpeg,mpeg4video,mpegvideo,vp8,vp9 \
  --enable-decoder=rawvideo,pcm_f32le,h264,hevc,vp8,vp9,libdav1d,mpeg4,mpeg2video,mjpeg,prores,dnxhd,png,qtrle \
  --enable-encoder=libx264,aac,png --enable-muxer=mp4,ipod,image2pipe \
  --enable-filter=scale,crop,format,setparams,hwupload,null,aformat,anull,aresample,rotate,transpose,hflip,vflip "${writes[@]}")

if [[ $system == windows ]]; then
  make -C write -j"$jobs" ffmpeg.exe
  for name in avcodec avformat avutil swresample swscale; do
    for file in "$work/read/bin/$name"-*.dll; do "${tool}strip" -o "$out/lib/${file##*/}" "$file"; done
  done
  "${tool}strip" -o "$out/ffmpeg.exe" write/ffmpeg.exe
  exit
fi

make -C write -j"$jobs" ffmpeg
if [[ $system == macos ]]; then
  for name in avcodec avformat avutil swresample swscale; do
    file=$work/read/lib/lib$name.dylib own=$(otool -D "$file" | tail -n 1)
    strip -x -o "$out/lib/${own##*/}" "$file"
  done
  strip -o "$out/ffmpeg" write/ffmpeg
  exit
fi

for name in avcodec avformat avutil swresample swscale; do
  file=$(readlink -f "$work/read/lib/lib$name.so")
  own=$out/lib/$(objdump -p "$file" | awk '/SONAME/ { print $2 }')
  strip -o "$own" "$file"
  patchelf --set-rpath '$ORIGIN' "$own"
done
strip -o "$out/ffmpeg" write/ffmpeg
