import React, { useRef, useState } from "react";
import { Icon } from "@editor/ui/Icon";
import { useAllFiles } from "@editor/contexts/FileContext";
import { useFileHandler } from "@editor/hooks/useFileHandler";
import {
  addVietnamesePageNumbers,
  applyVietnameseWatermark,
  compressPdf,
} from "@editor/pufferfish/pufferfishApi";
import { formatBytes, recordActivity } from "@editor/pufferfish/pufferfishStore";

type PresetTab = "watermark" | "pagenum" | "scan";

const WATERMARK_PRESETS = [
  "BẢN NHÁP",
  "BẢO MẬT - NỘI BỘ",
  "SAO Y BẢN CHÍNH",
  "TÀI LIỆU LƯU HÀNH NỘI BỘ",
  "KHÔNG PHÁT HÀNH",
];

const WATERMARK_COLORS = [
  { label: "Đỏ bảo mật", value: "#dc2626" },
  { label: "Xám trung tính", value: "#475569" },
  { label: "Xanh ngọc", value: "#059669" },
  { label: "Xanh dương", value: "#2563eb" },
];

const PAGE_NUM_TEMPLATES = [
  "Trang {n} / {total}",
  "Trang {n}",
  "- {n} -",
  "{n} / {total}",
];

const PAGE_POSITIONS = [
  { label: "Dưới - Giữa", value: 8 },
  { label: "Dưới - Phải", value: 9 },
  { label: "Dưới - Trái", value: 7 },
  { label: "Trên - Phải", value: 3 },
];

export function VietnamesePresetsModal({
  opened,
  onClose,
}: {
  opened: boolean;
  onClose: () => void;
}) {
  const { files: workspaceFiles } = useAllFiles();
  const { addFiles } = useFileHandler();

  const [tab, setTab] = useState<PresetTab>("watermark");
  const [pickedFile, setPickedFile] = useState<File | null>(null);

  // Watermark state
  const [wmText, setWmText] = useState("BẢO MẬT - NỘI BỘ");
  const [wmColor, setWmColor] = useState("#dc2626");
  const [wmOpacity, setWmOpacity] = useState(25);
  const [wmRotation, setWmRotation] = useState(45);

  // Page numbers state
  const [pageText, setPageText] = useState("Trang {n} / {total}");
  const [pagePosition, setPagePosition] = useState(8);
  const [pageFontSize, setPageFontSize] = useState(11);

  // Scan optimize state
  const [scanLevel, setScanLevel] = useState<1 | 3 | 5>(3);
  const [scanGrayscale, setScanGrayscale] = useState(false);

  const [running, setRunning] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  if (!opened) return null;

  const targetFile = pickedFile ?? workspaceFiles[0] ?? null;

  const handleApply = async () => {
    setError(null);
    setMessage(null);
    if (!targetFile) {
      setError("Vui lòng chọn 1 tệp PDF trước khi áp dụng Preset.");
      return;
    }

    setRunning(true);
    try {
      let result: File;
      let actionLabel = "";

      if (tab === "watermark") {
        actionLabel = `Watermark Tiếng Việt (${wmText})`;
        result = await applyVietnameseWatermark(targetFile, {
          text: wmText,
          color: wmColor,
          opacity: wmOpacity / 100,
          rotation: wmRotation,
        });
      } else if (tab === "pagenum") {
        actionLabel = `Đánh số trang (${pageText})`;
        result = await addVietnamesePageNumbers(targetFile, {
          customText: pageText,
          position: pagePosition,
          fontSize: pageFontSize,
        });
      } else {
        actionLabel = `Tối ưu tài liệu Scan (Mức ${scanLevel})`;
        result = await compressPdf(targetFile, {
          optimizeLevel: scanLevel,
          grayscale: scanGrayscale,
          linearize: true,
          suffix: "_scan_toiuu",
        });
      }

      recordActivity({
        action: actionLabel,
        fileName: result.name,
        inputBytes: targetFile.size,
        outputBytes: result.size,
      });

      await addFiles([result]);
      const saved = targetFile.size - result.size;
      const savedMsg =
        saved > 0
          ? ` — Đã giảm ${formatBytes(saved)} (${Math.round((saved / targetFile.size) * 100)}%)`
          : "";
      setMessage(`Đã hoàn tất "${result.name}"${savedMsg} và mở sẵn trong trình xem.`);
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Không thể xử lý tệp PDF. Hãy kiểm tra lại tệp đầu vào.",
      );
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
            <Icon name="sparkles" size={18} style={{ color: "var(--c-accent-fg)" }} />
            Bộ Preset Tiếng Việt chuẩn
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
          {/* Tabs */}
          <div className="pf-chip-row">
            <button
              type="button"
              className={`pf-chip${tab === "watermark" ? " pf-chip--active" : ""}`}
              onClick={() => {
                setTab("watermark");
                setMessage(null);
                setError(null);
              }}
            >
              Watermark Tiếng Việt (Không lỗi font)
            </button>
            <button
              type="button"
              className={`pf-chip${tab === "pagenum" ? " pf-chip--active" : ""}`}
              onClick={() => {
                setTab("pagenum");
                setMessage(null);
                setError(null);
              }}
            >
              Đánh số trang VN
            </button>
            <button
              type="button"
              className={`pf-chip${tab === "scan" ? " pf-chip--active" : ""}`}
              onClick={() => {
                setTab("scan");
                setMessage(null);
                setError(null);
              }}
            >
              Tối ưu nén Scan Tiếng Việt
            </button>
          </div>

          {/* Target File Selector */}
          <div
            style={{
              padding: 12,
              borderRadius: 12,
              border: "1px solid var(--c-border)",
              background: "var(--c-surface-sunken)",
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 10,
            }}
          >
            <div style={{ minWidth: 0 }}>
              <div style={{ fontSize: 12, color: "var(--c-text-subtle)" }}>
                Tệp PDF áp dụng:
              </div>
              <div
                style={{
                  fontSize: 13,
                  fontWeight: 600,
                  color: "var(--c-text)",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  whiteSpace: "nowrap",
                }}
              >
                {targetFile
                  ? `${targetFile.name} (${formatBytes(targetFile.size)})`
                  : "Chưa có tệp PDF nào"}
              </div>
            </div>
            <input
              ref={fileInputRef}
              type="file"
              accept=".pdf"
              style={{ display: "none" }}
              onChange={(e) => {
                const file = e.target.files?.[0] ?? null;
                if (file) setPickedFile(file);
                e.target.value = "";
              }}
            />
            <button
              type="button"
              className="pf-btn pf-btn--secondary"
              style={{ height: 32, flexShrink: 0 }}
              onClick={() => fileInputRef.current?.click()}
            >
              <Icon name="folder-open" size={14} />
              Đổi tệp PDF
            </button>
          </div>

          {tab === "watermark" && (
            <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              <div>
                <label className="pf-field-label">Chọn nhanh mẫu Tiếng Việt</label>
                <div className="pf-chip-row">
                  {WATERMARK_PRESETS.map((preset) => (
                    <button
                      key={preset}
                      type="button"
                      className={`pf-chip${wmText === preset ? " pf-chip--active" : ""}`}
                      onClick={() => setWmText(preset)}
                    >
                      {preset}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <label className="pf-field-label">Chữ dấu mờ tùy chỉnh (Unicode đầy đủ)</label>
                <input
                  className="pf-input"
                  value={wmText}
                  onChange={(e) => setWmText(e.target.value)}
                />
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 12 }}>
                <div>
                  <label className="pf-field-label">Màu sắc</label>
                  <div className="pf-chip-row">
                    {WATERMARK_COLORS.map((c) => (
                      <button
                        key={c.value}
                        type="button"
                        className={`pf-chip${wmColor === c.value ? " pf-chip--active" : ""}`}
                        onClick={() => setWmColor(c.value)}
                      >
                        {c.label}
                      </button>
                    ))}
                  </div>
                </div>
                <div>
                  <label className="pf-field-label">
                    Độ rõ: {wmOpacity}% · Góc xoay: {wmRotation}°
                  </label>
                  <input
                    type="range"
                    min={10}
                    max={70}
                    value={wmOpacity}
                    onChange={(e) => setWmOpacity(Number(e.target.value))}
                    style={{ width: "100%" }}
                  />
                  <input
                    type="range"
                    min={0}
                    max={90}
                    step={15}
                    value={wmRotation}
                    onChange={(e) => setWmRotation(Number(e.target.value))}
                    style={{ width: "100%" }}
                  />
                </div>
              </div>

              <div
                style={{
                  padding: 18,
                  borderRadius: 12,
                  border: "1px dashed var(--c-border-strong)",
                  background: "#ffffff",
                  textAlign: "center",
                  overflow: "hidden",
                }}
              >
                <span
                  style={{
                    display: "inline-block",
                    fontSize: 22,
                    fontWeight: 800,
                    color: wmColor,
                    opacity: wmOpacity / 100,
                    transform: `rotate(-${wmRotation}deg)`,
                  }}
                >
                  {wmText || "BẢN NHÁP"}
                </span>
              </div>
            </div>
          )}

          {tab === "pagenum" && (
            <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              <div>
                <label className="pf-field-label">Mẫu hiển thị số trang</label>
                <div className="pf-chip-row">
                  {PAGE_NUM_TEMPLATES.map((tpl) => (
                    <button
                      key={tpl}
                      type="button"
                      className={`pf-chip${pageText === tpl ? " pf-chip--active" : ""}`}
                      onClick={() => setPageText(tpl)}
                    >
                      {tpl}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <label className="pf-field-label">Định dạng tùy chỉnh</label>
                <input
                  className="pf-input"
                  value={pageText}
                  onChange={(e) => setPageText(e.target.value)}
                />
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "1.4fr 1fr", gap: 12 }}>
                <div>
                  <label className="pf-field-label">Vị trí trên trang</label>
                  <div className="pf-chip-row">
                    {PAGE_POSITIONS.map((pos) => (
                      <button
                        key={pos.value}
                        type="button"
                        className={`pf-chip${pagePosition === pos.value ? " pf-chip--active" : ""}`}
                        onClick={() => setPagePosition(pos.value)}
                      >
                        {pos.label}
                      </button>
                    ))}
                  </div>
                </div>
                <div>
                  <label className="pf-field-label">Cỡ chữ ({pageFontSize} pt)</label>
                  <input
                    type="range"
                    min={8}
                    max={20}
                    value={pageFontSize}
                    onChange={(e) => setPageFontSize(Number(e.target.value))}
                    style={{ width: "100%" }}
                  />
                </div>
              </div>
            </div>
          )}

          {tab === "scan" && (
            <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: 10 }}>
                {[
                  {
                    level: 1 as const,
                    title: "Giữ nét tối đa",
                    desc: "Phù hợp hợp đồng, hồ sơ có dấu đỏ & chữ nhỏ.",
                  },
                  {
                    level: 3 as const,
                    title: "Cân bằng văn phòng",
                    desc: "Giảm 40–60% dung lượng, dấu tiếng Việt vẫn sắc nét.",
                  },
                  {
                    level: 5 as const,
                    title: "Siêu gọn gửi Zalo/Mail",
                    desc: "Tối ưu dung lượng mạnh để gửi file nhanh.",
                  },
                ].map((opt) => (
                  <button
                    key={opt.level}
                    type="button"
                    className="pf-power-card"
                    style={{
                      borderColor: scanLevel === opt.level ? "var(--c-primary)" : undefined,
                      background: scanLevel === opt.level ? "var(--c-primary-subtle)" : undefined,
                    }}
                    onClick={() => setScanLevel(opt.level)}
                  >
                    <div className="pf-power-card__title">{opt.title}</div>
                    <div className="pf-power-card__desc">{opt.desc}</div>
                  </button>
                ))}
              </div>

              <label
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 8,
                  fontSize: 13,
                  color: "var(--c-text)",
                  cursor: "pointer",
                }}
              >
                <input
                  type="checkbox"
                  checked={scanGrayscale}
                  onChange={(e) => setScanGrayscale(e.target.checked)}
                />
                Chuyển sang thang xám (giảm thêm dung lượng cho bản photocopy)
              </label>
            </div>
          )}

          {message && (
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
              {message}
            </div>
          )}

          {error && (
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
              {error}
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
              onClick={() => void handleApply()}
            >
              <Icon name="check" size={15} />
              {running ? "Đang áp dụng..." : "Áp dụng Preset"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
