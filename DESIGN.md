# Thiết kế Quản lý XP VPHC

Sổ xử phạt dùng GPUI Kit 0.13.0 và theme sáng/tối mặc định. Cửa sổ macOS giữ thanh tiêu đề hệ điều hành. Ứng dụng chạy cho một người dùng và lưu dữ liệu trong SQLite cục bộ.

## Cửa sổ và bố cục

- Cửa sổ mở ở 1440 × 900 logical px, khôi phục kích thước gần nhất và có kích thước tối thiểu 320 × 240 logical px. Các ngưỡng bố cục dùng thang rem của Kit.
- Header của Sidebar chứa nút thu gọn bên trái tiêu đề «QL XPHC». Khi thu gọn, Sidebar ẩn tiêu đề, giữ dải icon 48 logical px của Kit và dùng nút ba gạch để mở lại. Thanh bên mở rộng kéo được từ 11 đến 18 rem khi nằm cạnh vùng làm việc, mặc định 14 rem. Dưới 47 rem chiều rộng cửa sổ, thanh bên mặc định thu gọn và có thể mở phủ lên nội dung. Chọn mục điều hướng, nhấn Escape hoặc bấm bên ngoài để đóng phần phủ. Cài đặt nằm ở chân thanh và dùng cùng kiểu chọn.
- Tiêu đề, nút quay lại và lệnh theo màn hình nằm trên một thanh, có thể xuống dòng. Tìm kiếm và bộ lọc ở ngay trên bảng. Dưới 26 rem vùng làm việc, tìm kiếm chiếm một hàng. Cửa sổ thấp hơn 31 rem thu khoảng đệm và ẩn thanh trạng thái để dành chỗ cho bảng.
- Biểu mẫu xếp các trường cùng hàng khi đủ chỗ và chuyển thành một cột dưới 37 rem vùng làm việc. Chiều rộng mục tiêu là 8 rem cho số chính, số phụ và số bút lục, 12 rem cho ngày, định danh, điện thoại và số tiền, 16 rem cho số văn bản có ký hiệu. Tên, địa chỉ và nội dung dài nhận phần rộng của hàng. Thân biểu mẫu cuộn độc lập dưới thanh tiêu đề. Các vùng cuộn của màn nội dung và ngăn xem nhanh chừa khoảng ở mép phải theo chiều rộng thanh cuộn của Kit. Các màn tạo và sửa đặt lệnh lưu hoặc chuyển bước cùng hàng với tiêu đề. Nút Quay lại và phím Escape dùng chung xác nhận khi có thay đổi chưa lưu. Chi tiết hồ sơ cuộn ở phần thân và ghim các tab phía trên. TabBar dùng menu tràn khi thiếu chỗ.

## Sổ vụ việc, Đối tượng và Biện pháp áp dụng

- DataTable dùng mật độ mặc định. STT và mã nghiệp vụ là văn bản. Khi cột vượt chiều rộng bảng, cuộn ngang trong bảng.
- Sổ vụ việc, Đối tượng, Thùng rác và Cấp số văn bản có ngăn xem nhanh. Khi vùng làm việc đủ cho bảng 27 rem, ngăn tối thiểu 17 rem và khoảng phân cách, hai vùng nằm cạnh nhau. Ngăn mặc định 21 rem, tối đa 28 rem theo chỗ còn lại. Khi hẹp hơn, ngăn phủ từ mép phải và bảng giữ toàn chiều rộng. Kéo mép trái của ngăn để đổi chiều rộng trong cả hai bố cục. Mỗi màn hình giữ chiều rộng riêng khi đóng và mở lại ngăn.
- Nhấp một lần hoặc Space mở xem nhanh. Enter hoặc nhấp đúp mở hồ sơ. Escape hoặc nút chevron đóng xem nhanh và trả focus về bảng. «Mở hồ sơ» có nhãn trong ngăn. Biện pháp áp dụng mở tab QĐ XPHC của vụ việc nguồn từ dòng được chọn.

## Nút, biểu mẫu và cài đặt

- Dùng Button mặc định cho lệnh thường, với icon Plus cho lệnh tạo. Dùng outline cho lệnh phụ và hủy, primary cho xác nhận bước hoặc lưu, và danger cho nút xác nhận xóa. Nút quay lại, thu gọn, sửa/xóa trong ngăn xem nhanh dùng icon Kit có tên truy cập và tooltip.
- Ghi sổ dùng Stepper ở bố cục rộng và tên bước hiện tại khi hẹp. Select tìm đối tượng theo mã, tên hoặc số định danh. Form/Field giữ lỗi cạnh trường và có đường dẫn focus đến trường lỗi. Thêm đối tượng dùng RadioGroup cho loại hồ sơ và Checkbox cho người được ủy quyền.
- Hồ sơ dùng DescriptionList và bảng Kit. Chi tiết vụ việc dùng Tổng quan, BB VPHC, QĐ XPHC và Tài liệu. Sheet thêm tài liệu co theo cửa sổ, nhận kéo thả và có hộp chọn tệp của hệ điều hành. Hai loại Biên bản VPHC và QĐ xử phạt VPHC đưa tệp đến hai tab nghiệp vụ tương ứng. Các loại khác ở tab Tài liệu. Ngăn xem nhanh vụ việc dùng cùng component tệp và phân loại thành BB VPHC, QĐ XPHC và Tài liệu liên quan. Các nhóm rỗng được ẩn.
- Cài đặt dùng các tab Lưu trữ, Giao diện, Lĩnh vực xử phạt và Sổ văn bản. Hai danh mục dùng DataTable với nút sửa, xóa có tên truy cập. Nút «Thêm lĩnh vực» hoặc «Tạo sổ văn bản» có icon Plus, nằm bên phải tiêu đề «Cài đặt» theo tab đang mở. Đổi tên sổ giữ mã và liên kết. Chỉ xóa sổ thường chưa cấp văn bản.
- Lưu trữ có hai Input chỉ đọc để xem và sao chép đường dẫn. Dòng tệp SQLite đang dùng có nút icon FileText bên phải để mở tệp có sẵn. Dòng thư mục lưu trữ của ứng dụng có nút icon FolderOpen bên phải để chọn thư mục. Mỗi nút có tooltip và tên truy cập. Cả hai thao tác dùng hộp chọn của hệ điều hành và kiểm tra kho dữ liệu trước khi chuyển.
- Root quản lý Dialog, Sheet và Notification. Mỗi thao tác lưu thể hiện trạng thái đang xử lý. Mã nghiệp vụ là khóa tra cứu và liên kết hồ sơ, bên cạnh định danh nội bộ của dữ liệu.

Bản HTML cũ là [tư liệu lịch sử](docs/mockup/README.md).

## Cấp số văn bản và tài liệu

- Cấp số văn bản dùng cùng thanh tiêu đề, ô tìm kiếm, DataTable và số lượng kết quả như các màn tra cứu. Tìm theo số văn bản, mã hoặc tên sổ, trích yếu, mã hoặc tên vụ việc. Chọn dòng để xem số văn bản, sổ, ngày ban hành, trích yếu, vụ việc, tệp và ghi chú trong ngăn Xem nhanh. Ngăn có nút «Mở vụ việc» và các nút icon để sửa thông tin cấp số, lưu bản sao tệp và xóa số. Enter và nhấp đúp mở vụ việc liên quan.
- Tạo sổ văn bản trong Cài đặt. App tự gán mã từ `S001` đến `S999` theo thứ tự tạo, còn ID nội bộ giữ liên kết với văn bản đã cấp. Cài đặt, ô chọn sổ và danh sách cấp số hiển thị theo mẫu «S001 · Sổ văn bản mặc định». Biểu mẫu cấp mới chọn sổ tạo gần nhất và gợi ý số còn trống đầu tiên trong sổ, bắt đầu từ 1. Văn bản đã cấp trước khi có sổ thuộc Sổ văn bản mặc định và giữ nguyên số, số phụ và đường dẫn tệp.
- «Cấp số mới» và «Sửa thông tin cấp số» mở biểu mẫu riêng. Trường nhập dùng Form/Field và lịch chọn ngày của Kit. Thân biểu mẫu dùng một cột dưới 37 rem. Nút «Cấp số» hoặc «Lưu thay đổi» nằm trên thanh tiêu đề. Khi cấp mới có thể chọn vụ việc theo mã, tên hoặc đối tượng, hoặc tạo nhanh vụ việc kèm đối tượng liên quan.
- Tệp có thể kéo thả hoặc chọn qua hộp thoại hệ điều hành. Biểu mẫu hiển thị tên tệp, giới hạn dung lượng và lỗi ngay tại vùng đính kèm. Khi sửa, biểu mẫu hiển thị vụ việc và tệp hiện tại. Xóa số yêu cầu xác nhận vì thao tác giải phóng số và xóa tệp liên quan.
- Thẻ tệp có các nút icon Mở tệp, Lưu tệp và Xóa tệp, với tooltip và tên truy cập. Mở tệp chuyển bản sao tạm sang ứng dụng mặc định của hệ điều hành. Lưu tệp cho phép chọn nơi lưu bản sao. Xóa tệp yêu cầu xác nhận, gỡ tệp khỏi hồ sơ và xóa bản lưu trong thư mục dữ liệu. Số văn bản đã cấp được giữ để có thể đính kèm tệp mới.
- Tệp lưu dưới thư mục dữ liệu cạnh SQLite, tách theo mã vụ việc hoặc mã đối tượng. Tên vụ việc có thể chỉnh sửa trong hồ sơ. Thùng rác dùng cùng cấu trúc bảng và ngăn xem nhanh của Sổ vụ việc với bộ lọc riêng. Hồ sơ đã xóa mở ở chế độ chỉ đọc và có thể thao tác trên từng tệp đính kèm. Người dùng có thể khôi phục hoặc xác nhận xóa vĩnh viễn hồ sơ và tệp đính kèm. Vụ việc còn văn bản đã cấp số bị chặn xóa.
