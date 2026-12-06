/** Desktop's opening slide, shadowing core's web one. Mirrors the SaaS
 *  {@code FreeEditorSlide} minus Policies, which the Processor owns and desktop lacks. */

import { Trans } from "react-i18next";
import { SlideConfig } from "@editor/types/types";
import { UNIFIED_LIGHT_BACKGROUND } from "@editor/components/onboarding/slides/unifiedBackgroundConfig";
import styles from "@editor/components/onboarding/slides/WelcomeSlide.module.css";

const WelcomeSlideTitle = () => (
  <Trans
    i18nKey="onboarding.pufferfishWelcome.title"
    components={{ product: <span className={styles.productWord} /> }}
    defaults="Chào mừng đến với <product>PufferFish PDF</product>"
  />
);

const WelcomeSlideBody = () => (
  <span>
    <span className={styles.lead}>
      <Trans
        i18nKey="onboarding.pufferfishWelcome.body"
        components={{ strong: <strong /> }}
        defaults="Ứng dụng chỉnh sửa, chuyển đổi và xử lý tài liệu PDF <strong>100% offline</strong> ngay trên máy tính của bạn."
      />
    </span>
    <span className={styles.line}>
      <Trans
        i18nKey="onboarding.pufferfishWelcome.freeLine"
        components={{ free: <strong className={styles.highlight} /> }}
        defaults="Toàn bộ tài liệu được xử lý <free>riêng tư & cục bộ</free>."
      />
    </span>
  </span>
);

export default function WelcomeSlide(): SlideConfig {
  return {
    key: "welcome",
    title: <WelcomeSlideTitle />,
    body: <WelcomeSlideBody />,
    // Unread by the shared slide shell, which draws its own hero panel; the shared
    // default satisfies SlideConfig without this file naming a colour.
    background: UNIFIED_LIGHT_BACKGROUND,
  };
}
