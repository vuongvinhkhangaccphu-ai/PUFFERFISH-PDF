import { BASE_PATH } from "@editor/constants/app";

interface BrandMarkProps {
  /** Height of the mark (CSS length). */
  height?: string;
  className?: string;
}

/** PufferFish PDF pixel-art logo mark. */
export function BrandMark({ height = "1.75rem", className }: BrandMarkProps) {
  const src = `${BASE_PATH}/pufferfish/logo-192.png`;
  return (
    <img
      src={src}
      alt="PufferFish PDF"
      title="PufferFish PDF"
      className={`pf-logo-img${className ? ` ${className}` : ""}`}
      style={{ height, width: height }}
    />
  );
}
