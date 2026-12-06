import { BASE_PATH } from "@editor/constants/app";
import { SettingsCard } from "@editor/components/shared/config/SettingsCard";
import {
  BackendThirdPartyLicensesSection,
  FrontendThirdPartyLicensesSection,
} from "@editor/components/shared/config/configSections/ThirdPartyLicensesSection";
import "@editor/components/shared/config/configSections/AboutSection.css";

export interface AboutSectionProps {
  isAdmin: boolean;
  onRequestClose: () => void;
}

/** Clean PufferFish PDF About page without Stirling links or tours. */
export default function AboutSection(_props: AboutSectionProps) {
  return (
    <div className="settings-section-container">
      <div className="about-section">
        <SettingsCard
          id="pufferfish-about"
          title="PufferFish PDF"
          description="Ứng dụng xử lý tài liệu PDF 100% offline trên máy tính, tối ưu riêng cho Tiếng Việt."
        >
          <div style={{ display: "flex", alignItems: "center", gap: 16 }}>
            <img
              src={`${BASE_PATH}/pufferfish/logo-full.png`}
              alt="PufferFish PDF"
              className="pf-logo-img"
              style={{ width: 64, height: 64, flexShrink: 0 }}
            />
            <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
              <div style={{ fontWeight: 700, fontSize: 15, color: "var(--c-text)" }}>
                PufferFish PDF — Phiên bản 1.0.0
              </div>
              <div style={{ fontSize: 12.5, color: "var(--c-text-muted)" }}>
                Chế độ chạy: Cục bộ (100% Offline) · Không thu thập dữ liệu · Không yêu cầu đăng nhập
              </div>
            </div>
          </div>
        </SettingsCard>

        <SettingsCard
          id="frontendThirdPartyLicenses"
          title="Giấy phép thư viện giao diện"
          description="Các thư viện mã nguồn mở được đóng gói trong giao diện ứng dụng."
          defaultCollapsed
          lazy
        >
          <FrontendThirdPartyLicensesSection />
        </SettingsCard>

        <SettingsCard
          id="backendThirdPartyLicenses"
          title="Giấy phép thư viện xử lý PDF"
          description="Các thư viện mã nguồn mở được đóng gói trong bộ máy xử lý PDF cục bộ."
          defaultCollapsed
          lazy
        >
          <BackendThirdPartyLicensesSection />
        </SettingsCard>
      </div>
    </div>
  );
}
