# Sổ xử phạt · Đặc tả ghi sổ hồi cứu

Phần mềm desktop dùng tại đơn vị để ghi nhận, tra cứu và thống kê những vụ vi phạm hành chính đã xử lý xong.

| Tài liệu | Nội dung |
| --- | --- |
| [Từ điển dữ liệu](tu-dien-du-lieu.md) | Bảng, kiểu dữ liệu và điều kiện nhập. |
| [Ánh xạ infos.xlsx](anh-xa-bieu-mau.md) | Dữ liệu nguồn và phạm vi từng chỉ tiêu của bốn biểu mẫu. |
| [Mockup tương tác](mockup/index.html) | Ghi sổ, tìm hồ sơ và xem thống kê bằng dữ liệu minh họa. |
| [Thiết kế giao diện](../DESIGN.md) | Thành phần và quy tắc tương tác cho desktop. |

## 1. Phạm vi dữ liệu

Một đối tượng cá nhân hoặc tổ chức có một hồ sơ gốc và có thể xuất hiện ở nhiều vụ. Mỗi lượt nhập trên giao diện chọn một đối tượng. Mỗi vụ ghi ngày hoặc khoảng ngày vi phạm, địa điểm, hành vi, BB và QĐ hoặc văn bản liên quan nếu áp dụng. Dùng nội dung hành vi hoặc kết quả đã ghi trên hồ sơ để tra cứu theo mã vụ. CSDL giữ liên kết từng đối tượng–hành vi để hỗ trợ dữ liệu QĐ chung khi nhập theo nguồn đủ thông tin. Thông tin về chủ thể trên văn bản được lưu theo bản gốc. [Luật XLVPHC hợp nhất, Điều 56–58, 65, 67–68](https://congbao.chinhphu.vn/van-ban/van-ban-hop-nhat-so-171-2026-vbhn-lq-vpqh-470668/69100.htm)

~~~mermaid
erDiagram
    SUBJECT ||--o{ CASE_PARTY : tham_gia
    CASE ||--|{ CASE_PARTY : co
    CASE ||--|{ CASE_OUTCOME : ket_qua
    CASE ||--o{ MINUTES : ghi_nhan
    CASE ||--o{ VIOLATION : co
    CASE ||--o{ DECISION : bao_gom
    VIOLATION ||--o{ VIOLATION_PARTY : gan
    CASE_PARTY ||--o{ VIOLATION_PARTY : thuc_hien
    DECISION ||--o{ DECISION_PARTY : ap_voi
    CASE_PARTY ||--o{ DECISION_PARTY : nhan
    DECISION_PARTY ||--o{ DECISION_ITEM : chi_tiet
    VIOLATION_PARTY ||--o{ DECISION_ITEM : duoc_xu_ly
    DECISION_ITEM ||--o{ SANCTION : ap_dung
    DECISION_PARTY ||--o{ REMEDY : khac_phuc
    CASE ||--o{ PREVENTIVE_ACTION : ap_dung
    CASE ||--o{ CASE_FILE : luu_tai_lieu
~~~

| Nhóm | Dữ liệu nhập |
| --- | --- |
| Cá nhân | Họ tên, ngày sinh, giới tính, địa chỉ thường trú, số CCCD bắt buộc theo luồng chuẩn. Địa chỉ cư trú, ngày/nơi cấp, SĐT nhập khi có. Ngoại lệ định danh lưu căn cứ và giấy tờ thay thế theo quy chế. |
| Tổ chức | Tên và người đại diện bắt buộc. Đại diện gồm họ tên, ngày sinh, giới tính, số CCCD, thường trú và nơi cư trú. Mã số doanh nghiệp, mã định danh tổ chức, trụ sở, số GCN đăng ký kinh doanh, ngày/nơi cấp GCN, chức vụ/điện thoại và thông tin ủy quyền nhập khi có hoặc khi văn bản yêu cầu. |
| Thông tin vụ trong mục Quyết định | Chọn đối tượng, nhập kết quả xử lý, ngày hoặc khoảng ngày vi phạm, địa điểm và cơ quan lưu. Nhập lĩnh vực, nguồn phát hiện và ghi chú khi có. |
| Biên bản | Nếu hồ sơ có BB, nhập số, người lập, ngày, nơi lập và địa điểm vi phạm. Lưu tài liệu gốc và bút lục nếu có. |
| Quyết định | Số, ngày ban hành, cơ quan, người ký và chức vụ/chức danh, hành vi, điều khoản và hình thức xử phạt chính. Nhập mức phạt khi phạt tiền. Thêm hình thức bổ sung nếu có, nội dung khắc phục, loại và lý do ngăn chặn, tình tiết tăng/giảm và ghi chú theo hồ sơ. |
| Biện pháp áp dụng | Tự lấy đối tượng, hình thức bổ sung, biện pháp khắc phục và ngăn chặn từ QĐ, kèm liên kết về hồ sơ nguồn. |

### Phạm vi báo cáo

Kỳ báo cáo dùng ngày bắt đầu vi phạm khi đếm vụ theo thời gian vi phạm, và ngày ban hành khi đếm QĐ hoặc tổng tiền phạt theo QĐ. Khi chỉ tiêu yêu cầu số tiền đã thu, khối lượng đang xử lý hoặc hồ sơ biện pháp xử lý hành chính chuyên biệt, chỉ xuất số liệu khi có nguồn phù hợp. [Ánh xạ bốn biểu mẫu](anh-xa-bieu-mau.md)

## 2. Luồng UX và giao diện GPUI

**Đối tượng → Hồ sơ xử phạt → Xác nhận thông tin.** Trong bước Hồ sơ xử phạt, mục Biên bản mở khi hồ sơ có BB. Mục Quyết định xử phạt gồm dữ kiện vụ và thông tin QĐ. Tùy chọn “Nhập khoảng thời gian” mở hai ngày, cho phép cùng ngày, yêu cầu ngày kết thúc bằng hoặc sau ngày bắt đầu. Kết quả không ra QĐ có ô căn cứ và văn bản liên quan. Lỗi chuyển focus đến phần hướng dẫn và giữ các trường đã nhập. Bản ghi chỉ được lưu khi người dùng xác nhận thông tin.

| Màn hình | Tác vụ chính | GPUI Kit |
| --- | --- | --- |
| Sổ vụ việc | Tìm bằng mã vụ, số BB/QĐ, tên đối tượng; lọc theo lĩnh vực; xem thời gian vi phạm và tiền phạt theo QĐ. | `Sidebar`, `DataTable`, `Input`, `Combobox`, `Resizable` |
| Đối tượng | Tìm hồ sơ cá nhân/tổ chức, xem các vụ liên quan, mở form ghi sổ đã chọn đối tượng. | `DataTable`, `Form`, `DatePicker`, `Accordion` |
| Ghi sổ vụ việc | Ba bước gồm Đối tượng, Hồ sơ xử phạt, Xác nhận thông tin. Mục Quyết định nhận thông tin vụ và cho chọn một ngày hoặc khoảng ngày. | `Stepper`, `Form`, `Checkbox`, `DatePicker`, `Combobox`, `Alert` |
| Chi tiết vụ | Tổng quan, Biên bản, Quyết định, Tài liệu. Mở được từ sổ vụ việc, lịch sử đối tượng và danh sách biện pháp. | `TabBar`, `DescriptionList`, `DataTable`, `Sheet` |
| Biện pháp áp dụng | Tra đối tượng, nhóm, tên biện pháp và QĐ nguồn. | `DataTable`, `Input`, `Combobox` |
| Báo cáo | Chọn kỳ, đơn vị, mẫu. Mở chỉ tiêu để đối chiếu hồ sơ nguồn, xuất số liệu có trong phạm vi được duyệt. | `DatePicker`, `Select`, `DataTable`, `Sheet` |
| Nhập dữ liệu | Chọn tệp hoặc kéo thả, xem ánh xạ/lỗi/trùng, xác nhận lô đủ dữ liệu. | `DataTable`, `Alert`, `Progress` cho tác vụ nhập tệp |
| Danh mục & quản trị | Quản lý quyền, danh mục, phiên bản mẫu, kiểm tra nhật ký. | `Settings`, `Tree`, `DataTable` |

Điều hướng giữ bộ lọc và vị trí khi quay lại. Ctrl/Cmd+K mở tìm kiếm. Esc đóng ngăn nhập và trả focus về nút mở. Dùng thông báo khi thiếu trường, lỗi lưu, kết nối gián đoạn, thao tác trùng, thiếu quyền hoặc gặp xung đột chỉnh sửa. [GPUI Kit Components](https://gpui-kit.com/component/)

Xem [Sổ vụ việc](mockup/ban-lam-viec.png), [hồ sơ tổ chức](mockup/ho-so-to-chuc.png), [bước nhập văn bản](mockup/nhap-quyet-dinh.png), [xác nhận thông tin](mockup/xac-nhan-thong-tin.png), [biện pháp áp dụng](mockup/bien-phap-ap-dung.png), [báo cáo](mockup/bao-cao-mau-04.png) và [giao diện tối](mockup/bao-cao-giao-dien-toi.png). [Mockup HTML](mockup/index.html) chạy bằng dữ liệu dựng trong phiên. Màn nhập tệp minh họa chọn tệp và kết xuất dùng CSV. Kế hoạch triển khai sản xuất giữ đầu ra XLSX theo quy tắc trong tài liệu ánh xạ.

## 3. Kiến trúc và quyền

Giả định nhiều người dùng trong mạng nội bộ. Desktop Rust + `gpui-kit` gọi API Rust qua TLS. PostgreSQL lưu đối tượng, bản ghi vụ, văn bản, biện pháp và cấu hình báo cáo. Kho tệp nội bộ giữ tài liệu có mã kiểm tra. Ứng dụng khởi tạo một `Root` mỗi cửa sổ, thiết kế tính năng theo hồ sơ, thống kê và quản trị. Tác vụ I/O chạy nền. Dùng ID bản ghi để định danh dòng, API phân trang kết quả tra cứu. [GPUI Kit Getting Started](https://gpui-kit.com/docs/getting-started/)

- Ghi sổ, nhập lô và sửa có phiên bản dùng giao dịch và khóa chống trùng. Đối soát tài liệu với checksum và ghi nhật ký ai thay đổi, lúc nào, trường nào.
- Tách quyền nhập/sửa, xem chi tiết, xuất báo cáo, xem thông tin định danh đầy đủ và quản trị. Che số CCCD khi hiển thị/xuất mặc định. Thiết lập mục đích xử lý, quyền truy cập và lưu trữ với đơn vị. [Luật 91/2025/QH15](https://chinhphu.vn/?docid=214590&pageid=27160) · [Nghị định 356/2025/NĐ-CP](https://vanban.chinhphu.vn/default.aspx?docid=216387&pageid=27160)
- Giữ danh mục và mẫu theo phiên bản pháp lý đã áp dụng khi lập hồ sơ. Khi tích hợp CSDL quốc gia, sử dụng cấu trúc và phạm vi thông tin do đầu mối có thẩm quyền xác nhận. [NĐ 118/2021](https://vanban.chinhphu.vn/?docid=204830&pageid=27160) · [NĐ 190/2025](https://vanban.chinhphu.vn/?docid=214521&pageid=27160) · [Nghị quyết 66.9/2025/NQ-CP](https://vanban.chinhphu.vn/?docid=216128&pageid=27160)

## 4. Danh sách triển khai và nghiệm thu

| Đầu việc | Tiêu chí hoàn tất |
| --- | --- |
| 01. Chốt quy chế ghi sổ hồi cứu | Chốt nguồn xác nhận kết quả, cách áp ngày, nhóm đơn vị, nhóm đối tượng và phạm vi cột báo cáo. |
| 02. Thử mockup và GPUI trên máy đích | Diễn tập ghi sổ vụ đã xử phạt và vụ kết thúc theo nhánh khác, tra cứu và xem báo cáo bằng bàn phím. |
| 03. Workspace Rust, API, DB và kho tệp | Chạy cài mới/nâng cấp, kiểm tra FK/giao dịch và sao lưu/khôi phục thử. |
| 04. Xác thực, quyền, bảo vệ dữ liệu, nhật ký | Kiểm thử phạm vi đơn vị, quyền xem CCCD, quyền tải tệp và xuất dữ liệu. |
| 05. Quản lý đối tượng và danh mục | Hai form có trường bắt buộc/ngoại lệ, gợi ý trùng, hợp nhất có kiểm tra và giữ tham chiếu. |
| 06. Ghi sổ vụ, BB, QĐ, hành vi và tệp | Ghi nguyên tử, nhiều chủ thể/hành vi, các nhánh có hoặc không BB/QĐ theo kết quả, văn bản thay thế/hủy có căn cứ. |
| 07. Xác nhận và đối chiếu hồ sơ | Kiểm tra số QĐ, thời gian vi phạm một ngày hoặc khoảng ngày, các trường cần nhập theo nhánh; truy được văn bản nguồn. |
| 08. Danh sách biện pháp áp dụng | Tự tổng hợp đúng đối tượng–QĐ–biện pháp, lọc được và mở được QĐ gốc. |
| 09. Tra cứu, báo cáo, nhập và xuất | Tính đúng theo ngày nghiệp vụ, kiểm thử từng ô thuộc phạm vi, ghi chú cột thiếu nguồn và xử lý tệp trùng. |
| 10. Chuyển đổi dữ liệu | Đối chiếu mã vụ, số BB/QĐ, tiền phạt theo QĐ, số lượng và phân quyền trên bản sao đã kiểm soát. |
| 11. Kiểm thử và vận hành thử | Kiểm tra lỗi một phần, xung đột, sửa vết, UI, IME tiếng Việt, DPI, mạng lỗi và khôi phục. |
| 12. Cài đặt và bàn giao | Bộ cài trên máy đích, tài liệu thao tác, quy trình cập nhật, sao lưu và nghiệm thu. |

Ca nghiệm thu trọng tâm gồm một đối tượng có nhiều vụ, QĐ chung nhiều chủ thể, hồ sơ không có QĐ XP nhưng có kết quả hợp lệ, nhập một ngày hoặc khoảng ngày hợp lệ, bản ghi trùng và biện pháp tự hiện đúng đối tượng. [Đóng gói GPUI Kit](https://gpui-kit.com/docs/packaging/) · [Kiểm thử GPUI Kit](https://gpui-kit.com/docs/test/)
