import { useCallback, useMemo, useState, type ReactNode } from "react";
import { Icon } from "@editor/ui/Icon";
import {
  TitleBarStripContext,
  type TitleBarStripSlots,
} from "@editor/contexts/TitleBarStripContext";
import { TitleBarStrip } from "@editor/components/layout/TitleBarStrip";
import styles from "@editor/components/layout/TitleBarStrip.module.css";
import { openPufferFishModal } from "@editor/pufferfish/pufferfishStore";

/**
 * Desktop app frame: preserves TitleBarStrip's exact 3-column grid so global
 * file actions never wrap onto a second row over the sidebar header, while
 * placing compact PufferFish Studio quick triggers neatly beside them.
 */
export function TitleBarChrome({ children }: { children: ReactNode }) {
  const [viewsSlot, setViewsSlot] = useState<HTMLElement | null>(null);
  const [searchSlot, setSearchSlot] = useState<HTMLElement | null>(null);
  const [globalsSlot, setGlobalsSlot] = useState<HTMLElement | null>(null);

  const value = useMemo<TitleBarStripSlots>(
    () => ({ enabled: true, viewsSlot, searchSlot, globalsSlot }),
    [viewsSlot, searchSlot, globalsSlot],
  );

  const setViews = useCallback((el: HTMLDivElement | null) => {
    setViewsSlot(el);
  }, []);
  const setSearch = useCallback((el: HTMLDivElement | null) => {
    setSearchSlot(el);
  }, []);
  const setGlobals = useCallback((el: HTMLDivElement | null) => {
    setGlobalsSlot(el);
  }, []);

  return (
    <TitleBarStripContext.Provider value={value}>
      <div className={styles.column}>
        <TitleBarStrip>
          <div ref={setViews} className={styles.viewsSlot} />
          <div ref={setSearch} className={styles.searchSlot} />
          <div className={styles.globalsSlot} style={{ gap: 6 }}>
            <div
              ref={setGlobals}
              style={{ display: "inline-flex", alignItems: "center" }}
            />
            <div className="pf-titlebar-pills" data-no-window-drag="true">
              <button
                type="button"
                className="pf-titlebar-pill"
                title="Quy trình 1-Click (Gộp, Nén, Watermark, Ảnh → PDF)"
                onClick={() => openPufferFishModal("recipes")}
              >
                <Icon name="zap" size={13} />
                <span>Quy trình</span>
              </button>
              <button
                type="button"
                className="pf-titlebar-pill"
                title="Bộ Preset Tiếng Việt chuẩn"
                onClick={() => openPufferFishModal("vnPresets")}
              >
                <Icon name="sparkles" size={13} />
                <span>Preset VN</span>
              </button>
              <button
                type="button"
                className="pf-titlebar-pill"
                title="So sánh 2 tài liệu PDF song song + Ghi chú nhanh"
                onClick={() => openPufferFishModal("splitView")}
              >
                <Icon name="columns-2" size={13} />
                <span>2 PDF</span>
              </button>
              <button
                type="button"
                className="pf-titlebar-pill"
                title="Lịch sử xử lý & dung lượng đã tiết kiệm"
                onClick={() => openPufferFishModal("history")}
              >
                <Icon name="clock" size={13} />
              </button>
            </div>
          </div>
        </TitleBarStrip>
        {children}
      </div>
    </TitleBarStripContext.Provider>
  );
}
