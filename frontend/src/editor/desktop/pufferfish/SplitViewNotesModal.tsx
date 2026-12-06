import React, { useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "@editor/ui/Icon";
import { useAllFiles } from "@editor/contexts/FileContext";
import {
  formatBytes,
  saveFileNote,
  usePufferFishData,
} from "@editor/pufferfish/pufferfishStore";

export function SplitViewNotesModal({
  opened,
  onClose,
}: {
  opened: boolean;
  onClose: () => void;
}) {
  const { files: workspaceFiles } = useAllFiles();
  const { notes } = usePufferFishData();

  const [leftFile, setLeftFile] = useState<File | null>(null);
  const [rightFile, setRightFile] = useState<File | null>(null);
  const [showNotes, setShowNotes] = useState(true);
  const [activeNoteTarget, setActiveNoteTarget] = useState<"left" | "right">("left");

  const leftInputRef = useRef<HTMLInputElement | null>(null);
  const rightInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!opened) return;
    if (!leftFile && workspaceFiles[0]) setLeftFile(workspaceFiles[0]);
    if (!rightFile && workspaceFiles[1]) setRightFile(workspaceFiles[1]);
  }, [opened, workspaceFiles, leftFile, rightFile]);

  const leftUrl = useMemo(
    () => (leftFile ? URL.createObjectURL(leftFile) : null),
    [leftFile],
  );
  const rightUrl = useMemo(
    () => (rightFile ? URL.createObjectURL(rightFile) : null),
    [rightFile],
  );

  useEffect(() => {
    return () => {
      if (leftUrl) URL.revokeObjectURL(leftUrl);
    };
  }, [leftUrl]);

  useEffect(() => {
    return () => {
      if (rightUrl) URL.revokeObjectURL(rightUrl);
    };
  }, [rightUrl]);

  if (!opened) return null;

  const activeFile = activeNoteTarget === "left" ? leftFile : rightFile;
  const noteKey = activeFile?.name ?? "ghi-chu-chung";
  const currentNote = notes[noteKey]?.content ?? "";

  return (
    <div
      className="pf-modal-overlay pf-modal-overlay--center"
      role="dialog"
      aria-modal="true"
      onClick={onClose}
    >
      <div
        className="pf-dialog pf-dialog--wide"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="pf-dialog__header">
          <h3 className="pf-dialog__title">
            <Icon name="columns-2" size={18} style={{ color: "var(--c-accent-fg)" }} />
            So sánh &amp; Xem 2 PDF song song + Ghi chú nhanh
          </h3>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <button
              type="button"
              className={`pf-btn ${showNotes ? "pf-btn--primary" : "pf-btn--secondary"}`}
              style={{ height: 30, fontSize: 12, padding: "0 10px" }}
              onClick={() => setShowNotes((v) => !v)}
            >
              <Icon name="sticky-note" size={14} />
              {showNotes ? "Ẩn ghi chú" : "Hiện ghi chú"}
            </button>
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

        <div
          className="pf-dialog__body"
          style={{ overflow: "hidden", padding: 14, gap: 12 }}
        >
          <input
            ref={leftInputRef}
            type="file"
            accept=".pdf"
            style={{ display: "none" }}
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) setLeftFile(f);
              e.target.value = "";
            }}
          />
          <input
            ref={rightInputRef}
            type="file"
            accept=".pdf"
            style={{ display: "none" }}
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) setRightFile(f);
              e.target.value = "";
            }}
          />

          {/* Dual PDF Split View */}
          <div className="pf-split-grid">
            {/* Pane A */}
            <div className="pf-split-pane">
              <div className="pf-split-pane__bar">
                <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                  <span className="pf-section-badge">Tài liệu A</span>
                  <span
                    style={{
                      fontSize: 12.5,
                      fontWeight: 600,
                      color: "var(--c-text)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {leftFile ? `${leftFile.name} (${formatBytes(leftFile.size)})` : "Chưa chọn"}
                  </span>
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  {workspaceFiles.length > 0 && (
                    <select
                      className="pf-select"
                      style={{ width: 150, padding: "4px 8px", fontSize: 12 }}
                      value={leftFile?.name ?? ""}
                      onChange={(e) => {
                        const found = workspaceFiles.find((f) => f.name === e.target.value);
                        if (found) setLeftFile(found);
                      }}
                    >
                      <option value="">Chọn file đang mở...</option>
                      {workspaceFiles.map((f) => (
                        <option key={f.name} value={f.name}>
                          {f.name}
                        </option>
                      ))}
                    </select>
                  )}
                  <button
                    type="button"
                    className="pf-btn pf-btn--secondary"
                    style={{ height: 28, fontSize: 11.5, padding: "0 10px" }}
                    onClick={() => leftInputRef.current?.click()}
                  >
                    Mở từ máy
                  </button>
                </div>
              </div>
              {leftUrl ? (
                <iframe
                  title="Tài liệu PDF A"
                  src={leftUrl}
                  className="pf-split-pane__frame"
                />
              ) : (
                <div
                  style={{
                    flex: 1,
                    display: "flex",
                    flexDirection: "column",
                    alignItems: "center",
                    justifyContent: "center",
                    gap: 10,
                    color: "var(--c-text-subtle)",
                    fontSize: 13,
                  }}
                >
                  <Icon name="file-pdf" size={28} />
                  <span>Chọn tài liệu PDF thứ nhất để đối chiếu</span>
                  <button
                    type="button"
                    className="pf-btn pf-btn--primary"
                    style={{ height: 34 }}
                    onClick={() => leftInputRef.current?.click()}
                  >
                    Chọn tệp PDF A
                  </button>
                </div>
              )}
            </div>

            {/* Pane B */}
            <div className="pf-split-pane">
              <div className="pf-split-pane__bar">
                <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                  <span className="pf-section-badge">Tài liệu B</span>
                  <span
                    style={{
                      fontSize: 12.5,
                      fontWeight: 600,
                      color: "var(--c-text)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {rightFile ? `${rightFile.name} (${formatBytes(rightFile.size)})` : "Chưa chọn"}
                  </span>
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  {workspaceFiles.length > 0 && (
                    <select
                      className="pf-select"
                      style={{ width: 150, padding: "4px 8px", fontSize: 12 }}
                      value={rightFile?.name ?? ""}
                      onChange={(e) => {
                        const found = workspaceFiles.find((f) => f.name === e.target.value);
                        if (found) setRightFile(found);
                      }}
                    >
                      <option value="">Chọn file đang mở...</option>
                      {workspaceFiles.map((f) => (
                        <option key={f.name} value={f.name}>
                          {f.name}
                        </option>
                      ))}
                    </select>
                  )}
                  <button
                    type="button"
                    className="pf-btn pf-btn--secondary"
                    style={{ height: 28, fontSize: 11.5, padding: "0 10px" }}
                    onClick={() => rightInputRef.current?.click()}
                  >
                    Mở từ máy
                  </button>
                </div>
              </div>
              {rightUrl ? (
                <iframe
                  title="Tài liệu PDF B"
                  src={rightUrl}
                  className="pf-split-pane__frame"
                />
              ) : (
                <div
                  style={{
                    flex: 1,
                    display: "flex",
                    flexDirection: "column",
                    alignItems: "center",
                    justifyContent: "center",
                    gap: 10,
                    color: "var(--c-text-subtle)",
                    fontSize: 13,
                  }}
                >
                  <Icon name="file-pdf" size={28} />
                  <span>Chọn tài liệu PDF thứ hai để so sánh song song</span>
                  <button
                    type="button"
                    className="pf-btn pf-btn--primary"
                    style={{ height: 34 }}
                    onClick={() => rightInputRef.current?.click()}
                  >
                    Chọn tệp PDF B
                  </button>
                </div>
              )}
            </div>
          </div>

          {/* Persistent Quick Notes Drawer */}
          {showNotes && (
            <div
              style={{
                borderRadius: 12,
                border: "1px solid var(--c-border)",
                background: "var(--c-bg-raised)",
                padding: "10px 14px",
                display: "flex",
                flexDirection: "column",
                gap: 8,
              }}
            >
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 10,
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <Icon
                    name="sticky-note"
                    size={15}
                    style={{ color: "var(--c-accent-fg)" }}
                  />
                  <span style={{ fontSize: 12.5, fontWeight: 650, color: "var(--c-text)" }}>
                    Ghi chú nhanh cho: {noteKey}
                  </span>
                </div>
                <div className="pf-chip-row">
                  <button
                    type="button"
                    className={`pf-chip${activeNoteTarget === "left" ? " pf-chip--active" : ""}`}
                    onClick={() => setActiveNoteTarget("left")}
                  >
                    Ghi chú Tài liệu A
                  </button>
                  <button
                    type="button"
                    className={`pf-chip${activeNoteTarget === "right" ? " pf-chip--active" : ""}`}
                    onClick={() => setActiveNoteTarget("right")}
                  >
                    Ghi chú Tài liệu B
                  </button>
                </div>
              </div>
              <textarea
                className="pf-textarea"
                rows={3}
                value={currentNote}
                onChange={(e) => saveFileNote(noteKey, e.target.value)}
                placeholder="Gõ ghi chú đối chiếu, trang cần sửa, điểm khác biệt... (tự động lưu offline trên máy)"
              />
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
