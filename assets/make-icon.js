// Renders assets/icon.svg into assets/icon.png (256 px) and assets/icon.ico
// (eight sizes, each a PNG). Run from the repository's root: node assets/make-icon.js
const fs = require('fs');
const { chromium } = require('playwright');

const SIZES = [16, 20, 24, 32, 40, 48, 64, 256];

(async () => {
  const svg = fs.readFileSync('assets/icon.svg', 'utf8');
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const pngs = [];
  for (const size of SIZES) {
    await page.setViewportSize({ width: size, height: size });
    await page.setContent(
      `<style>html,body{margin:0;background:transparent}svg{display:block;width:${size}px;height:${size}px}</style>${svg}`
    );
    pngs.push(await page.screenshot({ omitBackground: true, type: 'png' }));
  }
  await browser.close();

  fs.writeFileSync('assets/icon.png', pngs[pngs.length - 1]);

  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(SIZES.length, 4);
  const entries = Buffer.alloc(16 * SIZES.length);
  let offset = 6 + entries.length;
  SIZES.forEach((size, i) => {
    const e = i * 16;
    entries[e] = size === 256 ? 0 : size;
    entries[e + 1] = size === 256 ? 0 : size;
    entries[e + 2] = 0;
    entries[e + 3] = 0;
    entries.writeUInt16LE(1, e + 4);
    entries.writeUInt16LE(32, e + 6);
    entries.writeUInt32LE(pngs[i].length, e + 8);
    entries.writeUInt32LE(offset, e + 12);
    offset += pngs[i].length;
  });
  fs.writeFileSync('assets/icon.ico', Buffer.concat([header, entries, ...pngs]));
})();
