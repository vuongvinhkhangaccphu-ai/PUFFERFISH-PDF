import React, { useMemo, useRef, useState } from "react";
import { Icon, type IconName } from "@editor/ui/Icon";
import { BASE_PATH } from "@editor/constants/app";
import { useFileHandler } from "@editor/hooks/useFileHandler";
import { useAllFiles } from "@editor/contexts/FileContext";
import { useToolWorkflow } from "@editor/contexts/ToolWorkflowContext";
import { openFilesFromDisk } from "@editor/services/openFilesFromDisk";
import type { ToolId } from "@editor/types/toolId";
import {
  formatBytes,
  openPufferFishModal,
  togglePinnedTool,
  usePufferFishData,
} from "@editor/pufferfish/pufferfishStore";

interface FeaturedToolMeta {
  id: ToolId;
  fallbackName: string;
  shortDesc: string;
  icon: IconName;
}

const FEATURED_TOOLS: FeaturedToolMeta[] = [
  {
    id: "pdfTextEditor",
    fallbackName: "Chỉnh sửa chữ PDF",
    shortDesc: "Sửa trực tiếp văn bản & hình ảnh",
    icon: "square-pen",
  },
  {
    id: "merge",
    fallbackName: "Ghép PDF",
    shortDesc: "Gộp nhiều tài liệu thành 1 file",
    icon: "merge",
  },
  {
    id: "split",
    fallbackName: "Tách PDF",
    shortDesc: "Chia nhỏ theo trang hoặc mốc",
    icon: "split",
  },
  {
    id: "compress",
    fallbackName: "Nén PDF",
    shortDesc: "Giảm dung lượng giữ nét chữ",
    icon: "layers-minus",
  },
  {
    id: "convert",
    fallbackName: "Chuyển đổi định dạng",
    shortDesc: "PDF ↔ Ảnh, Word, HTML, Markdown",
    icon: "file-convert",
  },
  {
    id: "ocr",
    fallbackName: "OCR nhận diện chữ",
    shortDesc: "Biến bản scan thành văn bản tìm được",
    icon: "file-search",
  },
  {
    id: "watermark",
    fallbackName: "Thêm dấu mờ",
    shortDesc: "Đóng dấu bản quyền / bảo mật",
    icon: "stamp",
  },
  {
    id: "addPageNumbers",
    fallbackName: "Đánh số trang",
    shortDesc: "Tự động chèn số trang chuẩn",
    icon: "file-digit",
  },
  {
    id: "sign",
    fallbackName: "Ký tài liệu",
    shortDesc: "Chèn chữ ký tay hoặc ảnh ký",
    icon: "pen-tool",
  },
  {
    id: "addPassword",
    fallbackName: "Đặt mật khẩu PDF",
    shortDesc: "Mã hóa & bảo vệ tệp quan trọng",
    icon: "file-lock",
  },
  {
    id: "rotate",
    fallbackName: "Xoay trang",
    shortDesc: "Xoay ngang/dọc từng trang PDF",
    icon: "rotate-cw",
  },
  {
    id: "extractPages",
    fallbackName: "Trích xuất trang",
    shortDesc: "Lấy riêng các trang cần thiết",
    icon: "scissors",
  },
];

const LandingPage: React.FC = () => {
  const { addFiles } = useFileHandler();
  const { files: activeFiles } = useAllFiles();
  const { toolRegistry, handleToolSelect } = useToolWorkflow();
  const { pinnedTools, history, totalSavedBytes, notesCount } = usePufferFishData();

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [dragActive, setDragActive] = useState(false);

  const handleOpenFiles = async () => {
    const files = await openFilesFromDisk({
      multiple: true,
      onFallbackOpen: () => fileInputRef.current?.click(),
    });
    if (files.length > 0) {
      await addFiles(files);
    }
  };

  const handleFileInputChange = async (
    event: React.ChangeEvent<HTMLInputElement>,
  ) => {
    const files = Array.from(event.target.files || []);
    if (files.length > 0) {
      await addFiles(files);
    }
    event.target.value = "";
  };

  const handleDrop = async (event: React.DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    event.stopPropagation();
    setDragActive(false);
    const dropped = Array.from(event.dataTransfer.files || []);
    if (dropped.length > 0) {
      await addFiles(dropped);
    }
  };

  const orderedTools = useMemo(() => {
    const pinSet = new Set(pinnedTools);
    return [...FEATURED_TOOLS].sort((a, b) => {
      const aPinned = pinSet.has(a.id) ? 0 : 1;
      const bPinned = pinSet.has(b.id) ? 0 : 1;
      return aPinned - bPinned;
    });
  }, [pinnedTools]);

  return (
    <div className="pf-studio">
      <input
        ref={fileInputRef}
        type="file"
        multiple
        accept=".pdf,image/*,.doc,.docx,.xls,.xlsx,.ppt,.pptx,.txt,.md,.html"
        style={{ display: "none" }}
        onChange={(e) => void handleFileInputChange(e)}
      />

      <div className="pf-studio__inner">
        {/* Hero & Drag-Drop Hub */}
        <section className="pf-hero">
          <div className="pf-hero-card">
            <div className="pf-hero-brand">
              <img
                src={`${BASE_PATH}/pufferfish/logo-full.png`}
                alt="PufferFish PDF Tool"
                className="pf-logo-img"
                style={{ width: 82, height: 82, flexShrink: 0 }}
              />
              <div>
                <h1 className="pf-hero-title">
                  PufferFish{" "}
                  <span style={{ color: "var(--c-accent-fg)" }}>PDF Studio</span>
                </h1>
                <p className="pf-hero-subtitle">
                  Bộ công cụ xử lý PDF chuyên nghiệp chạy <strong>100% offline</strong> trên máy — tối ưu riêng cho tài liệu tiếng Việt, không giới hạn, không cần đăng nhập.
                </p>
              </div>
            </div>

            <div className="pf-hero-actions">
              <button
                type="button"
                className="pf-btn pf-btn--primary"
                onClick={() => void handleOpenFiles()}
              >
                <Icon name="folder-open" size={16} />
                Mở tệp PDF / Tài liệu
              </button>
              <button
                type="button"
                className="pf-btn pf-btn--secondary"
                onClick={() => openPufferFishModal("palette")}
              >
                <Icon name="search" size={15} />
                Tìm công cụ
                <span className="pf-titlebar-kbd">Ctrl+K</span>
              </button>
              <button
                type="button"
                className="pf-btn pf-btn--ghost"
                onClick={() => openPufferFishModal("splitView")}
              >
                <Icon name="columns-2" size={15} />
                Xem 2 PDF song song
              </button>
            </div>
          </div>

          <div
            role="button"
            tabIndex={0}
            className={`pf-dropzone${dragActive ? " pf-dropzone--active" : ""}`}
            onClick={() => void handleOpenFiles()}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                void handleOpenFiles();
              }
            }}
            onDragOver={(e) => {
              e.preventDefault();
              setDragActive(true);
            }}
            onDragLeave={() => setDragActive(false)}
            onDrop={(e) => void handleDrop(e)}
          >
            <div className="pf-dropzone__icon">
              <Icon name="upload" size={22} />
            </div>
            <div style={{ fontWeight: 650, fontSize: 14, color: "var(--c-text)" }}>
              Kéo &amp; thả tệp vào đây
            </div>
            <div style={{ fontSize: 12, color: "var(--c-text-muted)", maxWidth: 280 }}>
              Hỗ trợ PDF, PNG, JPG, Word, Excel, Markdown — xử lý trực tiếp tại máy, không tải lên mạng.
            </div>
          </div>
        </section>

        {/* Smart Activity & Savings Strip */}
        <section className="pf-stats-strip">
          <button
            type="button"
            className="pf-stat-card"
            onClick={() => openPufferFishModal("history")}
          >
            <span className="pf-stat-card__label">
              <Icon name="file-pdf" size={14} /> Tệp đang mở
            </span>
            <span className="pf-stat-card__value">{activeFiles.length}</span>
          </button>

          <button
            type="button"
            className="pf-stat-card"
            onClick={() => openPufferFishModal("history")}
          >
            <span className="pf-stat-card__label">
              <Icon name="list-checks" size={14} /> Tác vụ đã xử lý
            </span>
            <span className="pf-stat-card__value">{history.length}</span>
          </button>

          <button
            type="button"
            className="pf-stat-card"
            onClick={() => openPufferFishModal("history")}
          >
            <span className="pf-stat-card__label">
              <Icon name="chart-column" size={14} /> Dung lượng tiết kiệm
            </span>
            <span className="pf-stat-card__value pf-stat-card__value--accent">
              {formatBytes(totalSavedBytes)}
            </span>
          </button>

          <button
            type="button"
            className="pf-stat-card"
            onClick={() => openPufferFishModal("splitView")}
          >
            <span className="pf-stat-card__label">
              <Icon name="sticky-note" size={14} /> Ghi chú đã lưu
            </span>
            <span className="pf-stat-card__value">{notesCount}</span>
          </button>
        </section>

        {/* 4 Signature PufferFish Studio Workflows */}
        <section>
          <div className="pf-section-header">
            <h2 className="pf-section-title">
              Tính năng độc quyền PufferFish Studio
              <span className="pf-section-badge">Nâng cao</span>
            </h2>
          </div>

          <div className="pf-power-grid">
            <button
              type="button"
              className="pf-power-card"
              onClick={() => openPufferFishModal("recipes")}
            >
              <div className="pf-power-card__icon">
                <Icon name="zap" size={18} />
              </div>
              <div className="pf-power-card__title">Quy trình 1-Click</div>
              <div className="pf-power-card__desc">
                Chạy chuỗi nhiều bước tự động: Gộp + Đánh số trang, Nén + Watermark bảo mật, Ảnh → PDF.
              </div>
            </button>

            <button
              type="button"
              className="pf-power-card"
              onClick={() => openPufferFishModal("vnPresets")}
            >
              <div className="pf-power-card__icon">
                <Icon name="sparkles" size={18} />
              </div>
              <div className="pf-power-card__title">Preset Tiếng Việt chuẩn</div>
              <div className="pf-power-card__desc">
                Đóng dấu tiếng Việt sắc nét không lỗi dấu, đánh số &ldquo;Trang X / Y&rdquo;, nén bản scan rõ chữ.
              </div>
            </button>

            <button
              type="button"
              className="pf-power-card"
              onClick={() => openPufferFishModal("splitView")}
            >
              <div className="pf-power-card__icon">
                <Icon name="columns-2" size={18} />
              </div>
              <div className="pf-power-card__title">Xem 2 PDF &amp; Ghi chú</div>
              <div className="pf-power-card__desc">
                Đối chiếu 2 tài liệu PDF song song cạnh nhau và lưu ghi chú nhanh riêng cho từng tệp.
              </div>
            </button>

            <button
              type="button"
              className="pf-power-card"
              onClick={() => openPufferFishModal("history")}
            >
              <div className="pf-power-card__icon">
                <Icon name="clock" size={18} />
              </div>
              <div className="pf-power-card__title">Lịch sử &amp; Tiết kiệm</div>
              <div className="pf-power-card__desc">
                Theo dõi các tệp vừa xử lý, dung lượng trước/sau khi nén và quản lý nhật ký cục bộ.
              </div>
            </button>
          </div>
        </section>

        {/* Pinned & Featured PDF Tools Grid */}
        <section>
          <div className="pf-section-header">
            <h2 className="pf-section-title">
              Công cụ PDF phổ biến
              <span className="pf-section-badge">50+ công cụ offline</span>
            </h2>
            <button
              type="button"
              className="pf-btn pf-btn--ghost"
              style={{ height: 30, fontSize: 12, padding: "0 10px" }}
              onClick={() => openPufferFishModal("palette")}
            >
              Xem tất cả công cụ
            </button>
          </div>

          <div className="pf-tools-grid">
            {orderedTools.map((meta) => {
              const entry = toolRegistry[meta.id];
              const isPinned = pinnedTools.includes(meta.id);
              return (
                <div
                  key={meta.id}
                  role="button"
                  tabIndex={0}
                  className="pf-tool-tile"
                  onClick={() => handleToolSelect(meta.id)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      handleToolSelect(meta.id);
                    }
                  }}
                >
                  <div className="pf-tool-tile__icon">
                    <Icon name={meta.icon} size={17} />
                  </div>
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div className="pf-tool-tile__name">
                      {entry?.name || meta.fallbackName}
                    </div>
                    <div className="pf-tool-tile__sub">{meta.shortDesc}</div>
                  </div>
                  <button
                    type="button"
                    className={`pf-pin-btn${isPinned ? " pf-pin-btn--active" : ""}`}
                    title={isPinned ? "Bỏ ghim" : "Ghim công cụ"}
                    onClick={(e) => {
                      e.stopPropagation();
                      togglePinnedTool(meta.id);
                    }}
                  >
                    <Icon name="star" size={14} filled={isPinned} />
                  </button>
                </div>
              );
            })}
          </div>
        </section>
      </div>
    </div>
  );
};

export default LandingPage;
