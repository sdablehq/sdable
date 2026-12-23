// The artwork occupies y=64…220 in a square 256-unit canvas. Keep the
// padding for standalone marks, remove it for alignment with a wordmark.
export const mark = { size: 256, top: 64, bottom: 220 };
export const brandColors = { base: "#28B8B4", summit: "#82EAD7", ink: "#082E2E" };
export const brandTypeface = "-apple-system,BlinkMacSystemFont,Helvetica,Arial,sans-serif";

// Small lockups need optical spacing at the actual UI sizes.
export const lockups = {
  workspace: { size: 24, gap: 3, type: "var(--font-size-heading)", tracking: "-.025em", weight: 700 },
  projects: { size: 34, gap: 5, type: "25px", tracking: "-.035em", weight: 640 },
  guide: { size: 40, gap: 5, type: "var(--font-size-display)", tracking: "-.03em", weight: 640 },
  compact: { size: 18, gap: 2, type: "var(--font-size-body)" },
};

// The wide version is shared by the standalone SVGs and the README.
const display = { scale: 0.336, type: 66, tracking: -2.3, weight: 650, baseline: 58, wordX: 90, wordWidth: 194 };
const leftPeak = "M32 220v-28.5L84 130l24.5 28.88V220H32Z";
const rightPeak = "M115.5 156.58 166 64l70 127.5V220H115.5Z";

function peaks(white: boolean) {
  const fill = white ? "#fff" : "url(#sdable-gradient-dark)";
  const gradient = white ? "" : `  <defs>
    <linearGradient id="sdable-gradient-dark" x1="0" y1="${mark.bottom}" x2="0" y2="${mark.top}" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="${brandColors.base}"/>
      <stop offset="1" stop-color="${brandColors.summit}"/>
    </linearGradient>
  </defs>
`;
  return `${gradient}  <path fill="${fill}" d="${leftPeak}"/>
  <path fill="${fill}" d="${rightPeak}"/>`;
}

function svg(width: number, height: number, body: string) {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" role="img" aria-label="Sdable">
${body}
</svg>\n`;
}

export function renderMark() {
  return svg(mark.size, mark.size, peaks(false));
}

export function lockupArtwork(white = false) {
  const { scale, type, tracking, weight, baseline, wordX } = display;
  // Allow a unit of optical overshoot for the curved letters.
  const y = Number((baseline + 1 - mark.bottom * scale).toFixed(3));
  return `<g transform="translate(-7 ${y}) scale(${scale})">
${peaks(white)}
</g>
<text x="${wordX}" y="${baseline}" fill="#fff" font-family="${brandTypeface}" font-size="${type}" font-weight="${weight}" letter-spacing="${tracking}" textLength="${display.wordWidth}" lengthAdjust="spacingAndGlyphs">Sdable</text>`;
}

export function renderLockup(white: boolean) {
  return svg(300, 66, lockupArtwork(white));
}
