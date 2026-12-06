import apiClient from "@editor/services/apiClient";
import { renderVietnameseWatermarkPng } from "@editor/pufferfish/vietnameseCanvasWatermark";

function stripPdfExt(name: string): string {
  return name.replace(/\.pdf$/i, "");
}

async function postPdfBlob(
  endpoint: string,
  formData: FormData,
  outputFileName: string,
): Promise<File> {
  const response = await apiClient.post(endpoint, formData, {
    responseType: "blob",
  });
  const blob: Blob =
    response.data instanceof Blob
      ? response.data
      : new Blob([response.data], { type: "application/pdf" });
  return new File([blob], outputFileName, { type: "application/pdf" });
}

export async function mergePdfs(
  files: File[],
  outputName = "pufferfish-gop.pdf",
): Promise<File> {
  const formData = new FormData();
  for (const file of files) {
    formData.append("fileInput", file);
  }
  formData.append("sortType", "orderProvided");
  formData.append("removeCertSign", "false");
  formData.append("generateToc", "false");
  formData.append(
    "clientFileIds",
    JSON.stringify(files.map((f, i) => `${i}-${f.name}`)),
  );
  return postPdfBlob("/api/v1/general/merge-pdfs", formData, outputName);
}

export async function compressPdf(
  file: File,
  options: {
    optimizeLevel: number;
    grayscale?: boolean;
    linearize?: boolean;
    suffix?: string;
  },
): Promise<File> {
  const formData = new FormData();
  formData.append("fileInput", file);
  formData.append("optimizeLevel", String(options.optimizeLevel));
  formData.append("grayscale", String(options.grayscale ?? false));
  formData.append("lineArt", "false");
  formData.append("linearize", String(options.linearize ?? true));
  const suffix = options.suffix ?? "_nen";
  return postPdfBlob(
    "/api/v1/misc/compress-pdf",
    formData,
    `${stripPdfExt(file.name)}${suffix}.pdf`,
  );
}

export async function applyVietnameseWatermark(
  file: File,
  options: {
    text: string;
    color: string;
    opacity: number;
    rotation: number;
    widthSpacer?: number;
    heightSpacer?: number;
    fontSize?: number;
    suffix?: string;
  },
): Promise<File> {
  const watermarkPng = await renderVietnameseWatermarkPng({
    text: options.text,
    color: options.color,
    fontSize: options.fontSize ?? 42,
  });

  const formData = new FormData();
  formData.append("fileInput", file);
  formData.append("watermarkType", "image");
  formData.append("watermarkImage", watermarkPng);
  formData.append("fontSize", "30");
  formData.append("rotation", String(options.rotation));
  formData.append("opacity", String(Math.min(1, Math.max(0.05, options.opacity))));
  formData.append("widthSpacer", String(options.widthSpacer ?? 90));
  formData.append("heightSpacer", String(options.heightSpacer ?? 90));
  formData.append("alphabet", "");
  formData.append("customColor", "");
  formData.append("convertPDFToImage", "false");

  const suffix = options.suffix ?? "_watermark";
  return postPdfBlob(
    "/api/v1/security/add-watermark",
    formData,
    `${stripPdfExt(file.name)}${suffix}.pdf`,
  );
}

export async function addVietnamesePageNumbers(
  file: File,
  options: {
    customText: string;
    position: number;
    fontSize: number;
    customMargin?: string;
    startingNumber?: number;
    suffix?: string;
  },
): Promise<File> {
  const formData = new FormData();
  formData.append("fileInput", file);
  formData.append("customMargin", options.customMargin ?? "medium");
  formData.append("position", String(options.position));
  formData.append("fontSize", String(options.fontSize));
  formData.append("fontType", "helvetica");
  formData.append("startingNumber", String(options.startingNumber ?? 1));
  formData.append("pagesToNumber", "all");
  formData.append("customText", options.customText);
  formData.append("zeroPad", "0");

  const suffix = options.suffix ?? "_sotrang";
  return postPdfBlob(
    "/api/v1/misc/add-page-numbers",
    formData,
    `${stripPdfExt(file.name)}${suffix}.pdf`,
  );
}

export async function imagesToPdf(
  files: File[],
  outputName = "pufferfish-anh-sang-pdf.pdf",
): Promise<File> {
  const formData = new FormData();
  for (const file of files) {
    formData.append("fileInput", file);
  }
  formData.append("fitOption", "fitDocumentToImage");
  formData.append("colorType", "color");
  formData.append("autoRotate", "true");
  return postPdfBlob("/api/v1/convert/img/pdf", formData, outputName);
}
