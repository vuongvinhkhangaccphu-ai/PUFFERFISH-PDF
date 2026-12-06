import React from "react";

interface WordmarkProps extends React.HTMLAttributes<HTMLSpanElement> {
  alt?: string;
  muted?: boolean;
}

export function Wordmark({
  alt = "PufferFish PDF",
  muted = false,
  style,
  className,
  ...props
}: WordmarkProps) {
  return (
    <span
      aria-label={alt}
      className={`pf-wordmark${className ? ` ${className}` : ""}`}
      style={{
        fontSize: "1.02rem",
        opacity: muted ? 0.72 : 1,
        ...style,
      }}
      {...props}
    >
      <span>PufferFish</span>
      <span className="pf-wordmark__badge">PDF</span>
    </span>
  );
}
