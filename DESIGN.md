# Thiết kế Quản lý XP VPHC

Quản lý XP VPHC dùng GPUI Kit 0.13.0 với theme sáng và tối mặc định. Cửa sổ macOS giữ thanh tiêu đề hệ điều hành. SidebarMenu có ba mục chính: Sổ vụ việc, Đối tượng và Biện pháp áp dụng; Cài đặt nằm ở chân thanh. Mỗi mục có icon Kit theo ngữ nghĩa. App chạy cho một người dùng, không có tài khoản hay phiên làm việc; SQLite nằm trong thư mục dữ liệu cục bộ có thể cấu hình.

## Không gian làm việc

- Sổ vụ việc và Đối tượng đặt bộ lọc/tìm kiếm cục bộ trên vùng bảng; tìm được theo mã nghiệp vụ. DataTable hiển thị STT, mã vụ việc/mã đối tượng và thông tin nghiệp vụ. Ngăn xem nhanh nằm cạnh bảng, cuộn độc lập. Thanh chia kéo được và giữ chiều rộng ngăn trong lần chạy. Chọn dòng cập nhật xem nhanh. Enter hoặc nhấp đúp mở chi tiết. Escape hoặc “Ẩn” đóng ngăn và trả focus về bảng. Dùng Space trong bảng hoặc nút “Xem nhanh” để mở lại. Biện pháp áp dụng dùng cùng DataTable và bộ lọc cục bộ, có hiển thị mã vụ việc và mã đối tượng tham chiếu.
- Các màn hồ sơ dùng tiêu đề, section phẳng, DescriptionList và bảng Kit. Các tab chi tiết vụ việc giữ Tổng quan, Biên bản, Quyết định và Tài liệu. Sheet thêm tài liệu dùng hộp chọn tệp hệ điều hành.
- Ghi sổ dùng Stepper chỉ báo, Select tìm kiếm đối tượng theo mã, tên hoặc số định danh, Form/Field và nút chuyển bước. Mã đối tượng và mã vụ việc tự tạo, lưu thành khóa tra cứu duy nhất; snapshot vụ việc tham chiếu đối tượng bằng mã. Thêm đối tượng dùng RadioGroup cho loại hồ sơ và Checkbox để chọn có người được ủy quyền. Lỗi đặt cạnh field và có nút đưa focus đến điểm sửa.
- Cài đặt có thể chọn thư mục lưu trữ hoặc mở file database SQLite có sẵn sau khi kiểm tra cấu trúc, lựa chọn giao diện và quản lý danh mục lĩnh vực xử phạt. Các danh mục nghiệp vụ còn lại được cố định theo quy định.

## Bố cục và trạng thái

- Cửa sổ mặc định 1440 × 900 logical px, khôi phục kích thước cửa sổ gần nhất và dùng giới hạn tối thiểu an toàn 320 × 240 logical px. Ngưỡng bố cục theo thang rem của Kit; dưới 31 rem chiều cao, thanh trạng thái được ẩn.
- Sidebar mặc định 14 rem, kéo trong khoảng 11–18 rem. Dưới 47 rem chiều rộng cửa sổ, Sidebar thu về rail icon 48 logical px. Biểu mẫu đổi từ hai cột thành một dưới 37 rem vùng làm việc.
- Sổ vụ việc giữ danh sách tối thiểu 27 rem. Ngăn xem nhanh mặc định 21 rem, kéo trong khoảng 17–28 rem theo chỗ còn lại; khi không đủ chỗ, ngăn phủ cạnh phải. Tiêu đề ngăn luôn ở phía trên phần cuộn, cùng mức với đầu bảng.
- Dùng token màu của theme và scale tương đối của GPUI cho chữ, khoảng cách và kích thước control. Width của Column cần giải quyết theo Pixels. Giữ nút thao tác có nhãn và dùng biến thể primary cho hành động cam kết trong form.
- Ưu tiên Button mặc định cho lệnh cần thấy ngay và Button outline cho điều hướng quay lại hoặc thao tác thứ cấp. UUID giữ khóa nội bộ, còn mã nghiệp vụ là mã duy nhất để tra cứu và liên kết hồ sơ; bảng hiển thị STT cùng mã nghiệp vụ.
- Root sở hữu Dialog, Sheet và Notification. Giữ hành vi Escape, focus lúc quay lại, điều hướng bằng bàn phím, trạng thái loading, disabled và empty. Chỉ hiển thị thao tác khả dụng theo điều kiện và quyền của ứng dụng.
- Kích thước cửa sổ được lưu khi thay đổi và khôi phục ở lần mở tiếp theo. Bảng vụ việc liên quan hiển thị mã vụ việc một lần trong nút mở hồ sơ.

Bản HTML cũ được bảo quản dưới dạng [tư liệu lịch sử](docs/mockup/README.md). Giao diện hiện tại dùng ID cơ sở dữ liệu làm định danh nội bộ; các bảng hiển thị STT và thông tin nghiệp vụ.

## Cấp số văn bản và tài liệu

Sidebar có mục Cấp số văn bản và Thùng rác. Form cấp số tìm vụ việc theo mã, tên và đối tượng, cho phép tạo nhanh vụ việc theo tên, sau đó nhập số chính, số phụ, ngày, trích yếu, ghi chú và tệp. Danh sách văn bản cho phép mở hồ sơ liên quan, sửa thông tin cấp số và xóa lần cấp số cùng tệp. Tệp lưu dưới thư mục dữ liệu cạnh database, tách theo mã vụ việc hoặc mã đối tượng. Tên vụ việc là trường hiển thị và chỉnh sửa trong hồ sơ. Thùng rác giữ hồ sơ để khôi phục.
