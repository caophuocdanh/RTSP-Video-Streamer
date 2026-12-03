# RTSP Video Streamer (Windows)

Ứng dụng desktop thuần Windows (viết bằng **Rust + Win32 API**) giúp biến một hoặc nhiều file video trên máy thành luồng **RTSP** (Real-Time Streaming Protocol) để phát nội bộ (`Local`) hoặc trong mạng nội bộ (`LAN`), hỗ trợ đổi port linh hoạt và xác thực bằng `username` / `password`.

![Giao diện chính RTSP Video Streamer](docs/images/01-main-ready.png)

---

## Tính năng chính

- **Giao diện thuần Windows (Win32 + Common Controls v6)**: Nhẹ (~568 KB), khởi động tức thì, hỗ trợ DPI cao (`PerMonitorV2`) và điều hướng phím `Tab`.
- **Chọn 1 hoặc nhiều video**: Hỗ trợ nút **Thêm video...**, kéo-thả trực tiếp file vào cửa sổ, hoặc mở kèm tham số file (`rtsp-streamer.exe video.mp4`).
- **Tự động nhận diện codec & chuyển mã H.264**: Dùng `ffprobe` kiểm tra video khi thêm vào danh sách; nếu video chưa phải H.264 (ví dụ `AV1`, `HEVC`, `VP9`...) sẽ tự động transcode sang `H.264 + AAC` bằng `ffmpeg` (`libx264 -preset veryfast -tune zerolatency`). Nếu đã là H.264 có thể giữ nguyên (`copy`) để tiết kiệm CPU.
- **Lặp vô hạn & Chuyển video trực tiếp**: Hỗ trợ lặp danh sách phát vô hạn (`Loop`), sắp xếp thứ tự (`Lên` / `Xuống`), và chuyển ngay sang video khác (`Phát ngay` hoặc nhấp đúp dòng) khi đang stream.
- **Đổi port & Xác thực tài khoản**: Tùy chỉnh `Local Port` (mặc định `8554`), `Stream Path` (mặc định `live`), `Username` và `Password` (ẩn/hiện hoặc tạo ngẫu nhiên).
- **Nhật ký hoạt động trực tiếp**: Theo dõi trạng thái tiến trình `MediaMTX` và `FFmpeg` ngay trong ứng dụng.

---

## Yêu cầu hệ thống

- Hệ điều hành: **Windows 10 / Windows 11 (x64)**.
- Các công cụ phụ trợ (đã tìm tự động):
  - `ffmpeg.exe` và `ffprobe.exe` (tìm trong thư mục ứng dụng, `bin/`, `C:\ffmpeg\`, `C:\ffmpeg\bin\`, hoặc `PATH`).
  - `mediamtx.exe` (đặt tại `bin/mediamtx.exe`, cạnh file `.exe`, hoặc trong `PATH`; nếu clone mới từ GitHub có thể cài nhanh bằng `winget install bluenviron.mediamtx` hoặc tải từ [MediaMTX Releases](https://github.com/bluenviron/mediamtx/releases)).
- Nếu tự build từ mã nguồn: **Rust toolchain** (`cargo`, `rustc` bản MSVC).

---

## Chạy trực tiếp không cần build (Portable)

Nếu chỉ muốn chạy luôn hoặc copy sang máy Windows khác mà **không cần cài Rust/FFmpeg**:

1. Copy toàn bộ thư mục **`dist\`** (hoặc chạy trực tiếp `dist\rtsp-streamer.exe`). Thư mục `dist\` đã đóng gói đầy đủ:
   - `dist\rtsp-streamer.exe`
   - `dist\bin\mediamtx.exe`
   - `dist\bin\ffmpeg.exe`
   - `dist\bin\ffprobe.exe`
2. Nhấp đúp `rtsp-streamer.exe` là chạy ngay.

*(Nếu tự đóng gói lại thư mục `dist\`, chạy lệnh `powershell -ExecutionPolicy Bypass -File .\package.ps1`.)*

---

## Các lệnh Build & Kiểm thử (từ mã nguồn)

```powershell
# Build bản Release (tối ưu, nhẹ, không hiện cửa sổ console)
cargo build --release

# Build bản Debug (nhanh khi phát triển, có console)
cargo build

# Vừa build vừa chạy ngay bản Release
cargo run --release

# Đóng gói đầy đủ vào thư mục dist\ để copy sang máy khác
powershell -ExecutionPolicy Bypass -File .\package.ps1

# Chạy unit tests
cargo test

# Chạy E2E test kiểm tra stream RTSP thực tế với D:\rtsp\rtsp.mp4
cargo test e2e_rtsp_stream_auth_and_port_change -- --ignored --nocapture
```

File thực thi sau khi build nằm tại:
`target\release\rtsp-streamer.exe` (tự động nhận diện `bin\mediamtx.exe`, `ffmpeg.exe`, `ffprobe.exe` cạnh nó hoặc trong thư mục cha).

---

## Hướng dẫn sử dụng chi tiết

### Bước 1: Mở ứng dụng và thêm video

Chạy `target\release\rtsp-streamer.exe`, sau đó thêm video bằng một trong 3 cách:
1. Bấm nút **Thêm video...** và chọn một hoặc nhiều file (`.mp4`, `.mkv`, `.mov`, `.avi`, `.ts`, `.flv`, `.webm`).
2. Kéo-thả trực tiếp file video từ Windows Explorer vào cửa sổ ứng dụng.
3. Mở từ dòng lệnh kèm đường dẫn video:
   ```powershell
   .\target\release\rtsp-streamer.exe D:\rtsp\rtsp.mp4
   ```

Sau khi thêm, ứng dụng tự phân tích độ phân giải, codec video/audio và chế độ xử lý ở cột **Thông số** (ví dụ `1920x1080 | av1/aac | transcode H.264`).

![Đã nạp video và cấu hình sẵn sàng](docs/images/01-main-ready.png)

Các nút điều khiển danh sách phát:
- **Chọn phát / Phát ngay** (hoặc nhấp đúp vào dòng): Chọn video bắt đầu phát, hoặc chuyển ngay sang video đó khi luồng đang chạy.
- **Lên / Xuống**: Thay đổi thứ tự phát trong danh sách.
- **Xóa / Xóa hết**: Gỡ video khỏi danh sách.
- **Lặp vô hạn (Loop)**: Bật để tự động lặp lại video (hoặc phát xoay vòng cả danh sách).
- **Luôn transcode sang H.264**: Tùy chọn ép mã hóa lại H.264 kể cả khi file gốc đã dùng H.264.

---

### Bước 2: Cấu hình Port, Path và Tài khoản RTSP

Trong khung **Cấu hình RTSP Local & Xác thực**:
- **Local Port**: Nhập cổng RTSP mong muốn (từ `1` đến `65535`, mặc định `8554`). Nếu cần đổi port khác (ví dụ `9554`), nhập số mới trước khi bấm bắt đầu.
- **Stream Path**: Tên đường dẫn cuối của URL RTSP (mặc định `live`).
- **Username / Password**: Tài khoản yêu cầu khi client kết nối vào luồng RTSP.
  - Bấm **Ẩn / Hiện** để che hoặc xem mật khẩu.
  - Bấm **Ngẫu nhiên** để sinh mật khẩu mới gồm 8 ký tự.
  - *(Nếu để trống `Username`, luồng sẽ cho phép truy cập không cần mật khẩu.)*
- **Chỉ dùng RTSP qua TCP**: Khuyên giữ chọn (mặc định) để tránh mất gói UDP và tương thích tốt với hầu hết trình phát.

> Ngay khi thay đổi Port, Path, Username hoặc Password, hai ô **Local URL** và **LAN URL** bên dưới sẽ tự động cập nhật theo thời gian thực.

---

### Bước 3: Bắt đầu Stream, sao chép link & xem Nhật ký

1. Bấm nút **Bắt đầu Stream**.
2. Đợi khoảng 1–2 giây để `MediaMTX` và `FFmpeg` khởi tạo; dòng trạng thái chuyển sang màu xanh **`Trạng thái: Đang phát: <tên_file>`** và cột trạng thái trong bảng chuyển thành **`Đang phát`**.
3. Bấm **Sao chép** bên cạnh:
   - **Local URL** (`rtsp://user:pass@127.0.0.1:<port>/<path>`) để xem ngay trên cùng máy tính.
   - **LAN URL** (`rtsp://user:pass@<IP_LAN>:<port>/<path>`) để xem từ điện thoại hoặc máy tính khác trong cùng mạng Wi-Fi/LAN.
4. Bấm **Xem nhật ký** ở khung dưới cùng để theo dõi log kết nối từ `MediaMTX` và `FFmpeg` (bấm **Ẩn nhật ký** để thu gọn lại, hoặc **Xóa log** để làm sạch).

![Trạng thái đang phát luồng RTSP và khung nhật ký hoạt động](docs/images/02-streaming-log.png)

5. Khi muốn dừng phát hoặc đổi cấu hình `Port` / `Username` / `Password`, bấm **Dừng Stream**.

---

### Bước 4: Xem luồng RTSP trên trình phát

#### Dùng FFplay (trong bộ FFmpeg)
```powershell
ffplay -rtsp_transport tcp rtsp://admin:<mat_khau>@127.0.0.1:8554/live
```

#### Dùng VLC Media Player
1. Mở VLC -> **Media** -> **Open Network Stream...** (`Ctrl + N`).
2. Dán đường dẫn **Local URL** hoặc **LAN URL** vừa sao chép.
3. Bấm **Play**.

---

## Xử lý sự cố thường gặp

- **Lỗi `Port XXXX đang bị chiếm`**: Đổi sang số port khác (ví dụ `8555`, `9554`) hoặc tắt ứng dụng đang giữ port đó.
- **Máy khác trong LAN không xem được `LAN URL`**:
  - Kiểm tra hai máy có đang dùng chung mạng Wi-Fi/LAN không.
  - Khi Windows Defender Firewall hiện thông báo hỏi quyền mạng cho `mediamtx.exe`, hãy chọn **Allow access** cho mạng Private.
- **Lỗi không tìm thấy `mediamtx.exe` hoặc `ffmpeg.exe`**: Kiểm tra lại `bin\mediamtx.exe` và đường dẫn `ffmpeg.exe` / `ffprobe.exe` trong `PATH` hoặc `C:\ffmpeg\`.
