import type { CSSProperties } from "react";
import { BASE_PATH } from "@editor/constants/app";
import "@editor/ui/Logo.css";

/** iconOnly = mark; textOnly = "PufferFish PDF" wordmark; iconAndText = both. */
export type LogoVariant = "iconOnly" | "iconAndText" | "textOnly";

interface LogoProps {
  variant?: LogoVariant;
  orientation?: "horizontal" | "vertical";
  iconHeight?: string;
  textHeight?: string;
  gap?: string;
  className?: string;
  style?: CSSProperties;
  alt?: string;
}

export function Logo({
  variant = "iconAndText",
  orientation = "horizontal",
  iconHeight = "1.75rem",
  textHeight = "1rem",
  gap = "0.55rem",
  className,
  style,
  alt = "PufferFish PDF",
}: LogoProps) {
  const showIcon = variant === "iconOnly" || variant === "iconAndText";
  const showText = variant === "textOnly" || variant === "iconAndText";

  const cls = [
    "sui-logo",
    orientation === "vertical" ? "sui-logo--vertical" : "",
    className ?? "",
  ]
    .filter(Boolean)
    .join(" ");

  const layoutStyle: CSSProperties = {
    display: orientation === "vertical" ? "flex" : "inline-flex",
    flexDirection: orientation === "vertical" ? "column" : "row",
    alignItems: "center",
    gap,
  };

  return (
    <span className={cls} style={{ ...layoutStyle, ...style }}>
      {showIcon && (
        <img
          src={`${BASE_PATH}/pufferfish/logo-192.png`}
          alt={showText ? "" : alt}
          className="pf-logo-img"
          style={{ height: iconHeight, width: iconHeight }}
        />
      )}
      {showText && (
        <span
          aria-label={alt}
          className="pf-wordmark"
          style={{ fontSize: textHeight }}
        >
          <span>PufferFish</span>
          <span className="pf-wordmark__badge">PDF</span>
        </span>
      )}
    </span>
  );
}
