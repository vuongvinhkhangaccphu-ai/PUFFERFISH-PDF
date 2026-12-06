import React from "react";
import { Icon } from "@editor/ui/Icon";
import {
  clearActivityHistory,
  formatBytes,
  usePufferFishData,
} from "@editor/pufferfish/pufferfishStore";

export function HistoryStatsModal({
  opened,
  onClose,
}: {
  opened: boolean;
  onClose: () => void;
}) {
  const { history, totalSavedBytes } = usePufferFishData();

  if (!opened) return null;

  const totalInput = history.reduce((sum, h) => sum + h.inputBytes, 0);
  const totalOutput = history.reduce((sum, h) => sum + h.outputBytes, 0);
  const savedPct =
    totalInput > 0 && totalSavedBytes > 0
      ? Math.round((totalSavedBytes / totalInput) * 100)
      : 0;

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
            <Icon name="clock" size={18} style={{ color: "var(--c-accent-fg)" }} />
            Thống kê &amp; Lịch sử xử lý cục bộ
          </h3>
          <div style={{ display: "flex", gap: 8 }}>
            {history.length > 0 && (
              <button
                type="button"
                className="pf-btn pf-btn--ghost"
                style={{ height: 30, fontSize: 12, padding: "0 10px" }}
                onClick={() => clearActivityHistory()}
              >
                <Icon name="trash" size={14} />
                Xóa lịch sử
              </button>
            )}
            <button
              type="button"
              className="pf-btn pf-btn--ghost"
              style={{ height: 30, padding: "0 8px" }}
              onClick={onClose}
            >
              <Icon name="x" size={16} />
            </button>
          </div>
        </div>

        <div className="pf-dialog__body">
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(3, minmax(0, 1fr))",
              gap: 10,
            }}
          >
            <div className="pf-stat-card" style={{ cursor: "default" }}>
              <span className="pf-stat-card__label">Tổng tác vụ</span>
              <span className="pf-stat-card__value">{history.length}</span>
            </div>
            <div className="pf-stat-card" style={{ cursor: "default" }}>
              <span className="pf-stat-card__label">Dung lượng gốc → Sau</span>
              <span className="pf-stat-card__value" style={{ fontSize: 15 }}>
                {formatBytes(totalInput)} → {formatBytes(totalOutput)}
              </span>
            </div>
            <div className="pf-stat-card" style={{ cursor: "default" }}>
              <span className="pf-stat-card__label">Tổng đã tiết kiệm</span>
              <span className="pf-stat-card__value pf-stat-card__value--accent">
                {formatBytes(totalSavedBytes)} {savedPct > 0 ? `(-${savedPct}%)` : ""}
              </span>
            </div>
          </div>

          {history.length === 0 ? (
            <div
              style={{
                padding: "36px 20px",
                textAlign: "center",
                color: "var(--c-text-subtle)",
                fontSize: 13,
              }}
            >
              Chưa có tác vụ nào được ghi nhận. Hãy chạy thử Quy trình 1-Click hoặc Preset Tiếng Việt để xem thống kê dung lượng tiết kiệm!
            </div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              {history.map((item) => {
                const diff = item.inputBytes - item.outputBytes;
                const time = new Date(item.timestamp).toLocaleString("vi-VN");
                return (
                  <div
                    key={item.id}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 12,
                      padding: "10px 14px",
                      borderRadius: 10,
                      border: "1px solid var(--c-border)",
                      background: "var(--c-surface)",
                    }}
                  >
                    <div style={{ minWidth: 0 }}>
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
                        {item.fileName}
                      </div>
                      <div style={{ fontSize: 11.5, color: "var(--c-text-subtle)" }}>
                        {item.action} · {time}
                      </div>
                    </div>
                    <div style={{ textAlign: "right", flexShrink: 0 }}>
                      <div style={{ fontSize: 12, color: "var(--c-text-muted)" }}>
                        {formatBytes(item.inputBytes)} → {formatBytes(item.outputBytes)}
                      </div>
                      {diff > 0 && (
                        <div
                          style={{
                            fontSize: 11.5,
                            fontWeight: 650,
                            color: "var(--c-accent-fg)",
                          }}
                        >
                          Tiết kiệm {formatBytes(diff)}
                        </div>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
