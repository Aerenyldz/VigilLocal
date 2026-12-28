// RAM-only dual 128-bit dHash calculator (9x8 horizontal + 8x9 vertical luminance gradients).
// Bit-exact with tools/build_visual_hashes.py ("dhash-dual-128-v1").
// Zero disk writes, zero network calls; bitmaps and RGBA buffers are closed/zeroed immediately.

const STDDEV_MIN = 8.0;

function luminance(r: number, g: number, b: number): number {
  return 0.299 * r + 0.587 * g + 0.114 * b;
}

function bitsToHex(bits: number[]): string {
  let hex = "";
  for (let i = 0; i < bits.length; i += 8) {
    let byte = 0;
    for (let j = 0; j < 8; j++) {
      byte = (byte << 1) | (bits[i + j] ? 1 : 0);
    }
    hex += byte.toString(16).padStart(2, "0");
  }
  return hex;
}

/**
 * Pure function testable in Node:
 * - rgba9x8: length 9*8*4 (72 pixels)
 * - rgba8x9: length 8*9*4 (72 pixels)
 * Returns 32 lowercase hex chars, or null if low-variance (blank/loading page).
 */
export function computeDualDHashFromRgba(
  rgba9x8: Uint8ClampedArray,
  rgba8x9: Uint8ClampedArray,
): string | null {
  if (rgba9x8.length !== 9 * 8 * 4 || rgba8x9.length !== 8 * 9 * 4) return null;

  const hLum: number[] = new Array(72);
  let sum = 0;
  for (let i = 0; i < 72; i++) {
    const o = i * 4;
    const l = luminance(rgba9x8[o], rgba9x8[o + 1], rgba9x8[o + 2]);
    hLum[i] = l;
    sum += l;
  }
  const mean = sum / 72;
  let sq = 0;
  for (let i = 0; i < 72; i++) {
    const d = hLum[i] - mean;
    sq += d * d;
  }
  if (Math.sqrt(sq / 72) < STDDEV_MIN) return null;

  const hBits: number[] = [];
  for (let y = 0; y < 8; y++) {
    for (let x = 0; x < 8; x++) {
      hBits.push(hLum[y * 9 + x] > hLum[y * 9 + x + 1] ? 1 : 0);
    }
  }

  const vLum: number[] = new Array(72);
  for (let i = 0; i < 72; i++) {
    const o = i * 4;
    vLum[i] = luminance(rgba8x9[o], rgba8x9[o + 1], rgba8x9[o + 2]);
  }
  const vBits: number[] = [];
  for (let y = 0; y < 8; y++) {
    for (let x = 0; x < 8; x++) {
      vBits.push(vLum[y * 8 + x] > vLum[(y + 1) * 8 + x] ? 1 : 0);
    }
  }

  return bitsToHex(hBits) + bitsToHex(vBits);
}

/** Captures active tab in RAM, computes 128-bit dual dHash, zeroes pixels and closes bitmap immediately. */
export async function hashVisibleTab(windowId: number): Promise<string | null> {
  if (
    typeof chrome === "undefined" ||
    typeof chrome.tabs?.captureVisibleTab !== "function" ||
    typeof OffscreenCanvas === "undefined" ||
    typeof createImageBitmap !== "function"
  ) {
    return null;
  }

  let dataUrl = "";
  let bitmap: ImageBitmap | null = null;
  let hData: Uint8ClampedArray | null = null;
  let vData: Uint8ClampedArray | null = null;

  try {
    dataUrl = await chrome.tabs.captureVisibleTab(windowId, { format: "jpeg", quality: 60 });
    if (!dataUrl) return null;
    const blob = await (await fetch(dataUrl)).blob();
    dataUrl = "";
    bitmap = await createImageBitmap(blob);

    const hCanvas = new OffscreenCanvas(9, 8);
    const hCtx = hCanvas.getContext("2d", { willReadFrequently: true });
    const vCanvas = new OffscreenCanvas(8, 9);
    const vCtx = vCanvas.getContext("2d", { willReadFrequently: true });
    if (!hCtx || !vCtx) return null;

    hCtx.imageSmoothingEnabled = true;
    hCtx.imageSmoothingQuality = "medium";
    hCtx.drawImage(bitmap, 0, 0, 9, 8);
    hData = hCtx.getImageData(0, 0, 9, 8).data;

    vCtx.imageSmoothingEnabled = true;
    vCtx.imageSmoothingQuality = "medium";
    vCtx.drawImage(bitmap, 0, 0, 8, 9);
    vData = vCtx.getImageData(0, 0, 8, 9).data;

    return computeDualDHashFromRgba(hData, vData);
  } catch {
    return null;
  } finally {
    dataUrl = "";
    if (hData) hData.fill(0);
    if (vData) vData.fill(0);
    try { bitmap?.close(); } catch { /* ignore */ }
  }
}
