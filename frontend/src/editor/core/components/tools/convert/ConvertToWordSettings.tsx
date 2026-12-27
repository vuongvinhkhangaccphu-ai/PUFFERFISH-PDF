import { Select, Stack, Text } from "@mantine/core";
import { useTranslation } from "react-i18next";
import { ConvertParameters } from "@editor/hooks/tools/convert/useConvertParameters";
import { Z_INDEX_AUTOMATE_DROPDOWN } from "@editor/styles/zIndex";
import { infoLabelProps } from "@editor/components/tools/shared/infoLabel";

type WordLayoutMode = "exact" | "word_com" | "flow" | "exact_image";

interface ConvertToWordSettingsProps {
  parameters: ConvertParameters;
  onParameterChange: <K extends keyof ConvertParameters>(
    key: K,
    value: ConvertParameters[K],
  ) => void;
  disabled?: boolean;
}

const ConvertToWordSettings = ({
  parameters,
  onParameterChange,
  disabled = false,
}: ConvertToWordSettingsProps) => {
  const { t } = useTranslation();

  const layoutMode: WordLayoutMode =
    parameters.wordOptions?.layoutMode ?? "exact";

  const handleLayoutModeChange = (value: string | null) => {
    if (
      value === "exact" ||
      value === "word_com" ||
      value === "flow" ||
      value === "exact_image"
    ) {
      onParameterChange("wordOptions", { layoutMode: value });
    }
  };

  const hintByMode: Record<WordLayoutMode, string> = {
    exact: t(
      "convert.wordOptions.hintExact",
      "Giữ đúng 1:1 kích thước trang, bảng biểu và công thức toán trên lớp nền; văn bản đặt đúng tọa độ gốc để chỉnh sửa mà không bị nhảy trang.",
    ),
    word_com: t(
      "convert.wordOptions.hintWordCom",
      "Sử dụng trực tiếp Microsoft Word cài sẵn trên Windows (100% offline) để tái tạo đoạn văn tự chảy dòng mượt và giữ bố cục tốt nhất.",
    ),
    flow: t(
      "convert.wordOptions.hintFlow",
      "Chuyển đổi nhanh sang đoạn văn chuẩn dễ chỉnh sửa dài; phù hợp tài liệu ít bảng biểu hoặc công thức phức tạp.",
    ),
    exact_image: t(
      "convert.wordOptions.hintExactImage",
      "Khóa từng trang PDF thành ảnh 220 DPI khớp khít 100% trang Word — tuyệt đối không lệch 1 pixel (không chỉnh chữ trực tiếp).",
    ),
  };

  return (
    <Stack gap="xs" data-testid="word-settings">
      <Select
        {...infoLabelProps(
          t("convert.wordOptions.layoutMode", "Chế độ giữ bố cục Word"),
          t(
            "convert.wordOptions.layoutModeDesc",
            "Chọn cách tái tạo trang khi chuyển từ PDF sang DOCX để tránh nhảy dòng hoặc nhảy trang.",
          ),
        )}
        value={layoutMode}
        onChange={handleLayoutModeChange}
        disabled={disabled}
        data={[
          {
            value: "exact",
            label: t(
              "convert.wordOptions.modeExact",
              "Giữ nguyên bố cục — Chống nhảy trang (Khuyên dùng)",
            ),
          },
          {
            value: "word_com",
            label: t(
              "convert.wordOptions.modeWordCom",
              "Microsoft Word Engine cục bộ (Windows)",
            ),
          },
          {
            value: "flow",
            label: t(
              "convert.wordOptions.modeFlow",
              "Chảy dòng tiêu chuẩn (Nhanh)",
            ),
          },
          {
            value: "exact_image",
            label: t(
              "convert.wordOptions.modeExactImage",
              "Khóa nguyên bản 100% (Ảnh từng trang)",
            ),
          },
        ]}
        comboboxProps={{
          withinPortal: true,
          zIndex: Z_INDEX_AUTOMATE_DROPDOWN,
        }}
      />
      <Text size="xs" c="dimmed">
        {hintByMode[layoutMode]}
      </Text>
    </Stack>
  );
};

export default ConvertToWordSettings;
