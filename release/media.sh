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
  --disable-examples --disable-tools --disable-docs --disable-unit-tests --disable-vp8-encoder && make -j"$jobs" install)

(cd x264-* && ./configure "${x264[@]}" --prefix="$work" --enable-static --enable-pic --disable-cli --disable-opencl && make -j"$jobs" install)

host_flags=() cmake_flags=()
if [[ $system == windows ]]; then
  host_flags=("--host=$host")
  cmake_flags=(-DCMAKE_SYSTEM_NAME=Windows -DCMAKE_SYSTEM_PROCESSOR=x86_64 "-DCMAKE_C_COMPILER=${tool}gcc" "-DCMAKE_CXX_COMPILER=${tool}g++" "-DCMAKE_RC_COMPILER=${tool}windres")
fi
if [[ $system != linux ]]; then
  sed 's/snappy_compress -lsnappy -lstdc++/snappy_compress -lsnappy -lc++/' ffmpeg-*/configure > configure.new
  cat configure.new > "$(echo ffmpeg-*/configure)"
fi
if [[ $system == macos ]]; then
  sed 's/-force_cpusubtype_ALL//' libvorbis-*/configure > configure.new
  cat configure.new > "$(echo libvorbis-*/configure)"
fi

library() {
  local source=$1
  shift
  (cd "$source" && ./configure "${host_flags[@]}" --prefix="$work" --disable-shared --enable-static "$@" && make -j"$jobs" install)
}

compile() {
  local source=$1
  shift
  cmake -G Ninja -S "$source" -B "$source/build" "${cmake_flags[@]}" -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
    -DCMAKE_INSTALL_PREFIX="$work" -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF "$@"
  ninja -C "$source/build" -j"$jobs" install
}

library lame-* --disable-frontend --disable-decoder --disable-gtktest --disable-asm
library opus-* --disable-extra-programs --disable-doc
library libogg-*
library libvorbis-* --disable-examples --disable-docs --with-ogg="$work"
library libtheora-* --disable-examples --disable-doc --disable-spec --with-ogg="$work"
library libwebp-* --enable-libwebpmux --disable-gl --disable-sdl --disable-png --disable-jpeg --disable-tiff --disable-gif --disable-wic
compile snappy-* -DSNAPPY_BUILD_TESTS=OFF -DSNAPPY_BUILD_BENCHMARKS=OFF
check=$(echo libaom-*/build/cmake/aom_optimization.cmake)
sed '/MATCHES "-Ox"/,/endif()/d' "$check" > check.new
mv check.new "$check"
compile libaom-* -DENABLE_TESTS=OFF -DENABLE_DOCS=OFF -DENABLE_EXAMPLES=OFF -DENABLE_TOOLS=OFF -DCONFIG_AV1_DECODER=0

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
  --enable-demuxer=apng,gif,webp_anim,asf,ac3,eac3,amr,amrnb,amrwb,ape,wv,tta,w64,au,dsf,iff,mpegps,mpegts,mxf,flv,dv,ogg,wav,aiff,caf,mp3,flac,aac \
  --enable-parser=amr,aac_latm,aac,ac3,mpegaudio,flac,opus,vorbis,dca \
  --enable-decoder=wmav1,wmav2,wmapro,wmalossless,ac3,eac3,amrnb,amrwb,ape,wavpack,tta,dsd_lsbf,dsd_msbf,dsd_lsbf_planar,dsd_msbf_planar,dst \
  --enable-decoder=pcm_s8,pcm_u8,aac_latm,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32be,pcm_mulaw,pcm_alaw,pcm_dvd,pcm_bluray \
  --enable-decoder=aac,alac,mp2,mp3,flac,vorbis,opus,hap,gif,apng,webp,wmv2,flv,theora --enable-muxer=wav \
  --enable-libmp3lame --enable-libopus --enable-libvorbis --enable-libtheora --enable-libvpx --enable-libwebp --enable-libaom --enable-libsnappy \
  --enable-encoder=libx264,libaom_av1,libvpx_vp9,prores_ks,hap,dvvideo,jpeg2000,dpx,png,gif,apng,libwebp,libwebp_anim,mpeg2video,mpeg4,flv,wmv2,libtheora \
  --enable-encoder=aac,alac,libmp3lame,libopus,libvorbis,mp2,ac3,flac,wmav2,wavpack,tta,pcm_s16le,pcm_s24le,pcm_s24be,pcm_f32le \
  --enable-muxer=mp4,mov,ipod,webm,matroska,avi,dv,mpeg2vob,mpegts,mxf,asf,flv,ogv,tgp,gif,apng,webp,avif,image2pipe \
  --enable-muxer=adts,mp3,flac,ogg,opus,aiff,caf,ac3,wv,tta,w64,au --enable-bsf=h264_mp4toannexb,extract_extradata \
  --enable-filter=palettegen,paletteuse,split,alphaextract,scale,crop,format,setparams,hwupload,null,fps,aformat,anull,aresample,apad,rotate,transpose,hflip,vflip "${writes[@]}")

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
