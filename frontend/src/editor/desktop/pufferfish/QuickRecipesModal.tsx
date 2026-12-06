import React, { useRef, useState } from "react";
import { Icon, type IconName } from "@editor/ui/Icon";
import { useAllFiles } from "@editor/contexts/FileContext";
import { useFileHandler } from "@editor/hooks/useFileHandler";
import {
  addVietnamesePageNumbers,
  applyVietnameseWatermark,
  compressPdf,
  imagesToPdf,
  mergePdfs,
} from "@editor/pufferfish/pufferfishApi";
import { formatBytes, recordActivity } from "@editor/pufferfish/pufferfishStore";

type RecipeId =
  | "merge-and-number"
  | "compress-and-watermark"
  | "images-to-pdf-compress"
  | "fast-compress-vn";

interface RecipeDefinition {
  id: RecipeId;
  title: string;
  desc: string;
  accept: string;
  multiple: boolean;
  icon: IconName;
  stepsLabel: string;
}

const RECIPES: RecipeDefinition[] = [
  {
    id: "merge-and-number",
    title: "Gộp PDF + Đánh số trang VN",
    desc: "Gộp nhiều file PDF theo thứ tự rồi tự động chèn chân trang 'Trang X / Y'.",
    accept: ".pdf",
    multiple: true,
    icon: "merge",
    stepsLabel: "2 bước: Gộp PDF → Đánh số trang",
  },
  {
    id: "compress-and-watermark",
    title: "Nén tối ưu + Đóng dấu bảo mật",
    desc: "Giảm dung lượng tài liệu rồi đóng dấu chéo tiếng Việt sắc nét không lỗi font.",
    accept: ".pdf",
    multiple: false,
    icon: "shield-check",
    stepsLabel: "2 bước: Nén PDF → Watermark Tiếng Việt",
  },
  {
    id: "images-to-pdf-compress",
    title: "Ảnh → PDF chuẩn gọn nhẹ",
    desc: "Chuyển hàng loạt ảnh chụp/scan (PNG, JPG) thành 1 file PDF duy nhất và nén nhẹ.",
    accept: "image/png,image/jpeg,image/webp",
    multiple: true,
    icon: "file-doc-image",
    stepsLabel: "2 bước: Ảnh sang PDF → Tối ưu dung lượng",
  },
  {
    id: "fast-compress-vn",
    title: "Nén nhanh giữ nét chữ Tiếng Việt",
    desc: "Tối ưu mức cân bằng (Level 2 + Linearize) giúp mở nhanh và giữ rõ dấu tiếng Việt.",
    accept: ".pdf",
    multiple: false,
    icon: "zap",
    stepsLabel: "1 bước: Nén thông minh",
  },
];

export function QuickRecipesModal({
  opened,
  onClose,
}: {
  opened: boolean;
  onClose: () => void;
}) {
  const { files: workspaceFiles } = useAllFiles();
  const { addFiles } = useFileHandler();

  const [selectedRecipe, setSelectedRecipe] = useState<RecipeId>("merge-and-number");
  const [pickedFiles, setPickedFiles] = useState<File[]>([]);
  const [watermarkText, setWatermarkText] = useState("BẢO MẬT - NỘI BỘ");
  const [running, setRunning] = useState(false);
  const [statusText, setStatusText] = useState<string | null>(null);
  const [errorText, setErrorText] = useState<string | null>(null);
  const [resultInfo, setResultInfo] = useState<{
    file: File;
    inputBytes: number;
  } | null>(null);

  const fileInputRef = useRef<HTMLInputElement | null>(null);

  if (!opened) return null;

  const recipe = RECIPES.find((r) => r.id === selectedRecipe) ?? RECIPES[0];
  const effectiveFiles: File[] =
    pickedFiles.length > 0
      ? pickedFiles
      : recipe.id === "images-to-pdf-compress"
        ? []
        : workspaceFiles;

  const handleRun = async () => {
    setErrorText(null);
    setResultInfo(null);

    if (effectiveFiles.length === 0) {
      setErrorText("Vui lòng chọn ít nhất 1 tệp đầu vào trước khi chạy quy trình.");
      return;
    }
    if (recipe.id === "merge-and-number" && effectiveFiles.length < 2) {
      setErrorText("Quy trình gộp cần ít nhất 2 tệp PDF.");
      return;
    }

    setRunning(true);
    const inputBytes = effectiveFiles.reduce((sum, f) => sum + f.size, 0);

    try {
      let outputFile: File;

      if (recipe.id === "merge-and-number") {
        setStatusText("Bước 1/2: Đang gộp các tệp PDF...");
        const merged = await mergePdfs(effectiveFiles, "pufferfish-da-gop.pdf");
        setStatusText("Bước 2/2: Đang đánh số trang Tiếng Việt...");
        outputFile = await addVietnamesePageNumbers(merged, {
          customText: "Trang {n} / {total}",
          position: 8,
          fontSize: 11,
          suffix: "_sotrang",
        });
      } else if (recipe.id === "compress-and-watermark") {
        const target = effectiveFiles[0];
        setStatusText("Bước 1/2: Đang nén tối ưu dung lượng...");
        const compressed = await compressPdf(target, {
          optimizeLevel: 3,
          linearize: true,
        });
        setStatusText("Bước 2/2: Đang đóng dấu mờ Tiếng Việt...");
        outputFile = await applyVietnameseWatermark(compressed, {
          text: watermarkText || "BẢO MẬT - NỘI BỘ",
          color: "#dc2626",
          opacity: 0.22,
          rotation: 45,
          suffix: "_baomat",
        });
      } else if (recipe.id === "images-to-pdf-compress") {
        setStatusText("Bước 1/2: Đang gộp ảnh thành PDF...");
        const pdf = await imagesToPdf(effectiveFiles, "pufferfish-anh.pdf");
        setStatusText("Bước 2/2: Đang nén gọn tài liệu...");
        outputFile = await compressPdf(pdf, {
          optimizeLevel: 2,
          linearize: true,
          suffix: "_a4",
        });
      } else {
        const target = effectiveFiles[0];
        setStatusText("Đang nén nhanh giữ nét chữ Tiếng Việt...");
        outputFile = await compressPdf(target, {
          optimizeLevel: 2,
          linearize: true,
          suffix: "_toiuu",
        });
      }

      recordActivity({
        action: recipe.title,
        fileName: outputFile.name,
        inputBytes,
        outputBytes: outputFile.size,
      });

      await addFiles([outputFile]);
      setResultInfo({ file: outputFile, inputBytes });
      setStatusText("Hoàn tất! Tệp kết quả đã được mở sẵn trong không gian làm việc.");
    } catch (err) {
      setErrorText(
        err instanceof Error
          ? err.message
          : "Không thể chạy quy trình. Hãy đảm bảo tệp PDF hợp lệ và không bị khóa mật khẩu.",
      );
      setStatusText(null);
    } finally {
      setRunning(false);
    }
  };

  return (
    <div
      className="pf-modal-overlay pf-modal-overlay--center"
      role="dialog"
      aria-modal="true"
      onClick={onClose}
    >
      <div className="pf-dialog" onClick={(e) => e.stopPropagation()}>
        <div className="pf-dialog__header">
          <h3 className="pf-dialog__title">
            <Icon name="zap" size={18} style={{ color: "var(--c-accent-fg)" }} />
            Quy trình 1-Click (Quick Recipes)
          </h3>
          <button
            type="button"
            className="pf-btn pf-btn--ghost"
            style={{ height: 30, padding: "0 8px" }}
            onClick={onClose}
          >
            <Icon name="x" size={16} />
          </button>
        </div>

        <div className="pf-dialog__body">
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(2, minmax(0, 1fr))",
              gap: 10,
            }}
          >
            {RECIPES.map((item) => {
              const active = item.id === selectedRecipe;
              return (
                <button
                  key={item.id}
                  type="button"
                  className="pf-power-card"
                  style={{
                    borderColor: active ? "var(--c-primary)" : undefined,
                    background: active ? "var(--c-primary-subtle)" : undefined,
                  }}
                  onClick={() => {
                    setSelectedRecipe(item.id);
                    setPickedFiles([]);
                    setErrorText(null);
                    setResultInfo(null);
                    setStatusText(null);
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <Icon
                      name={item.icon}
                      size={16}
                      style={{ color: "var(--c-accent-fg)" }}
                    />
                    <span className="pf-power-card__title">{item.title}</span>
                  </div>
                  <div className="pf-power-card__desc">{item.desc}</div>
                  <div
                    style={{
                      fontSize: 11,
                      fontWeight: 600,
                      color: "var(--c-accent-fg)",
                    }}
                  >
                    {item.stepsLabel}
                  </div>
                </button>
              );
            })}
          </div>

          {selectedRecipe === "compress-and-watermark" && (
            <div>
              <label className="pf-field-label">Nội dung dấu mờ Tiếng Việt</label>
              <input
                className="pf-input"
                value={watermarkText}
                onChange={(e) => setWatermarkText(e.target.value)}
                placeholder="VD: BẢO MẬT - NỘI BỘ"
              />
            </div>
          )}

          <div
            style={{
              padding: 14,
              borderRadius: 12,
              border: "1px solid var(--c-border)",
              background: "var(--c-surface-sunken)",
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 12,
            }}
          >
            <div style={{ minWidth: 0 }}>
              <div style={{ fontSize: 12.5, fontWeight: 600, color: "var(--c-text)" }}>
                Tệp đầu vào ({effectiveFiles.length} tệp)
              </div>
              <div
                style={{
                  fontSize: 11.5,
                  color: "var(--c-text-subtle)",
                  marginTop: 2,
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  whiteSpace: "nowrap",
                }}
              >
                {effectiveFiles.length > 0
                  ? effectiveFiles.map((f) => f.name).join(", ")
                  : "Chưa có tệp nào được chọn."}
              </div>
            </div>
            <input
              ref={fileInputRef}
              type="file"
              accept={recipe.accept}
              multiple={recipe.multiple}
              style={{ display: "none" }}
              onChange={(e) => {
                const list = Array.from(e.target.files || []);
                if (list.length > 0) setPickedFiles(list);
                e.target.value = "";
              }}
            />
            <button
              type="button"
              className="pf-btn pf-btn--secondary"
              style={{ height: 34, flexShrink: 0 }}
              onClick={() => fileInputRef.current?.click()}
            >
              <Icon name="folder-open" size={14} />
              Chọn tệp từ máy
            </button>
          </div>

          {statusText && (
            <div
              style={{
                padding: "10px 14px",
                borderRadius: 10,
                background: "var(--c-primary-subtle)",
                border: "1px solid var(--c-primary-border)",
                color: "var(--c-accent-fg)",
                fontSize: 12.5,
                fontWeight: 500,
              }}
            >
              {statusText}
              {resultInfo && (
                <div style={{ marginTop: 4, color: "var(--c-text)", fontSize: 12 }}>
                  <strong>{resultInfo.file.name}</strong> — Gốc:{" "}
                  {formatBytes(resultInfo.inputBytes)} → Sau xử lý:{" "}
                  {formatBytes(resultInfo.file.size)}
                </div>
              )}
            </div>
          )}

          {errorText && (
            <div
              style={{
                padding: "10px 14px",
                borderRadius: 10,
                background: "var(--c-danger-subtle)",
                border: "1px solid var(--c-danger)",
                color: "var(--c-danger-text, var(--c-danger))",
                fontSize: 12.5,
              }}
            >
              {errorText}
            </div>
          )}

          <div style={{ display: "flex", justifyContent: "flex-end", gap: 10 }}>
            <button type="button" className="pf-btn pf-btn--ghost" onClick={onClose}>
              Đóng
            </button>
            <button
              type="button"
              className="pf-btn pf-btn--primary"
              disabled={running}
              onClick={() => void handleRun()}
            >
              <Icon name="zap" size={15} />
              {running ? "Đang xử lý..." : "Chạy quy trình ngay"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
