# Hướng dẫn sử dụng UMMP

UMMP tạo thư mục đầu ra riêng khi port mã nguồn hoặc migrate modpack. Hãy sao lưu dự án, đọc báo cáo và review thay đổi trước khi build. Lệnh chạy thành công không đồng nghĩa mod chắc chắn tương thích trong game.

## 1. Cài đặt

### Windows x64
1. Tải ZIP hoặc MSI Windows từ [GitHub Releases](https://github.com/intorbmn/Universal-Minecraft-Mod-Porter/releases).
2. Giải nén ZIP hoặc chạy MSI. CLI là ummp.exe.
3. Mở PowerShell:

~~~powershell
C:/tools/ummp/ummp.exe --version
C:/tools/ummp/ummp.exe --help
~~~

Bản release candidate chưa ký số, SmartScreen có thể cảnh báo. Hãy kiểm tra checksum và chỉ chạy bản build đáng tin cậy.

### Linux x64 / macOS ARM64
Tải archive tar.gz đúng nền tảng, kiểm tra checksum, giải nén rồi chạy ./ummp --version. Có thể thêm thư mục binary vào PATH.

### Kết nối Claude Code qua MCP
Đăng ký CLI đã giải nén:

~~~powershell
claude mcp add ummp -- C:/tools/ummp/ummp.exe mcp
claude mcp list
~~~

MCP dùng stdio. Hãy để MCP client quản lý tiến trình, không mở nó thành dịch vụ mạng.

## 2. Port mã nguồn mod

UMMP port thư mục mã nguồn hoặc ZIP chứa source, không port được JAR đóng nếu không có source. JAR biên dịch vẫn có thể inspect và scan.

~~~sh
ummp analyze ./MyMod
ummp scan ./MyMod
ummp port ./MyMod --to 1.21.1 --loader neoforge
~~~

Có thể thêm --from 1.20.1, --output ./out/MyMod, --zip, --kb mappings.db hoặc --mappings mappings.json. Dùng ummp port --help để xem đủ tùy chọn.

Mở UMMP_REPORT.md trong thư mục đầu ra. Xử lý mục manual và review từng file thay đổi trước khi build. Chuyển đổi loader hiện chủ yếu mang tính cấu trúc; một số API riêng vẫn cần sửa thủ công.

## 3. Kiểm tra và migrate modpack

Kiểm tra, không ghi file:

~~~sh
ummp pack inspect ./MyPack.mrpack
~~~

Migrate sang Minecraft version và loader đích:

~~~sh
ummp pack migrate ./MyPack.mrpack --to 1.21.1 --loader neoforge --format mrpack,folder
~~~

Thêm --online để tra cứu version trên Modrinth ở chế độ chỉ đọc. Đưa source của mod cần port vào --sources ./mod-sources. UMMP không tải JAR mod; các mục update/replace chưa xử lý sẽ nằm trong báo cáo. Đọc UMMP_PACK_REPORT.md, chú ý risk, dependency thiếu, sai phía client/server và bước thủ công.

## 4. Đọc báo cáo

Kiểm tra version/loader nguồn và đích, file thay đổi và diff, confidence và lý do, cảnh báo và file bị bỏ qua, mục manual, dependency chưa xử lý, risk, kết quả build/test/server nếu có.

Lệnh thành công chỉ xác nhận pipeline đã hoàn thành các bước được định nghĩa, không chứng minh gameplay đúng hoặc mọi API đã được chuyển đổi.

## 5. Backend build

Mặc định UMMP dùng GitHub Actions:

~~~sh
ummp build ./ported-mod --repo TEN_GITHUB_CUA_BAN/ummp-build-sandbox
~~~

Đăng nhập bằng gh auth login và dùng repository do bạn kiểm soát. UMMP tạo branch build và báo cáo build, test, khởi động dedicated server.

Build trên máy hiện tại:

~~~sh
ummp build ./ported-mod --local
~~~

Script build local chạy với quyền user. Ưu tiên GitHub backend với source không đáng tin cậy. Build local mức Medium cần --yes; mức High cần --i-accept-risk. Không bỏ qua refusal nếu chưa hiểu finding và hậu quả.

## 6. Hỗ trợ bằng AI

Thiết lập API key bằng cách nhập ẩn trong terminal:

~~~sh
ummp ai-key set --provider anthropic
ummp ai-key status
ummp ai-assist ./MyMod --from 1.20.1 --to 1.21.1 --loader neoforge --mappings mappings.json
~~~

Đọc từng diff. UMMP chỉ áp dụng thay đổi vượt qua validation và approval, đồng thời tạo checkpoint trước khi ghi. --approve-reviewed chỉ bỏ qua prompt với đề xuất mà review agent đã duyệt, không duyệt đề xuất bị từ chối. AI có thể sai hoặc tạo thay đổi không tương thích.

Để nhận gợi ý từ build/crash log:

~~~sh
ummp ai-debug ./MyMod --log build.log --from 1.20.1 --to 1.21.1 --loader neoforge
~~~

## 7. Rollback và recovery

Khôi phục checkpoint mới nhất sau khi migrate:

~~~sh
ummp rollback ./MyMod
~~~

Nếu migrate bị gián đoạn, dùng session UUID được in ra trước khi lệnh chờ hoàn tất:

~~~sh
ummp recover ./MyMod --session SESSION-UUID
~~~

Phase 13E chỉ hỗ trợ rollback, không tiếp tục/replay migration. Các thư mục bị loại khỏi snapshot như .git, build output và thư mục skip nằm ngoài bảo đảm rollback. Luôn có backup riêng.

## 8. Kiểm tra bản cập nhật

~~~sh
ummp update --check
~~~

Lệnh hiển thị tag và URL release mới hơn, không tự tải hoặc cài đặt. Kiểm tra tự động mặc định tắt. Muốn bật, đặt check_updates = true trong ummp.toml hoặc UMMP_CHECK_UPDATES=true. Khi bật, tối đa một lần mỗi 24 giờ. Lỗi mạng nền được bỏ qua im lặng; không gửi telemetry.

## 9. Xử lý sự cố

### Sai phiên bản Java
Kiểm tra java -version và ./gradlew --version (Windows dùng gradlew.bat --version). Cài JDK phù hợp Minecraft/loader đích, đặt JAVA_HOME và bảo đảm Gradle toolchain trùng khớp. Tham khảo chung: Minecraft 1.18–1.20.4 thường dùng Java 17, 1.20.5 trở lên dùng Java 21; bản cũ hơn có thể cần runtime cũ. Ưu tiên yêu cầu chính xác của loader/dự án.

### Gradle wrapper hoặc build thất bại
Chạy --version của wrapper, kiểm tra file wrapper còn đủ và đọc lỗi compiler/configuration đầu tiên có ý nghĩa. Lưu log trước khi xóa build output. Ưu tiên GitHub build với source không đáng tin cậy vì Gradle script local chạy bằng quyền user.

### Maven Central / HTTP 429
429 là giới hạn tần suất, không nhất thiết là lỗi source. Chờ rồi thử lại, tránh build liên tục và kiểm tra repository mirror hoặc package proxy có xác thực. Không ghi token vào build file hay log.

### Bị từ chối vì risk
Chạy ummp scan PATH, đọc finding và file liên quan. High risk là cổng an toàn, không phải lỗi build. Không bypass chỉ để lệnh chạy thành công. Nếu thực sự chấp nhận rủi ro, chỉ dùng đúng cờ xác nhận được tài liệu hóa và giữ báo cáo.

### Không có source / chỉ có JAR đóng
UMMP có thể inspect và scan JAR, nhưng migrate cần source project. Hãy xin source từ tác giả hoặc để mod ở trạng thái cần xử lý thủ công.

### Không kết nối được GitHub khi update check
Lệnh thủ công hiển thị lỗi. Kiểm tra nền bỏ qua lỗi và không thử lại quá một lần/ngày. Kiểm tra mạng/proxy tới api.github.com; UMMP không cài update ngầm.

## 10. Giới hạn quan trọng

- Chuyển đổi loader mang tính cấu trúc; nhiều API vẫn cần sửa thủ công.
- Kiểm tra server khởi động không thay thế gameplay test.
- Static risk scan không thể chứng minh mod an toàn tuyệt đối.
- JAR đóng không được port và UMMP không tự tải binary mod.
- Recovery chỉ rollback và loại trừ thư mục skip của snapshot.
- Release chưa ký số có thể kích hoạt cảnh báo SmartScreen hoặc Gatekeeper.

## 11. Tạo mod mới
`ummp new` tạo một project mod rỗng build được, cho Forge, NeoForge hoặc Fabric:
Forge 1.12.2 và từ 1.14.4, Fabric từ 1.14.4, NeoForge từ 1.20.4. Mod 1.12.2 build bằng JDK 25;
mod cho 1.14–1.19 build bằng JDK 17
và biên dịch cho phiên bản Java của bản đó.

```sh
ummp new --list
ummp new --loader neoforge --mc 1.21.1 --mod-id demo_widget --name "Demo Widget" --package com.example.demowidget
```
Thư mục output phải rỗng hoặc chưa có (mặc định `D:\Claude\ummp-mods\...` trên Windows,
`~/ummp-mods/...` trên máy khác). UMMP tra phiên bản loader online; với `--offline` nó dùng
bảng có sẵn và báo ngày của bảng. Cài đúng bản Java mà lệnh in ra, rồi chạy
`sh gradlew build` (Windows: `gradlew.bat build`). File jar nằm trong `build/libs/`.

## 12. Thêm tính năng cho mod
Sau `ummp new`, vào thư mục mod rồi thêm tính năng. Mỗi lệnh dựng lại các file do UMMP sinh
ra; file của bạn không bao giờ bị đụng tới.

```sh
cd demo_widget-1.21.1-fabric-...
ummp feature add item demo_gem --set rarity=epic --set stack_size=16
ummp feature add block demo_block --set light=7 --set requires_tool=true
ummp feature add recipe demo_recipe --set kind=shapeless --set ingredients=minecraft:dirt,demo_gem --set result=demo_block
ummp feature add creative_tab demo_tab --set "title=Demo Things"
ummp feature add command demo_hello --set "reply=Xin chào!"
ummp feature list
sh gradlew build
```
Mọi thuộc tính và giới hạn của chúng có trong [CLI.md](CLI.md). Nếu lệnh báo một file sinh ra
đã bị sửa tay, hãy chuyển phần sửa sang class của bạn, hoặc chạy lại với `--force` để thay file đó.

## 13. Làm mod bằng Claude Code hoặc Codex
Kết nối MCP server của UMMP với trợ lý lập trình rồi nhờ nó làm mod; nó tạo project và tính
năng qua UMMP và hỏi bạn duyệt mỗi lần ghi file. Cách cài và câu lệnh mẫu:
[Claude Code](agents/claude-code.md), [Codex](agents/codex.md).

## 14. Java để build mod
Mở **Cài đặt > Java để build mod** (hoặc chạy `ummp jdk list`). UMMP hiện các JDK tìm thấy,
mỗi bản Java dùng cho phiên bản Minecraft nào, và với bản còn thiếu thì đưa link tải chính
thức Eclipse Temurin. Bạn tự cài, UMMP sẽ tự tìm thấy; hoặc thêm thư mục của nó. Bỏ một JDK ở
đây chỉ bỏ khỏi danh sách của UMMP.

## 15. Tạo mod trong ứng dụng
Bấm **Tạo mod** ở thanh trên. Điền loader, phiên bản Minecraft, ID mod, tên và package Java,
bấm **Xem trước tệp**, rồi **Tạo mod**. Thêm block, item, công thức chế tạo, tab sáng tạo
hoặc lệnh ở mục **Tính năng**. Ở mục **Tệp**, chọn một tệp để sửa rồi bấm **Lưu**; UMMP tạo
checkpoint trước. Tệp đánh dấu *sinh tự động* được tạo từ tính năng và chỉ đọc. Nếu tệp đã
thay đổi trên đĩa từ lúc bạn mở, việc lưu sẽ bị từ chối: hãy mở lại. Bấm **Build** để build
file jar. Bạn cũng có thể mở mod đã tạo trước đó.

## 16. Viết tính năng bằng AI
Mở mod của bạn trong **Tạo mod**. Ở mục **Viết tính năng bằng AI**, chọn nhà cung cấp AI
(khoá API đặt ở tab AI), mô tả tính năng rồi bấm **Viết bằng AI**. Màn hình chạy hiện thay
đổi của từng tệp: đồng ý hoặc từ chối từng tệp. Không có gì được ghi trước khi bạn đồng ý, và
tệp sinh tự động không bao giờ bị sửa. Khi xong bạn quay lại mod; bấm **Build** để kiểm tra mã.
