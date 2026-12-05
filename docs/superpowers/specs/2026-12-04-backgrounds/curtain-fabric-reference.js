// The fabric part of FondoTelon.dc.html's draw(), unchanged, returning the
// clamped bytes that Uint8ClampedArray would store.
function fabricImage(w, h, open) {
  const d = new Uint8ClampedArray(w * h * 4);
  const keep = 1 - 0.75 * open;
  const e0 = 0.33 * w * keep, eT = 0.165 * w * keep, eB = 0.25 * w * keep;
  const yT = 0.66 * h, top = 0.05 * h, depth = 0.11 * h, swag = w / 5, fold = w / 28;
  const SH = [38, 3, 8], BA = [122, 14, 30], LI = [186, 38, 56], SN = [226, 96, 108];
  const col = [0, 0, 0];
  const clamp = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);
  const smooth = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
  const fabric = (t, light) => {
    const tt = t + 0.18 * Math.sin(t * 0.9 + 1.7) + 0.08 * Math.sin(t * 2.3 + 0.4);
    const s = Math.pow(0.5 - 0.5 * Math.cos(6.2832 * tt), 1.3);
    let r, g, b;
    if (s < 0.55) { const f = s / 0.55; r = SH[0] + (BA[0] - SH[0]) * f; g = SH[1] + (BA[1] - SH[1]) * f; b = SH[2] + (BA[2] - SH[2]) * f; }
    else { const f = (s - 0.55) / 0.45; r = BA[0] + (LI[0] - BA[0]) * f; g = BA[1] + (LI[1] - BA[1]) * f; b = BA[2] + (LI[2] - BA[2]) * f; }
    if (s > 0.9) { const f = (s - 0.9) * 5; r += (SN[0] - r) * f; g += (SN[1] - g) * f; b += (SN[2] - b) * f; }
    col[0] = r * light; col[1] = g * light; col[2] = b * light;
  };
  const edge = (y) => {
    if (y <= yT) { const p = y / yT; return e0 + (eT - e0) * p * p * (3 - 2 * p); }
    return eT + (eB - eT) * Math.pow((y - yT) / (h - yT), 0.7);
  };
  let i = 0;
  for (let y = 0; y < h; y++) {
    const e = edge(y);
    const drapeLight = (0.95 - (0.25 * y) / h) * (1 - 0.3 * Math.exp(-Math.pow((y - yT) / (0.05 * h), 2)));
    const backRow = (0.75 + 0.25 * smooth(0.1 * h, 0.35 * h, y)) * (1 - 0.4 * smooth(0.78 * h, h, y));
    const dy = (y - 0.48 * h) / (0.42 * h);
    for (let x = 0; x < w; x++, i += 4) {
      const k = Math.floor(x / swag);
      const u = x / swag - k;
      const bottom = top + depth * Math.pow(Math.sin(Math.PI * u), 0.8);
      if (y < top) fabric(x / (0.012 * w), 0.8);
      else if (y < bottom) {
        const across = (y - top) / (bottom - top);
        fabric((y / bottom) * 4.5, (0.98 - 0.35 * across) * (0.65 + 0.35 * Math.sqrt(Math.sin(Math.PI * u))));
      } else {
        const dist = Math.min(x, w - 1 - x);
        if (dist < e) {
          const v = dist / e;
          const light = drapeLight * (0.75 + 0.25 * smooth(0, 0.12, v)) * (1 - 0.45 * smooth(0.86, 1, v));
          fabric(v * 7 + (x < w / 2 ? 0 : 0.37), light);
        } else {
          const dx = (x - 0.5 * w) / (0.28 * w);
          const light = (0.42 + 0.55 * Math.exp(-(dx * dx + dy * dy))) * backRow * (0.45 + 0.55 * smooth(0, 0.03 * w, dist - e));
          fabric(x / fold, light);
        }
      }
      const n = ((((x * 73856093) ^ (y * 19349663)) >>> 0) & 255) / 255 - 0.5;
      d[i] = col[0] + n * 5; d[i + 1] = col[1] + n * 3; d[i + 2] = col[2] + n * 3; d[i + 3] = 255;
    }
  }
  return d;
}
const w = 320, h = 180;
// Points: valance band, a swag, left drape, right drape, the stage centre,
// the back curtain beside a drape, the floor, the tieback height.
const points = [[10, 4], [32, 12], [20, 60], [299, 60], [160, 86], [120, 40], [160, 175], [30, 119]];
for (const open of [0, 1]) {
  const d = fabricImage(w, h, open);
  const out = points.map(([x, y]) => { const i = (y * w + x) * 4; return `((${x}, ${y}), [${d[i]}, ${d[i + 1]}, ${d[i + 2]}])`; });
  console.log(`open ${open}: ` + out.join(', '));
}
// Symmetry check of the smooth part: how far apart are mirrored pixels?
const d = fabricImage(w, h, 0);
let maxDiff = 0;
for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
  const a = (y * w + x) * 4, b = (y * w + (w - 1 - x)) * 4;
  maxDiff = Math.max(maxDiff, Math.abs(d[a] - d[b]));
}
console.log('max mirrored red difference', maxDiff);
// Mean brightness of regions, open 0.
const mean = (d, x0, y0, x1, y1) => { let s = 0, n = 0; for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) { const i = (y * w + x) * 4; s += d[i] + d[i + 1] + d[i + 2]; n++; } return (s / n / 3).toFixed(1); };
console.log('mean stage centre', mean(d, 140, 70, 180, 100), 'mean left drape', mean(d, 0, 40, 40, 100), 'mean floor', mean(d, 120, 160, 200, 180));
