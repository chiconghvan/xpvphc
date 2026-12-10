# Hướng dẫn phát triển Sổ xử phạt

## Kho dữ liệu demo cho kiểm thử

- Trong mọi phiên kiểm thử ứng dụng cần dữ liệu mẫu, dùng kho `./demo-data` tại gốc repo. Đặt `AppSettings.storage_directory` thành đường dẫn tuyệt đối của `./demo-data` và `AppSettings.active_database_file` thành đường dẫn tuyệt đối của `./demo-data/quan-ly-xp-vphc.sqlite3`.
- Dùng cả SQLite và các thư mục tệp trong `./demo-data`, như `vu-viec/` và `doi-tuong/` nếu có. Khi chạy bản thử riêng, truyền cấu hình demo vào phiên đó. Kiểm tra đường dẫn đang dùng trong **Cài đặt → Lưu trữ** trước khi thao tác.
- Được phép tạo, sửa và xóa dữ liệu hoặc tệp trong kho demo để kiểm thử. Tái hiện lỗi trên dữ liệu demo hiện có trước khi tạo lại kho. Kiểm thử tự động cần fixture cô lập vẫn dùng kho tạm để kết quả không phụ thuộc vào trạng thái của kho demo.

## Giao diện GPUI Kit

- Kiểm tra phiên bản trong Cargo.toml và Cargo.lock. Xác minh API từ source dependency và Story Gallery cùng phiên bản. Đọc GPUI Kit Design Guides và Coding Guides trước khi chọn component, thiết kế layout hoặc thay đổi tương tác.
- Dùng styled components của `gpui_kit::component` cho các control có thành phần tương ứng. Chọn Button, SidebarMenu, Select, DataTable, Form/Field, Dialog và Sheet theo ngữ nghĩa. Dùng GPUI primitives để bố trí nội dung và giữ hành vi đặc thù ở adapter ứng dụng.
- Giữ theme mặc định và sử dụng semantic tokens, size tier và thang khoảng cách của Kit. Tránh nhúng palette, radius hoặc kích thước web vào từng control. Đánh dấu các ngoại lệ có lý do và bằng chứng API. Không sao chép component của Kit vào dự án.
- Ưu tiên nút mặc định hoặc outline cho lệnh cần thấy ngay. Dùng ghost có chọn lọc cho thao tác phụ đã quen thuộc. Khi dòng bảng có hành vi chọn sẵn, sử dụng selection và cách mở hồ sơ của DataTable.
- Giữ ID theo đối tượng nghiệp vụ, state retained và đường đi của sự kiện. Kiểm tra focus, Escape, keyboard, quyền, empty, lỗi và busy, đặc biệt khi có Dialog hoặc Sheet. Bảo toàn đường chạy qua demo và kho cục bộ.
- Dùng [DESIGN.md](DESIGN.md) cho giao diện hiện tại. Bản mockup HTML lưu cục bộ tại `docs/mockup/README.md` chỉ dùng để tham khảo lịch sử.
- Sau khi đổi scene, chạy `cargo check --locked --offline`, các kiểm thử liên quan và đánh giá trên cửa sổ native nếu có thể. Ghi phần nào đã render và phần nào chưa xác minh.
