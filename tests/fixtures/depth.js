export const see = async ({ width, height, data }) => Float32Array.from({ length: width * height }, (_, i) => 3 + data[4 * i] / 50);
