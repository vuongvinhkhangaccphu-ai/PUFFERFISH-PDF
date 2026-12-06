import { useTranslation } from "react-i18next";
import { preferenceShortcuts } from "@editor/components/shared/quickNav/preferenceShortcuts";
import type { QuickNavAccountShortcut } from "@editor/contexts/QuickNavHostContext";

/** Offline PufferFish PDF build: keep only local preference shortcuts (no cloud/billing/connection). */
export function useAccountMenuShortcuts(): QuickNavAccountShortcut[] {
  const { t } = useTranslation();
  return preferenceShortcuts(t);
}
