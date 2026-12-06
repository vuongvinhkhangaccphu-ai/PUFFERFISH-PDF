/**
 * Renders Vietnamese watermark text onto a high-DPI transparent PNG so PDFBox
 * never drops Vietnamese diacritics or falls back to broken Latin-1 glyphs.
 */
export interface VietnameseWatermarkOptions {
  text: string;
  color: string;
  fontSize?: number;
}

export async function renderVietnameseWatermarkPng({
  text,
  color,
  fontSize = 44,
}: VietnameseWatermarkOptions): Promise<File> {
  const safeText = text.trim() || "BẢN NHÁP";
  const scale = 2;
  const font = `700 ${fontSize * scale}px "Segoe UI", "Inter", Arial, sans-serif`;

  const measureCanvas = document.createElement("canvas");
  const measureCtx = measureCanvas.getContext("2d");
  if (!measureCtx) {
    throw new Error("Không thể khởi tạo Canvas để tạo dấu mờ tiếng Việt.");
  }
  measureCtx.font = font;
  const metrics = measureCtx.measureText(safeText);

  const paddingX = 28 * scale;
  const paddingY = 20 * scale;
  const width = Math.max(240, Math.ceil(metrics.width + paddingX * 2));
  const height = Math.max(90, Math.ceil(fontSize * scale * 1.45 + paddingY * 2));

  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    throw new Error("Không thể vẽ dấu mờ tiếng Việt.");
  }

  ctx.clearRect(0, 0, width, height);
  ctx.font = font;
  ctx.fillStyle = color;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(safeText, width / 2, height / 2);

  const blob = await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((result) => {
      if (result) resolve(result);
      else reject(new Error("Không thể xuất ảnh PNG dấu mờ."));
    }, "image/png");
  });

  return new File([blob], "pufferfish-watermark.png", { type: "image/png" });
}
