import React from "react";
import { Stack } from "@mantine/core";
import PreferencesSection, {
  type PreferencesSectionProps,
} from "@editor-core/components/shared/config/configSections/preferences/PreferencesSection";
import { DefaultAppSettings } from "@editor/components/shared/config/configSections/DefaultAppSettings";

/**
 * Desktop Preferences page for PufferFish PDF: local editor defaults and
 * default PDF handler only, with Stirling software-update UI removed.
 */
const GeneralSection: React.FC<PreferencesSectionProps> = ({
  editorDefaultsSlot,
  ...props
}) => {
  return (
    <Stack gap="lg">
      <PreferencesSection
        {...props}
        hideUpdateSection={true}
        editorDefaultsSlot={
          <>
            {editorDefaultsSlot}
            <DefaultAppSettings />
          </>
        }
      />
    </Stack>
  );
};

export default GeneralSection;
