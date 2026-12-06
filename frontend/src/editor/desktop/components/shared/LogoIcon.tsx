import React from "react";
import { BASE_PATH } from "@editor/constants/app";

interface LogoIconProps extends React.ImgHTMLAttributes<HTMLImageElement> {
  alt?: string;
}

export function LogoIcon({
  alt = "PufferFish PDF",
  className,
  ...props
}: LogoIconProps) {
  return (
    <img
      src={`${BASE_PATH}/pufferfish/logo-192.png`}
      alt={alt}
      className={`pf-logo-img${className ? ` ${className}` : ""}`}
      {...props}
    />
  );
}
