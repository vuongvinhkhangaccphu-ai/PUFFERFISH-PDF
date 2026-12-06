import { ReactNode } from "react";
import { AppProviders as ProprietaryAppProviders } from "@editor-proprietary/components/AppProviders";
import { DesktopBannerInitializer } from "@editor/components/DesktopBannerInitializer";
import { SaveShortcutListener } from "@editor/components/SaveShortcutListener";
import { DiskConflictHost } from "@editor/components/shared/DiskConflictHost";
import { DesktopOnboardingModal } from "@editor/components/DesktopOnboardingModal";
import { ClassificationBackgroundRunner } from "@editor/components/onboarding/classificationDemo/ClassificationBackgroundRunner";
import { ToolActionsContext } from "@editor/contexts/ToolActionsContext";
import { SaaSTeamProvider } from "@editor/contexts/SaaSTeamContext";
import { useDesktopSession } from "@editor/components/DesktopSession";
import { PufferFishStudioHost } from "@editor/pufferfish/PufferFishStudioHost";
import "@editor/styles/pufferfishTheme.css";

const NO_TOOL_ACTIONS = {};

/**
 * PufferFish PDF desktop providers: Studio Slate theme, offline-only tool actions,
 * native save/disk sync hooks, and the PufferFish Studio modal host.
 */
export function AppProviders({ children }: { children: ReactNode }) {
  const { appKey } = useDesktopSession();

  return (
    <ProprietaryAppProviders>
      <ToolActionsContext.Provider value={NO_TOOL_ACTIONS}>
        <SaaSTeamProvider key={appKey}>
          <DesktopBannerInitializer />
          <SaveShortcutListener />
          <DiskConflictHost />
          {children}
          <DesktopOnboardingModal />
          <PufferFishStudioHost />
          <ClassificationBackgroundRunner />
        </SaaSTeamProvider>
      </ToolActionsContext.Provider>
    </ProprietaryAppProviders>
  );
}
