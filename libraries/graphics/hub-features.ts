const { min, max, PI, sin, cos, exp, log, log10 } = Math;

function spectrum(size: number) {
  const real = new Float64Array(size), imag = new Float64Array(size), re = new Float64Array(5), im = new Float64Array(5);
  const c = real.map((_, i) => cos(2 * PI * i / size)), s = real.map((_, i) => -sin(2 * PI * i / size));
  const power = new Float64Array(size / 2 + 1);
  function transform(data: Float64Array, from: number, stride: number, at: number, n: number) {
    if (n === 1) {
      real[at] = data[from];
      imag[at] = 0;
      return;
    }
    const radix = n % 2 ? 5 : 2, width = n / radix;
    for (let j = 0; j < radix; j++) transform(data, from + j * stride, stride * radix, at + j * width, width);
    for (let k = 0; k < width; k++) {
      for (let j = 0; j < radix; j++) {
        re[j] = real[at + k + j * width];
        im[j] = imag[at + k + j * width];
      }
      for (let i = k; i < n; i += width) {
        let x = re[0], y = im[0];
        for (let j = 1; j < radix; j++) {
          const t = i * stride * j % size;
          x += re[j] * c[t] - im[j] * s[t];
          y += re[j] * s[t] + im[j] * c[t];
        }
        real[at + i] = x;
        imag[at + i] = y;
      }
    }
  }
  return (data: Float64Array) => {
    transform(data, 0, 1, 0, size);
    for (let i = 0; i < power.length; i++) power[i] = real[i] ** 2 + imag[i] ** 2;
    return power;
  };
}

function filters(bins: number, size: number, whisper: boolean) {
  const mel = (hz: number) => whisper ? hz < 1000 ? hz * 0.015 : 15 + log(hz / 1000) * 27 / log(6.4) : log(1 + hz / 700);
  const hz = (m: number) => m < 15 ? m / 0.015 : 1000 * exp((m - 15) * log(6.4) / 27);
  const low = mel(whisper ? 0 : 20), step = (mel(8000) - low) / (bins + 1);
  const edge = (i: number) => whisper ? hz(low + i * step) : low + i * step;
  return Array.from({ length: bins }, (_, i) => {
    const a = edge(i), b = edge(i + 1), c = edge(i + 2), weights = [];
    let first = 0;
    for (let j = 0; j < size / 2; j++) {
      const f = j * 16000 / size, x = whisper ? f : mel(f);
      if (x <= a || x >= c) continue;
      if (!weights.length) first = j;
      weights.push(min((x - a) / (b - a), (c - x) / (c - b)) * (whisper ? 2 / (c - a) : 1));
    }
    return { first, weights };
  });
}

export interface Settings {
  readonly sampling_rate: number; readonly do_normalize?: boolean; readonly feature_size?: number;
  readonly n_fft?: number; readonly hop_length?: number; readonly nb_max_frames?: number;
  readonly num_mel_bins?: number; readonly max_length?: number; readonly mean?: number; readonly std?: number;
}

export function features(settings: Settings, whisper: boolean) {
  const size = whisper ? 400 : 512, bins = (whisper ? settings.feature_size : settings.num_mel_bins) ?? 0;
  const frames = (whisper ? settings.nb_max_frames : settings.max_length) ?? 0;
  if (!Number.isInteger(bins) || bins < 1 || bins > 256 || !Number.isInteger(frames) || frames < 1 || frames > 6000 ||
      whisper && (settings.n_fft !== size || settings.hop_length !== 160)) throw "Gemma can’t use these frequency settings.";
  const window = Float64Array.from({ length: 400 }, (_, i) => 0.5 - 0.5 * cos(2 * PI * i / (whisper ? 400 : 399)));
  const filter = filters(bins, size, whisper), fft = spectrum(size), frame = new Float64Array(size);
  const shape = whisper ? [1, bins, frames] : [1, frames, bins];
  return (samples: Float32Array) => {
    const values = new Float32Array(bins * frames);
    if (whisper) values.fill(-10);
    let peak = -10;
    for (let i = 0; i < frames; i++) {
      const from = 160 * i - (whisper ? 200 : 0);
      if (whisper ? from >= samples.length : from + 400 > samples.length) break;
      if (whisper) {
        for (let j = 0; j < 400; j++) frame[j] = (samples[Math.abs(from + j)] ?? 0) * window[j];
      } else {
        let mean = 0;
        for (let j = 0; j < 400; j++) mean += samples[from + j] / 400;
        let previous = samples[from] - mean;
        for (let j = 0; j < 400; j++) {
          const value = samples[from + j] - mean;
          frame[j] = (value - 0.97 * previous) * window[j];
          previous = value;
        }
      }
      const power = fft(frame);
      for (let j = 0; j < bins; j++) {
        const { first, weights } = filter[j];
        let sum = 0;
        for (let k = 0; k < weights.length; k++) sum += power[first + k] * weights[k];
        if (whisper) {
          const value = log10(max(1e-10, sum));
          values[j * frames + i] = value;
          peak = max(peak, value);
        } else values[i * bins + j] = log(max(1.192092955078125e-7, sum));
      }
    }
    if (whisper) {
      for (let i = 0; i < values.length; i++) values[i] = (max(peak - 8, values[i]) + 4) / 4;
    } else if (settings.do_normalize) {
      const { mean = 0, std = 1 } = settings;
      for (let i = 0; i < values.length; i++) values[i] = (values[i] - mean) / (2 * std);
    }
    return { values, shape };
  };
}
