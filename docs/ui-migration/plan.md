# Kế hoạch migration UI

Kế hoạch trước triển khai. Kết quả thực hiện và bằng chứng kiểm chứng được cập nhật trong [báo cáo bàn giao](report.md). Phase 1 và 2 có [audit](audit.md) và [component map](component-map.md).

| Checklist | Trạng thái | Phạm vi sau khi duyệt | Điều kiện hoàn thành |
| --- | --- | --- | --- |
| 1. UI Audit & Component Mapping | Hoàn thành | Kiểm kê, xác minh GPUI Kit 0.13.0, ghi rủi ro và thứ tự triển khai | Ba tài liệu được bàn giao, kiểm tra baseline có kết quả rõ ràng. |
| 2. Global Theme & Application Shell | Chờ duyệt | Đưa theme mặc định lên trước, giữ sáng/tối, native titlebar + Toolbar, Sidebar/SidebarMenu/Header/Footer và StatusBar. Bố cục sidebar cố định theo chức năng, nội dung co giãn, banner/Back cùng trục với workspace | Tất cả route và điểm vào phiên còn truy cập được, Ctrl/Cmd+K, Escape, focus trở về đúng nơi, cuộn và cửa sổ resize được. |
| 3. Shared Components | Chờ duyệt | Thu gọn heading/caption/section, bố cục hiển thị key-value/Empty cùng theme, chuẩn hóa Form/Field và validation. Giữ adapter dữ liệu và hành vi. Chọn Size/variant theo ngữ nghĩa, thay magic px trong phần presentation | Các caller render qua styled components. Không nhân đôi state hay callback, lỗi đến được field, riêng lỗi chọn đối tượng đến được picker. |
| 4. Main Document Scene | Chờ duyệt | Sổ vụ việc trước, tiếp đến Đối tượng và Biện pháp. Toolbar tra cứu và vùng bảng có cuộn riêng, số kết quả cố định. Inspector ở cạnh khi đủ chỗ, đọc được bên dưới tại cửa sổ hẹp. Đặt thống kê toàn sổ cùng ngữ cảnh danh sách bằng dải tóm tắt gọn | Search/filter, số kết quả, selected_case, preview, kích hoạt mã vs double-click, mở đúng Subject/Decision, số tiền và tên dài đúng ở kích thước tối thiểu. |
| 5. Forms & Dialogs | Chờ duyệt | Ghi sổ ba bước, Thêm đối tượng, chi tiết vụ và chi tiết đối tượng. Tabs, review, attachment và Sheet cùng component hệ thống. Chuẩn hóa dialog xác thực, quy tắc và truy nguồn theo scene sở hữu | Kiểm tra cả hai loại đối tượng, ủy quyền, nhánh biên bản/khoảng ngày/xử lý, chọn và thêm đối tượng từ wizard, lỗi và submit async, tài liệu demo/vault và native picker. |
| 6. Admin & Settings | Chờ duyệt | Chia vùng danh mục, phiên/quyền và nhật ký/sao lưu dạng section phẳng. Chuẩn hóa dialog danh mục, vai trò, audit, restore. Hoàn tất Báo cáo và Empty của Nhập dữ liệu theo thứ tự scene còn lại | Role guards, phiên, các lệnh quản trị và hành vi báo cáo/XLSX giữ đúng. Route nhập giữ placeholder. |
| 7. Visual & Functional Review | Chờ duyệt | Render native demo/empty, so trước/sau nếu chụp được và so widget với Gallery đúng revision. Xóa helper chết sau khi truy tham chiếu, cập nhật DESIGN.md, lưu mockup lịch sử đánh dấu deprecated, tạo/cập nhật AGENTS.md và báo cáo bàn giao theo scene | Có bằng chứng app thực, kiểm thử qua điểm vào thường dùng, phiên bản dependency giữ nguyên và danh sách ngoại lệ đã duyệt. |

## Các quyết định đề nghị duyệt

- Giữ titlebar hệ điều hành và một Toolbar Kit bên dưới cho tìm kiếm/phiên. Dùng SidebarMenu cho sáu destination và một control đổi sáng/tối ở footer. Chọn phương án TitleBar tích hợp của Kit chỉ nếu một lần review sau duyệt cho thấy nó cải thiện không gian làm việc mà vẫn giữ drag, traffic lights và focus.
- Giữ DataTable ở ba danh sách chính. Ưu tiên chọn vụ và đọc preview trong cùng ngữ cảnh. Dùng dải tóm tắt phẳng cho bốn số liệu toàn sổ. Giữ Button dễ truy cập cho các đường mở đối tượng/biện pháp.
- Giữ Stepper chỉ báo và Form/Field. Ưu tiên Select có tìm kiếm cho danh sách chọn đối tượng có thể dài, sau khi kiểm tra ánh xạ ID và cập nhật selection từ luồng thêm đối tượng lồng nhau. Dùng Checkbox cho lựa chọn có người được ủy quyền vì toggle này đổi dữ liệu sẽ lưu.
- Giữ Dialog cho tác vụ ngắn và Sheet cho thêm tài liệu. Giữ file panel hệ điều hành. Xem xét audit trong DataTable readonly giữ state theo dialog. Duy trì hành vi hiện có của Nhập dữ liệu và phạm vi tài liệu/tài khoản đang hỗ trợ.

## Trình tự kiểm tra theo scene

1. Trước mỗi thay đổi scene, lưu baseline pointer/keyboard và screenshot màn hiện tại khi native window cho phép. Dùng demo có sẵn và `--empty`. Đường phát sinh dữ liệu phải dùng bản thử cô lập khi cần kiểm tra vault, backup/restore và các vai trò.
2. Sau mỗi scene, chạy `cargo check --locked --offline`, kiểm thử theo scene và kiểm thử tích hợp GPUI khi có kịch bản và smoke test nghiệp vụ tương ứng. Workspace hiện không có suite kiểm thử ứng dụng. Ưu tiên coverage cho điều hướng và focus qua overlay, selection theo ID sau lọc, đường wizard lồng, quyền, validation và busy khi thao tác async.
3. Lưu bằng chứng native app cho từng scene, cả sáng/tối, 1440 × 900 và 1024 × 720, đi qua ngưỡng 1110 hiện có hoặc ngưỡng mới đã đo. Kiểm tra bề rộng cột, chuỗi tiếng Việt dài, hover/pressed/focus/disabled/selected, bàn phím, scrollbar, empty và lỗi. Kiểm tra file panel và dialog qua Esc/Tab/Enter, quyền Admin/Clerk/Reader và trở về focus. Đo trục căn lề và biên vùng cuộn theo Design Guides.
4. Kết thúc bằng `cargo test --locked --offline`, build và khởi chạy bản native. Thực hiện review thực tế mới xác nhận visual pass. Commit riêng theo scene nếu workspace hỗ trợ Git và có quyền ghi. Snapshot hiện tại không có Git metadata ở dự án hoặc thư mục cha được Git nhận diện.
