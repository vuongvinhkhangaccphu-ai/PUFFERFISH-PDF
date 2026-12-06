import { useTranslation } from "react-i18next";
import { Tooltip } from "@editor/components/shared/Tooltip";
import { Icon } from "@editor/ui/Icon";
import type {
  QuickNavAccountMenu,
  QuickNavIdentity,
} from "@editor/contexts/QuickNavHostContext";
import "@editor/components/shared/quickNav/QuickNavRailAccount.css";

export interface QuickNavRailAccountProps {
  /** Opens the settings page on its first section. */
  onOpenSettings: () => void;
  /** Navigates to one of the menu's shortcut targets. */
  onOpenShortcut: (to: string) => void;
  /** Unused in offline PufferFish PDF build. */
  resolveMenu?: () => QuickNavAccountMenu | undefined;
  /** Unused in offline PufferFish PDF build. */
  identity: QuickNavIdentity | null;
  /** Drawn as the current destination while the settings page is open. */
  active?: boolean;
}

/**
 * Offline PufferFish PDF build: replaces the Stirling account/sign-in avatar
 * with a direct Settings button so there is no login UI anywhere in the rail.
 */
export function QuickNavRailAccount({
  onOpenSettings,
  active = false,
}: QuickNavRailAccountProps) {
  const { t } = useTranslation();
  const label = t("settings.title", "Cài đặt");

  return (
    <div className="quick-nav-rail-account" data-active={active || undefined}>
      <Tooltip content={label} position="right" arrow>
        <button
          type="button"
          className="quick-nav-rail-button"
          data-testid="config-button"
          data-tour="config-button"
          aria-label={label}
          aria-current={active ? "page" : undefined}
          onClick={onOpenSettings}
        >
          <Icon name="settings" size="1.15rem" />
        </button>
      </Tooltip>
    </div>
  );
}
