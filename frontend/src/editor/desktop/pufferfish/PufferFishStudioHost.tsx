import { useCallback, useEffect, useState } from "react";
import {
  type PufferFishModalType,
  usePufferFishModalListener,
} from "@editor/pufferfish/pufferfishStore";
import { PufferFishCommandPalette } from "@editor/pufferfish/PufferFishCommandPalette";
import { QuickRecipesModal } from "@editor/pufferfish/QuickRecipesModal";
import { VietnamesePresetsModal } from "@editor/pufferfish/VietnamesePresetsModal";
import { SplitViewNotesModal } from "@editor/pufferfish/SplitViewNotesModal";
import { HistoryStatsModal } from "@editor/pufferfish/HistoryStatsModal";

/** Mounts PufferFish Studio modals and global Ctrl+K / Cmd+K Command Palette. */
export function PufferFishStudioHost() {
  const [activeModal, setActiveModal] = useState<PufferFishModalType>(null);

  const handleOpen = useCallback((modal: PufferFishModalType) => {
    setActiveModal(modal);
  }, []);

  usePufferFishModalListener(handleOpen);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setActiveModal((prev) => (prev === "palette" ? null : "palette"));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const close = useCallback(() => setActiveModal(null), []);

  return (
    <>
      <PufferFishCommandPalette
        opened={activeModal === "palette"}
        onClose={close}
      />
      <QuickRecipesModal
        opened={activeModal === "recipes"}
        onClose={close}
      />
      <VietnamesePresetsModal
        opened={activeModal === "vnPresets"}
        onClose={close}
      />
      <SplitViewNotesModal
        opened={activeModal === "splitView"}
        onClose={close}
      />
      <HistoryStatsModal
        opened={activeModal === "history"}
        onClose={close}
      />
    </>
  );
}
