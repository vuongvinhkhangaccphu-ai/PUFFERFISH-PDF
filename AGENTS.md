# AGENTS.md — Hướng dẫn phát triển PufferFish PDF

Tài liệu này định hướng cho AI Agent và lập trình viên khi làm việc trên mã nguồn **PufferFish PDF** (ứng dụng desktop xử lý PDF 100% offline, giao diện Studio Slate, tối ưu cho Tiếng Việt).

---

## 1. Tổng quan kiến trúc

PufferFish PDF gồm 3 lớp chính:

1. **Lớp vỏ Desktop (Rust / Tauri)** — `frontend/src-tauri/`
   - Đóng gói ứng dụng Windows (`PufferFish-PDF.exe`, bộ cài NSIS `PufferFish PDF_1.0.0_x64-setup.exe`).
   - Tự khởi chạy động cơ xử lý PDF cục bộ (`libs/pufferfish-pdf-engine-1.0.0.jar`) bằng JRE 25 nhúng sẵn (`runtime/jre/`) với UTF-8 (`-Dfile.encoding=UTF-8`, `-Dstdout.encoding=UTF-8`, `-Dstderr.encoding=UTF-8`).
   - Dữ liệu & log ứng dụng lưu tại `%APPDATA%\PufferFish-PDF` (bao gồm `runtime-bridge.json` để đồng bộ với MCP Server).
   - **MCP Server (`frontend/src-tauri/mcp/`):** Crate Rust `pufferfish-pdf-mcp` cung cấp 19 tool PDF qua stdio JSON-RPC 2.0, nối vào app đang mở (hoặc tự chạy engine cục bộ ở chế độ ẩn) và hỗ trợ mở live file kết quả trong cửa sổ Desktop.

2. **Lớp Giao diện (React + TypeScript + Vite + Mantine)** — `frontend/src/editor/`
   - **Quy tắc import bắt buộc:** Luôn dùng alias `@editor/*` (hệ thống tự ưu tiên phân giải theo thứ tự `desktop/` → `cloud/` → `proprietary/` → `core/`). Chỉ dùng `@editor-core/*` hoặc `@editor-proprietary/*` khi cần bọc (wrap) trực tiếp component ở tầng dưới.
   - Mọi tùy biến UI/UX của PufferFish PDF đặt tại `frontend/src/editor/desktop/`:
     - `styles/pufferfishTheme.css`: Hệ thống màu **Studio Slate** (chế độ Tối & Sáng, điểm nhấn xanh ngọc emerald `#10b981`).
     - `pufferfish/`: Các tính năng độc quyền (Command Palette `Ctrl+K`, Quy trình 1-Click, Bộ Preset Tiếng Việt, So sánh 2 PDF + Ghi chú nhanh, Lịch sử & thống kê tiết kiệm dung lượng).
     - `components/shared/LandingPage.tsx`: Trang chủ PufferFish PDF Studio.
     - `components/layout/TitleBarChrome.tsx`: Thanh tiêu đề desktop giữ đúng lưới 3 cột của `TitleBarStrip`.

3. **Động cơ xử lý PDF (Java 25 / Spring Boot / PDFBox / PDFium)** — `app/`
   - Cung cấp REST API nội bộ trên `127.0.0.1:<cổng động>` chỉ phục vụ tiến trình desktop cục bộ.

---

## 2. Nguyên tắc bắt buộc của sản phẩm

- **100% Offline & Không đăng nhập:** Không bật lại bất kỳ giao diện đăng nhập Cloud, kiểm tra cập nhật ngoài mạng, nút gửi phản hồi hay liên kết tài liệu ngoài nào.
- **Tối ưu Tiếng Việt:**
  - Giao diện mặc định dùng `vi-VN` (`frontend/public/locales/vi-VN/translation.toml`), bố cục luôn giữ trái sang phải (`dir="ltr"`).
  - Các tính năng đóng dấu mờ tiếng Việt render qua Canvas PNG độ phân giải cao (`vietnameseCanvasWatermark.ts`) để đảm bảo không lỗi dấu Unicode trong PDF.
- **Icon & Giao diện:**
  - Không viết thẻ `<svg>` inline trong file `.tsx`; luôn dùng `<Icon name="..." />` từ `@editor/ui/Icon` với tên icon hợp lệ trong `frontend/src/editor/core/icons/icons.ts`.
  - Logo ứng dụng đặt trong `frontend/public/pufferfish/` và icon Windows đặt tại `frontend/src-tauri/icons/windows/app.ico`.
- **Log sạch sẽ:** Không dùng emoji thừa trong log Rust/Java; dùng tiền tố gọn `[app]` / `[engine]` và chỉ ghi sự kiện quan trọng hoặc lỗi thực sự.

---

## 3. Các lệnh thao tác chuẩn (Taskfile)

Chạy từ thư mục gốc dự án bằng `task`:

- `task install` — Cài đặt toàn bộ dependencies cho frontend.
- `task desktop:dev` — Khởi chạy ứng dụng PufferFish PDF ở chế độ phát triển.
- `task desktop:build:dev:windows` — Đóng gói bộ cài đặt Windows `.exe` (NSIS).
- `task desktop:mcp:build` — Biên dịch MCP Server (`pufferfish-pdf-mcp.exe`).
- `task desktop:mcp:test` — Chạy unit test cho MCP Server.
- `task frontend:check` — Chạy kiểm tra lint, typecheck và test cho frontend.
- `task desktop:check` — Chạy Clippy và test Cargo cho Tauri Rust.
- `task desktop:jlink:clean` — Dọn bộ JRE nhúng cũ khi đổi phiên bản JDK.
- `task clean` — Dọn toàn bộ sản phẩm build tạm.
