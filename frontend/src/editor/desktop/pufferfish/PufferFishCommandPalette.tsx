import React, { useEffect, useMemo, useRef, useState } from "react";
import { Icon, type IconName } from "@editor/ui/Icon";
import { useToolWorkflow } from "@editor/contexts/ToolWorkflowContext";
import type { ToolId } from "@editor/types/toolId";
import {
  normalizeVietnamese,
  openPufferFishModal,
  type PufferFishModalType,
} from "@editor/pufferfish/pufferfishStore";

interface PaletteItem {
  id: string;
  group: "studio" | "tools";
  title: string;
  subtitle: string;
  searchKey: string;
  iconName?: IconName;
  iconNode?: React.ReactNode;
  onSelect: () => void;
}

export function PufferFishCommandPalette({
  opened,
  onClose,
}: {
  opened: boolean;
  onClose: () => void;
}) {
  const { toolRegistry, handleToolSelect } = useToolWorkflow();
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (opened) {
      setQuery("");
      setActiveIndex(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [opened]);

  const items = useMemo<PaletteItem[]>(() => {
    const studioActions: Array<{
      id: string;
      modal: PufferFishModalType;
      title: string;
      subtitle: string;
      keywords: string;
      iconName: IconName;
    }> = [
      {
        id: "studio-recipes",
        modal: "recipes",
        title: "Quy trình 1-Click (Quick Recipes)",
        subtitle: "Gộp + đánh số trang, Nén + Watermark bảo mật, Ảnh → PDF A4",
        keywords: "quy trinh recipe batch tu dong gop nen watermark anh",
        iconName: "zap",
      },
      {
        id: "studio-vn-presets",
        modal: "vnPresets",
        title: "Bộ Preset Tiếng Việt chuẩn",
        subtitle: "Watermark tiếng Việt không lỗi font, Đánh số trang VN, Tối ưu scan",
        keywords: "tieng viet watermark dau mo so trang scan preset",
        iconName: "sparkles",
      },
      {
        id: "studio-split-view",
        modal: "splitView",
        title: "So sánh & Xem 2 PDF song song + Ghi chú nhanh",
        subtitle: "Mở 2 tài liệu cạnh nhau và ghi chú lưu theo từng file",
        keywords: "so sanh 2 file split view song song ghi chu note",
        iconName: "columns-2",
      },
      {
        id: "studio-history",
        modal: "history",
        title: "Thống kê & Lịch sử xử lý",
        subtitle: "Xem dung lượng đã tiết kiệm và nhật ký tác vụ gần đây",
        keywords: "thong ke lich su dung luong tiet kiem history stats",
        iconName: "clock",
      },
    ];

    const list: PaletteItem[] = studioActions.map((act) => ({
      id: act.id,
      group: "studio",
      title: act.title,
      subtitle: act.subtitle,
      searchKey: normalizeVietnamese(`${act.title} ${act.subtitle} ${act.keywords}`),
      iconName: act.iconName,
      onSelect: () => {
        onClose();
        openPufferFishModal(act.modal);
      },
    }));

    for (const [id, tool] of Object.entries(toolRegistry)) {
      if (!tool || !tool.name) continue;
      const synonyms = Array.isArray(tool.synonyms) ? tool.synonyms.join(" ") : "";
      list.push({
        id: `tool-${id}`,
        group: "tools",
        title: tool.name,
        subtitle: tool.description || "",
        searchKey: normalizeVietnamese(`${tool.name} ${tool.description || ""} ${id} ${synonyms}`),
        iconNode: tool.icon,
        onSelect: () => {
          onClose();
          handleToolSelect(id as ToolId);
        },
      });
    }

    return list;
  }, [toolRegistry, handleToolSelect, onClose]);

  const filtered = useMemo(() => {
    const q = normalizeVietnamese(query);
    if (!q) return items.slice(0, 24);
    const tokens = q.split(" ").filter(Boolean);
    return items
      .filter((item) => tokens.every((tok) => item.searchKey.includes(tok)))
      .slice(0, 28);
  }, [items, query]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  if (!opened) return null;

  const handleKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setActiveIndex((prev) => (filtered.length > 0 ? (prev + 1) % filtered.length : 0));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActiveIndex((prev) =>
        filtered.length > 0 ? (prev - 1 + filtered.length) % filtered.length : 0,
      );
    } else if (event.key === "Enter" && filtered[activeIndex]) {
      event.preventDefault();
      filtered[activeIndex].onSelect();
    }
  };

  return (
    <div
      className="pf-modal-overlay"
      role="dialog"
      aria-modal="true"
      aria-label="Tìm nhanh công cụ PufferFish PDF"
      onClick={onClose}
    >
      <div
        className="pf-palette"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={handleKeyDown}
      >
        <div className="pf-palette__input-wrap">
          <Icon name="search" size={18} style={{ color: "var(--c-accent-fg)" }} />
          <input
            ref={inputRef}
            className="pf-palette__input"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Tìm nhanh công cụ (hỗ trợ gõ không dấu: gop, nen, tach, watermark, so sanh)..."
          />
          <span className="pf-titlebar-kbd">ESC</span>
        </div>

        <div className="pf-palette__list">
          {filtered.length === 0 ? (
            <div
              style={{
                padding: "28px 16px",
                textAlign: "center",
                color: "var(--c-text-subtle)",
                fontSize: 13,
              }}
            >
              Không tìm thấy công cụ phù hợp với &ldquo;{query}&rdquo;.
            </div>
          ) : (
            filtered.map((item, idx) => {
              const prevGroup = idx > 0 ? filtered[idx - 1].group : null;
              const showHeader = prevGroup !== item.group;
              return (
                <React.Fragment key={item.id}>
                  {showHeader && (
                    <div className="pf-palette__group">
                      {item.group === "studio" ? "PufferFish Studio" : "Công cụ PDF"}
                    </div>
                  )}
                  <button
                    type="button"
                    className={`pf-palette__item${idx === activeIndex ? " pf-palette__item--active" : ""}`}
                    onMouseEnter={() => setActiveIndex(idx)}
                    onClick={item.onSelect}
                  >
                    <span className="pf-tool-tile__icon" style={{ width: 28, height: 28 }}>
                      {item.iconName ? (
                        <Icon name={item.iconName} size={15} />
                      ) : (
                        item.iconNode
                      )}
                    </span>
                    <span style={{ minWidth: 0, flex: 1 }}>
                      <span
                        style={{
                          display: "block",
                          fontWeight: 600,
                          fontSize: 13,
                          color: "var(--c-text)",
                        }}
                      >
                        {item.title}
                      </span>
                      {item.subtitle && (
                        <span
                          style={{
                            display: "block",
                            fontSize: 11.5,
                            color: "var(--c-text-subtle)",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {item.subtitle}
                        </span>
                      )}
                    </span>
                  </button>
                </React.Fragment>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
