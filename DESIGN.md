# Thiết kế Quản lý XP VPHC

Sổ xử phạt dùng GPUI Kit 0.13.0 và theme sáng/tối mặc định. Cửa sổ macOS giữ thanh tiêu đề hệ điều hành. Ứng dụng chạy cho một người dùng và lưu dữ liệu trong SQLite cục bộ.

## Cửa sổ và bố cục

- Cửa sổ mở ở 1440 × 900 logical px, khôi phục kích thước gần nhất và có kích thước tối thiểu 320 × 240 logical px. Các ngưỡng bố cục dùng thang rem của Kit.
- Sidebar kéo được từ 11 đến 18 rem, mặc định 14 rem, và dùng SidebarMenu cho các mục nghiệp vụ. Cài đặt nằm ở chân thanh, dùng cùng kiểu chọn. Dưới 47 rem chiều rộng cửa sổ, Sidebar dùng chế độ chỉ hiện icon với tên truy cập. Phép tính vùng làm việc dùng 48 logical px cho dải icon do Kit 0.13.0 quy định.
- Tiêu đề, nút quay lại và lệnh theo màn hình nằm trên một thanh, có thể xuống dòng. Tìm kiếm và bộ lọc ở ngay trên bảng. Dưới 26 rem vùng làm việc, tìm kiếm chiếm một hàng. Cửa sổ thấp hơn 31 rem thu khoảng đệm và ẩn thanh trạng thái để dành chỗ cho bảng.
- Biểu mẫu chuyển từ hai cột thành một dưới 37 rem vùng làm việc. Thân biểu mẫu cuộn độc lập giữa tiêu đề và thanh nút. Chi tiết hồ sơ cuộn ở phần thân và dùng menu tràn của TabBar khi thiếu chỗ.

## Sổ vụ việc, Đối tượng và Biện pháp áp dụng

- DataTable dùng mật độ mặc định. STT và mã nghiệp vụ là văn bản. Khi cột vượt chiều rộng bảng, cuộn ngang trong bảng.
- Sổ vụ việc và Đối tượng có ngăn xem nhanh. Khi vùng làm việc đủ cho bảng 27 rem, ngăn tối thiểu 17 rem và khoảng phân cách, hai vùng nằm cạnh nhau. Ngăn mặc định 21 rem, tối đa 28 rem theo chỗ còn lại. Khi hẹp hơn, ngăn phủ từ mép phải và bảng giữ toàn chiều rộng. Kéo thanh chia ở bố cục hai ngăn.
- Nhấp một lần hoặc Space mở xem nhanh. Enter hoặc nhấp đúp mở hồ sơ. Escape hoặc nút chevron đóng xem nhanh và trả focus về bảng. «Mở hồ sơ» có nhãn trong ngăn. Biện pháp áp dụng mở tab Quyết định của vụ việc nguồn từ dòng được chọn.

## Nút, biểu mẫu và cài đặt

- Dùng Button mặc định cho lệnh thường, với icon Plus cho lệnh tạo. Dùng outline cho lệnh phụ và hủy, primary cho xác nhận bước hoặc lưu, và danger cho nút xác nhận xóa. Nút quay lại, thu gọn, sửa/xóa trong ngăn xem nhanh dùng icon Kit có tên truy cập và tooltip.
- Ghi sổ dùng Stepper ở bố cục rộng và tên bước hiện tại khi hẹp. Select tìm đối tượng theo mã, tên hoặc số định danh. Form/Field giữ lỗi cạnh trường và có đường dẫn focus đến trường lỗi. Thêm đối tượng dùng RadioGroup cho loại hồ sơ và Checkbox cho người được ủy quyền.
- Hồ sơ dùng DescriptionList và bảng Kit. Chi tiết vụ việc giữ các tab Tổng quan, Biên bản, Quyết định và Tài liệu. Sheet thêm tài liệu co theo cửa sổ và dùng hộp chọn tệp của hệ điều hành.
- Cài đặt dùng ba tab Lưu trữ, Giao diện và Lĩnh vực xử phạt. Việc chọn thư mục lưu trữ hoặc mở tệp SQLite có sẵn tiếp tục đi qua kiểm tra cấu trúc dữ liệu.
- Root quản lý Dialog, Sheet và Notification. Mỗi thao tác lưu thể hiện trạng thái đang xử lý. Mã nghiệp vụ là khóa tra cứu và liên kết hồ sơ, bên cạnh định danh nội bộ của dữ liệu.

Bản HTML cũ là [tư liệu lịch sử](docs/mockup/README.md).

## Cấp số văn bản và tài liệu

Sidebar có mục Cấp số văn bản và Thùng rác. Form cấp số tìm vụ việc theo mã, tên và đối tượng, cho phép tạo nhanh vụ việc theo tên, sau đó nhập số chính, số phụ, ngày, trích yếu, ghi chú và tệp. Danh sách văn bản cho phép mở hồ sơ liên quan, sửa thông tin cấp số và xóa lần cấp số cùng tệp. Tệp lưu dưới thư mục dữ liệu cạnh database, tách theo mã vụ việc hoặc mã đối tượng. Tên vụ việc là trường hiển thị và chỉnh sửa trong hồ sơ. Hai màn dùng tiêu đề và vùng cuộn của ứng dụng. Thùng rác giữ hồ sơ để khôi phục.
