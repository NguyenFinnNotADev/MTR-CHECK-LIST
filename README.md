<p align="center">
  <img src="public/logo.png" width="128" height="128" alt="MTR Check list logo" style="image-rendering: pixelated">
</p>

<h1 align="center">MTR Check list by NguyenFinn</h1>

<p align="center">
  Checklist nguyên liệu Minecraft từ file <b>Material List</b> của Litematica.<br>
  Viết bằng Rust · nhẹ · offline · không cần cài đặt · Windows 10/11 64-bit
</p>

<p align="center"><a href="#english">English below ↓</a></p>

## Tính năng

- **Đọc file Litematica** `material_list_*.txt`, hiện icon và tên item như trong game (Anh, Việt hoặc song song).
- **Theo dõi tiến độ**: Chưa có → Đang thu thập → Đã đủ. Nhập số đã gom, app tự chuyển trạng thái. Lỡ tay thì Ctrl+Z.
- **Chia nhóm rõ ràng**: đã có farm, chưa xây farm, không farm được; item họ hàng nằm chung nhóm.
- **Nguyên liệu thô** cho từng item và cả nhóm, có quy đổi stack / shulker.
- **Nhiều công trình, nhiều map**: đánh dấu farm đã có, ghi chú theo map, gợi ý nên xây farm nào trước.
- **Cửa sổ nhỏ** luôn nổi trên cùng, chỉnh được độ trong suốt.
- **5 giao diện**: Sáng, Tối, Minecraft sáng, Minecraft tối, Liquid Glass.
- **Nốt "!"** trong app: bấm vào để biết mục đó là gì.

## Nhẹ

Đo với công trình 52.349 khối, 198 loại nguyên liệu:

| | Tắt animation | Bật animation |
|---|---|---|
| RAM, tuỳ giao diện | khoảng 30–70 MB | khoảng 40–95 MB |

Mở app trong khoảng 0,1 giây, để yên thì gần như không dùng CPU. Riêng Liquid Glass tốn nhiều CPU lúc đang cuộn danh sách.

## Cách dùng

1. Tải file `.zip` ở [Releases](../../releases) và giải nén.
2. Trong game: Litematica → **Material List** → **Write to file**.
3. Mở `MTR Check list.exe` → **Chọn file Litematica…**
4. Bấm vào item và nhập số đã gom.

Dữ liệu nằm trong thư mục `data` cạnh file exe. Lên từ bản cũ thì chép thư mục `data` cũ vào cạnh exe mới.

## Build từ mã nguồn

Cần Rust (MSVC) và Visual Studio Build Tools 2022.

```powershell
cd native
cargo test
cargo build --release
```

App và bộ test cần thư mục `database` và `icons`, đặt ở thư mục cha của repo. Lấy sẵn trong file zip, hoặc dựng lại từ file jar Minecraft trên máy bạn (cần Node.js 20+):

```powershell
npm install
node scripts/prepare-assets.mjs
npm run data
```

## Pháp lý

Mã nguồn theo giấy phép [MIT](LICENSE). Dự án cá nhân, **không liên kết với Mojang hay Microsoft**. Minecraft, tên item và texture là tài sản của Mojang AB. Litematica là mod của maruohon.

---

<a id="english"></a>

## English

**MTR Check list** turns a Litematica `material_list_*.txt` into a visual checklist. It is a small, offline, portable Windows app written in Rust.

- Track each item: *Missing → Collecting → Done*, with undo.
- Raw materials with stack and shulker conversion.
- Several projects and maps, farm tracking and an always-on-top mini window.
- 5 themes; item names in English, Vietnamese or both.

**Use:** download the zip from [Releases](../../releases) and unzip it. In game, use Litematica → Material List → *Write to file*, then open the file in `MTR Check list.exe`.

**Build:** `cd native`, then `cargo build --release` (Rust MSVC and VS Build Tools 2022).

Not affiliated with Mojang or Microsoft. Minecraft assets belong to Mojang AB.
