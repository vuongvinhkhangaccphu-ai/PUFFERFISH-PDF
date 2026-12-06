import { useMemo } from "react";
import {
  useTranslatedToolCatalog as useCoreTranslatedToolCatalog,
  type TranslatedToolCatalog,
} from "@editor-core/data/useTranslatedToolRegistry";
import type {
  LinkToolRegistry,
  ToolRegistry,
} from "@editor/data/toolsTaxonomy";

export type { TranslatedToolCatalog };

/** External Stirling documentation links removed in the offline PufferFish PDF build. */
const HIDDEN_STIRLING_DEV_LINKS = new Set<string>([
  "devApi",
  "devFolderScanning",
  "devSsoGuide",
  "devAirgapped",
]);

export function useTranslatedToolCatalog(): TranslatedToolCatalog {
  const core = useCoreTranslatedToolCatalog();

  return useMemo(() => {
    const allTools = Object.fromEntries(
      Object.entries(core.allTools).filter(
        ([key]) => !HIDDEN_STIRLING_DEV_LINKS.has(key),
      ),
    ) as ToolRegistry;

    const linkTools = Object.fromEntries(
      Object.entries(core.linkTools).filter(
        ([key]) => !HIDDEN_STIRLING_DEV_LINKS.has(key),
      ),
    ) as LinkToolRegistry;

    return {
      allTools,
      regularTools: core.regularTools,
      superTools: core.superTools,
      linkTools,
    };
  }, [core]);
}
