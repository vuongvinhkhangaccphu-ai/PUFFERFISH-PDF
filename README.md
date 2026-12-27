<div align="center">
  <img src="frontend/public/pufferfish/logo-full.png" alt="PufferFish PDF" width="140" />

  # PufferFish PDF

  **Ứng dụng desktop xử lý, chỉnh sửa và chuyển đổi tài liệu PDF 100% offline trên Windows — giao diện Studio Slate, tối ưu chuyên biệt cho Tiếng Việt.**

  <br />

  <a href="https://github.com/vuongvinhkhangaccphu-ai/PUFFERFISH-PDF/releases/latest/download/PufferFish-PDF-Setup.exe">
    <img src="https://img.shields.io/badge/T%E1%BA%A3i%20v%E1%BB%81%20cho%20Windows%20(.exe)-10b981?style=for-the-badge&logo=windows&logoColor=white" alt="Tải PufferFish PDF cho Windows (.exe)" height="44" />
  </a>

  <br />
  <sub>
    Phiên bản mới nhất · Windows 10/11 (64-bit) · 100% Offline · Không cần cài Java ·
    <a href="https://github.com/vuongvinhkhangaccphu-ai/PUFFERFISH-PDF/releases/latest">Xem tất cả bản phát hành</a>
  </sub>
</div>

---

## Tính năng nổi bật

- **100% cục bộ & riêng tư:** Toàn bộ tài liệu được xử lý trực tiếp trên máy tính của bạn, không tải lên máy chủ ngoài, không yêu cầu đăng nhập, không thu thập dữ liệu.
- **Hơn 50 công cụ PDF đầy đủ:**
  - Đọc, chú thích, chỉnh sửa trực tiếp văn bản/hình ảnh trong PDF.
  - Ghép (Merge), tách (Split), xoay, cắt (Crop), sắp xếp lại và trích xuất trang.
  - Nén giảm dung lượng, chuyển đổi PDF ↔ Ảnh / Word / Excel / HTML / Markdown, OCR nhận diện văn bản.
  - Ký tài liệu, đặt/gỡ mật khẩu, làm sạch metadata, che thông tin nhạy cảm (Redact), chuẩn hóa lưu trữ PDF/A.
- **Tính năng độc quyền PufferFish Studio:**
  - **Tìm kiếm nhanh (`Ctrl + K`):** Hỗ trợ gõ tiếng Việt không dấu (ví dụ: `gop`, `nen`, `tach`, `so sanh`, `watermark`) để mở ngay bất kỳ công cụ nào.
  - **Quy trình 1-Click (Quick Recipes):** Chạy nối tiếp nhiều bước tự động (*Gộp PDF + Đánh số trang VN*, *Nén tối ưu + Đóng dấu bảo mật*, *Ảnh → PDF gọn nhẹ*, *Nén nhanh giữ nét chữ Tiếng Việt*).
  - **Bộ Preset Tiếng Việt chuẩn:** Render dấu mờ Tiếng Việt qua ảnh PNG độ phân giải cao (đảm bảo **không bao giờ lỗi dấu**), đánh số trang `Trang {n} / {total}`, 3 mức nén tối ưu tài liệu scan Tiếng Việt.
  - **So sánh & Xem 2 PDF song song (Split View) + Ghi chú nhanh:** Mở đối chiếu 2 tài liệu PDF cạnh nhau kèm ghi chú tự động lưu cục bộ theo từng tệp.
  - **Thống kê & Lịch sử xử lý:** Theo dõi số tác vụ, tổng dung lượng (MB / %) đã tiết kiệm sau khi nén.

---

## Kiến trúc dự án

| Thành phần | Thư mục | Vai trò |
| :--- | :--- | :--- |
| **Desktop Shell (Rust / Tauri)** | `frontend/src-tauri/` | Tạo cửa sổ Windows native, đóng gói bộ cài `.exe` (NSIS), quản lý tiến trình PDF Engine cục bộ và bridge cho MCP. |
| **MCP Server (Rust stdio)** | `frontend/src-tauri/mcp/` | Máy chủ MCP `pufferfish-pdf-mcp` cho phép AI Agent trực tiếp đọc, gộp, tách, nén, đóng dấu tiếng Việt, bảo mật, chuyển đổi PDF và mở live trên cửa sổ Desktop App. |
| **Giao diện (React / TypeScript / Vite)** | `frontend/src/editor/desktop/` | Giao diện Studio Slate, trang chủ PufferFish Studio, `Ctrl+K`, Quy trình 1-Click, Preset Tiếng Việt, Split View & Lịch sử. |
| **Bộ máy xử lý PDF (Java 25)** | `app/` | Động cơ xử lý PDF cục bộ (PDFBox, PDFium), được đóng gói kèm JRE 25 thu gọn (`jlink`) nên người dùng không cần cài Java. |

---

## Yêu cầu môi trường phát triển (Windows)

- **Node.js** (v20+)
- **Rust & Cargo** (`winget install Rustlang.Rustup` + Visual Studio C++ Build Tools)
- **JDK 25** (`winget install EclipseAdoptium.Temurin.25.JDK`, trỏ `JAVA_HOME` tới JDK 25)
- **Taskfile** (`winget install Task.Task`)

---

## Hướng dẫn chạy & đóng gói `.exe`

Chạy các lệnh sau bằng **PowerShell** tại thư mục gốc dự án:

```powershell
# 1. Cài đặt thư viện giao diện (chỉ cần chạy lần đầu)
task install

# 2. Chạy ứng dụng desktop ở chế độ phát triển (tự hot-reload giao diện)
task desktop:dev

# 3. Đóng gói bộ cài đặt Windows hoàn chỉnh (.exe NSIS)
task desktop:build:dev:windows
```

### Vị trí file cài đặt sau khi build

File cài đặt hoàn chỉnh (tự tạo shortcut Desktop, Start Menu và hỗ trợ gỡ cài đặt Windows) nằm tại:

```text
frontend\src-tauri\target\release\bundle\nsis\PufferFish PDF_1.0.0_x64-setup.exe
```

---

## Tích hợp MCP Server (`pufferfish-pdf-mcp`)

PufferFish PDF đi kèm máy chủ **MCP (Model Context Protocol)** viết bằng Rust, chạy 100% offline:
- Tự động nối vào ứng dụng **PufferFish PDF** đang mở qua `%APPDATA%\PufferFish-PDF\runtime-bridge.json` (xử lý tức thì và hỗ trợ mở live kết quả trên giao diện Desktop bằng `open_in_pufferfish_pdf`).
- Nếu chưa mở Desktop App, MCP tự tìm JRE + `pufferfish-pdf-engine-*.jar` và khởi chạy động cơ PDF ở chế độ ẩn rồi tự dọn tiến trình khi thoát.
- Hỗ trợ 19 tool thực chiến: `get_engine_status`, `inspect_pdf`, `extract_text`, `merge_pdfs`, `extract_or_rearrange_pages`, `split_pdf`, `remove_pages`, `rotate_pdf`, `compress_pdf`, `remove_blank_pages`, `add_watermark` (render PNG Unicode Tiếng Việt không lỗi dấu), `add_page_numbers`, `protect_pdf`, `unlock_pdf`, `update_metadata`, `convert_pdf_to_images`, `convert_images_to_pdf`, `convert_markdown_to_pdf`, `open_in_pufferfish_pdf`.

### Biên dịch & Khai báo vào `mcp_config.json`

```powershell
# Biên dịch binary release (~4 MB)
task desktop:mcp:build
```

Binary sau khi build nằm tại `frontend\src-tauri\mcp\target\release\pufferfish-pdf-mcp.exe`. Thêm vào cấu hình MCP (Antigravity / Claude Desktop / Cursor):

```json
{
  "mcpServers": {
    "pufferfish-pdf": {
      "command": "D:\\PUFFER-PDF\\frontend\\src-tauri\\mcp\\target\\release\\pufferfish-pdf-mcp.exe",
      "env": {
        "PUFFERFISH_PDF_RESOURCE_DIR": "D:\\PUFFER-PDF\\frontend\\src-tauri"
      }
    }
  }
}
```

---

## Các lệnh thường dùng khác

- `task --list` — Xem toàn bộ danh sách tác vụ.
- `task frontend:check` — Kiểm tra lint, kiểu TypeScript và unit test của frontend.
- `task desktop:check` — Kiểm tra lint (Clippy) và test của lớp Tauri Rust.
- `task desktop:jlink:clean` — Dọn bản JRE nhúng cũ khi cần build lại từ đầu.
- `task clean` — Dọn toàn bộ sản phẩm build tạm.
