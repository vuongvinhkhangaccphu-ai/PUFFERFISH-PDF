import { useEffect } from "react";
import { connectionModeService } from "@editor/services/connectionModeService";

const ONBOARDING_KEY = "stirling-desktop-onboarding-seen.v2";

/** Offline-first PufferFish PDF build: skip Stirling Cloud onboarding and land straight in local mode. */
export function DesktopOnboardingModal() {
  useEffect(() => {
    if (!localStorage.getItem(ONBOARDING_KEY)) {
      localStorage.setItem(ONBOARDING_KEY, "true");
      connectionModeService.switchToLocal().catch(console.error);
    }
  }, []);

  return null;
}
