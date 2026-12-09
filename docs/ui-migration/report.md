# Bàn giao migration UI

**7/7 hạng mục migration giao diện hiện có đã hoàn thành.** Bản macOS ARM64 mở trực tiếp từ Finder và được kiểm tra qua Computer Use. [Sổ xử phạt.app](../../dist/S%E1%BB%95%20x%E1%BB%AD%20ph%E1%BA%A1t.app)

| Checklist | Thay đổi và bằng chứng |
| --- | --- |
| 1. UI Audit & Component Mapping | [Kiểm kê](audit.md) và [bảng ánh xạ](component-map.md) đối chiếu với GPUI Kit 0.13.0 và Story Gallery cùng revision. |
| 2. Global Theme & Application Shell | Theme mặc định sáng/tối, titlebar macOS, Toolbar, SidebarMenu và StatusBar. Kiểm thử đổi theme và điều hướng tại chiều rộng 1024. |
| 3. Shared Components | Section phẳng, nhãn theo thang Kit, DescriptionList và Empty. Form/Field giữ adapter kiểu dữ liệu, Textarea theo số dòng và InputGroup biểu thị lỗi text. |
| 4. Main Document Scene | Ba danh sách có Toolbar, DataTable và số kết quả. Sổ vụ việc có dải số liệu và ngăn xem nhanh. Kiểm thử tìm toàn sổ, giữ ID chọn, mở hồ sơ và trả focus. |
| 5. Forms & Dialogs | Select tìm kiếm đối tượng theo ID, RadioGroup chọn loại hồ sơ, Checkbox chọn ủy quyền. Stepper, Sheet, Attachment và Dialog dùng component Kit. Kiểm thử chọn đối tượng không dấu và validation đối tượng rỗng. |
| 6. Admin & Settings | Danh mục và lệnh quản trị theo nhóm phẳng, bảng nhật ký ảo hóa. Báo cáo dùng Form chung, giữ lệnh truy nguồn và xuất. Kiểm thử nguồn chỉ tiêu, dialog danh mục và các lệnh Admin bị khóa ở chế độ demo. |
| 7. Visual & Functional Review | Đã mở và điều khiển bundle macOS, kiểm tra cây trợ năng, sáng/tối, trạng thái rỗng, vùng cuộn, chiều rộng hẹp, focus và các scene nghiệp vụ trên demo. Năm kiểm thử tích hợp GPUI bật trợ năng đã qua. |

## Kiểm chứng

- **Cửa sổ native.** Computer Use mở bundle đã ký, quan sát sáu mục sidebar, chi tiết vụ và tổ chức, form ghi sổ và thêm đối tượng, tab tài liệu và Sheet. Đã chụp sau migration trong phiên review. Bản trước migration không truy cập được qua cây trợ năng trong lần thử nên thiếu ảnh đối chiếu trước.
- **Tra cứu, điều hướng và overlay.** Cmd+K và Return đưa query xuống bảng, hiện 0 kết quả cho query sai và phục hồi 7 vụ khi xóa query. Đã đổi theme, thu hẹp cửa sổ qua breakpoint, cuộn đến nút Mở hồ sơ và dùng Escape quay lại. Trên Sheet, Lưu bị khóa khi chưa chọn tệp. Đã mở hộp thoại truy nguồn trong Báo cáo và xem các lệnh bị khóa trong Quản trị.
- **Sửa lỗi qua review.** Sửa ID nhãn trùng làm ứng dụng thoát khi kết nối trợ năng. Thêm kích hoạt trợ năng vào kiểm thử hồi quy. Ổn định focus nút Mở hồ sơ qua lần chuyển scene. Sửa toolbar Biện pháp bị đẩy xuống giữa viewport và dùng token chữ phụ của theme để tăng tương phản tiêu đề bảng ở chế độ tối.
- **Kiểm thử và đóng gói.** `cargo check --locked --offline`, `cargo test --locked --offline` và build thành công. Chữ ký ad hoc của bundle được xác minh bằng `codesign --verify --strict`. Cargo vẫn báo cảnh báo có sẵn về dependency `calamine` chưa dùng.
- **Giới hạn xác minh.** Kiểm tra thủ công dùng dữ liệu demo và không tạo hay sửa kho thật. Chưa chạy thủ công toàn bộ ma trận Admin/Clerk/Reader, xuất ghi file, sao lưu và phục hồi. Workspace không có Git metadata để tạo commit riêng.

## Phạm vi nghiệp vụ

Giữ dữ liệu demo, domain, storage, cách tính báo cáo và dependency. Giao diện có các thao tác tài liệu sẵn có gồm liệt kê, thêm tệp vào hồ sơ và lưu bản sao theo quyền. Sửa và xóa tài liệu chưa có luồng trong bản demo. Mục Nhập dữ liệu vẫn hiển thị trạng thái rỗng.

Đã cập nhật [DESIGN.md](../../DESIGN.md) và [AGENTS.md](../../AGENTS.md). [Mockup HTML](../mockup/README.md) được đánh dấu deprecated và giữ nguyên vị trí để bảo toàn liên kết lịch sử.

## Điều chỉnh pane theo qlvbdh

Toolbar tra cứu nằm phía trên bảng và ngăn xem nhanh. Ngăn bên phải có đầu cố định, vùng cuộn riêng và thanh chia của Kit. Bảng nhận toàn bộ chiều rộng khi ẩn ngăn. Các nút quay lại, truy nguồn và lệnh thứ cấp dùng outline hoặc nút mặc định. Mã vụ việc sử dụng selection của DataTable.

Đã build và mở lại bundle macOS bằng Computer Use. Đã kéo thanh chia, ẩn và mở lại ngăn, mở hồ sơ bằng Enter và quay về bằng Escape. Bộ kiểm thử GPUI hiện có 6 test qua, gồm kiểm thử kéo và giữ chiều rộng sau khi ẩn/mở tại cửa sổ rộng 1024 logical px.
