# Ánh xạ 4 biểu mẫu trong infos.xlsx

Nguồn tại [infos.xlsx](infos.xlsx). Địa chỉ dưới đây là cột Excel gốc. Sổ hồi cứu dùng các vụ đã xử lý xong, thời gian vi phạm và ngày trên văn bản đã ban hành. Chọn đơn vị và khoảng ngày theo giờ Việt Nam. Với cột cần dữ liệu ngoài phạm vi, để ô trống và chú thích nguồn cần bổ sung khi xuất mẫu gốc. Số 0 chỉ dùng khi dữ liệu trong phạm vi chỉ tiêu đã được đối soát và thực sự bằng 0.

## Mẫu 01 · Tổng hợp xử phạt năm 2026

| Cột gốc | Chỉ tiêu | Nguồn thật và quy tắc đề xuất |
| --- | --- | --- |
| A–B | STT, đơn vị báo cáo | STT đánh theo thứ tự xuất. Đơn vị theo cấu hình `reporting_unit_id` và lịch sử sáp nhập; không mặc định bằng đơn vị ký. |
| C | Vụ chuyển truy cứu trách nhiệm hình sự | Đếm `case_id` có văn bản/sự kiện chuyển thực tế thuộc phạm vi sổ, dùng ngày chuyển, lý do, văn bản và cơ quan nhận. |
| D–E | Vụ phát hiện, xử lý; vụ bị xử phạt | D theo ngày phát hiện hoặc tiếp nhận được quy định cho kỳ nếu có nguồn. Chỉ tiêu tra cứu “vụ theo thời gian vi phạm” dùng ngày bắt đầu, tính một vụ trong một kỳ. E theo vụ có QĐ XP ban hành trong kỳ, mỗi vụ một lần. Để tổng hợp toàn đơn vị, đối soát thêm nguồn nếu còn vụ phát hiện trong kỳ ngoài phạm vi sổ. |
| F–G | Vụ Công an ra QĐ; vụ Công an chuyển UBND ra QĐ | F dùng loại cơ quan ký + vụ có QĐ. G cần cả sự kiện chuyển, loại cơ quan nhận UBND và QĐ tương ứng nếu chỉ tiêu yêu cầu đã ra QĐ. Đối chiếu với văn bản kết quả thực tế trong hồ sơ đã ghi sổ. |
| H–I | Vụ có kết quả không ra QĐ theo khoản 2 Điều 65; vụ có BB nhưng chưa ra QĐ XP | H lấy kết quả cuối cùng có căn cứ khoản 2 Điều 65. I là dữ liệu tồn theo mốc báo cáo, lấy từ nguồn nghiệp vụ toàn đơn vị khi cần hoàn chỉnh mẫu gốc. |
| J–K | Vụ do tố tụng chuyển đến; áp dụng nhắc nhở với người chưa thành niên | J từ sự kiện tiếp nhận và cơ quan chuyển. K từ kết quả nhắc nhở, ngày áp dụng, tuổi tại mốc được duyệt. |
| L–Q | Tổng đối tượng; tổ chức; tổng cá nhân; dưới 18; từ đủ 18; nhóm khác | Đếm theo đơn vị đếm được duyệt. Đề xuất xuất “lượt đối tượng bị xử phạt” theo cặp vụ–đối tượng, và chỉ số nghiệp vụ “đối tượng duy nhất” riêng. Tổ chức/nhóm khác theo phân loại tại vụ, tuổi theo ngày sinh và mốc duyệt. Đối soát L = M + N + Q, N = O + P sau khi giải quyết trường chưa phân nhóm. |
| R–T | Tổng QĐ XP; QĐ đã thi hành; QĐ chưa thi hành xong | R đếm QĐ XP của kỳ trong sổ. S và T cần nguồn thi hành tại mốc báo cáo. Sổ này chỉ cung cấp số QĐ của tập hồ sơ đã nhập. |
| U–W | QĐ hoãn/miễn/giảm; QĐ bị cưỡng chế; QĐ bị khiếu nại/khởi kiện | Đếm QĐ gốc có văn bản hoặc kết quả liên quan đã ghi trong hồ sơ theo mốc được quy định. Phân biệt vụ có nhiều văn bản cùng loại để đếm một lần. |
| X–Z | Tiền theo QĐ của tổ chức, cá nhân, đối tượng khác | Tổng tiền phạt phân theo từng dòng QĐ – đối tượng – hành vi, áp phiên bản QĐ theo kỳ đã chốt. Tiền gốc, điều chỉnh và thực thu có chỉ tiêu riêng. |
| AA–AD | Tiền phạt đã thu nộp NSNN; chậm nộp; thanh lý/tịch thu; khoản khác | Cần nguồn thu nộp chuyên biệt. Các ô này để trống nếu chỉ lấy số liệu từ sổ xử phạt. |

## Mẫu 02 · Hình thức xử phạt và cưỡng chế

| Cột gốc | Chỉ tiêu | Nguồn thật và quy tắc đề xuất |
| --- | --- | --- |
| A–B | STT, đơn vị ban hành QĐ | Nhóm theo cơ quan ban hành tương ứng với tập QĐ, có xác nhận với đơn vị khi phần cưỡng chế và phần xử phạt dùng hai cơ quan ký. |
| C, E | Cảnh cáo, theo tổ chức/cá nhân | `sanctions` cảnh cáo, đếm QĐ theo loại chủ thể. Cột D ẩn, nằm trong vùng gộp C4:E4. Hai ô nhãn dưới là C5 và E5. |
| F–G | Phạt tiền | Tổ chức/cá nhân; đếm distinct `decision_id, form_id, report_class` cho mỗi ô, chỉ lấy dòng áp dụng. |
| H–I | Tước quyền sử dụng giấy phép, chứng chỉ hành nghề có thời hạn | Tổ chức/cá nhân; dùng mã hình thức riêng và vai trò chính/bổ sung theo dữ liệu thực tế. |
| J–K | Đình chỉ hoạt động có thời hạn | Tổ chức/cá nhân, xử lý như H–I. |
| L–M | Tịch thu tang vật, phương tiện | Tổ chức/cá nhân; chốt cách xử lý QĐ độc lập theo phạm vi mẫu của đơn vị. |
| N | Trục xuất | Đếm distinct QĐ áp dụng trục xuất. |
| O–P | Khấu trừ lương, thu nhập hoặc tiền tài khoản | Cột đã thi hành lấy từ kết quả có căn cứ và ngày thực hiện trong `enforcements». Cột chưa thi hành cần nguồn nghiệp vụ ngoài sổ hồi cứu. |
| Q–R | Kê biên tài sản để bán đấu giá | Cột đã thi hành lấy từ kết quả có căn cứ và ngày thực hiện trong `enforcements». Cột chưa thi hành cần nguồn nghiệp vụ ngoài sổ hồi cứu. |
| S–T | Thu tiền/tài sản do bên khác giữ | Cột đã thi hành lấy từ kết quả có căn cứ và ngày thực hiện trong `enforcements». Cột chưa thi hành cần nguồn nghiệp vụ ngoài sổ hồi cứu. |
| U–V | Buộc thực hiện biện pháp khắc phục hậu quả | Cột đã thi hành lấy từ kết quả có căn cứ và ngày thực hiện trong `enforcements». Cột chưa thi hành cần nguồn nghiệp vụ ngoài sổ hồi cứu. |

Một QĐ có nhiều hình thức có thể xuất hiện ở nhiều cột. QĐ có cả chủ thể cá nhân và tổ chức có thể xuất hiện ở cả hai cột của một hình thức. Tổng các cột hình thức dùng để đọc cơ cấu áp dụng.

## Mẫu 03 · Khắc phục hậu quả và ngăn chặn

| Cột gốc | Biện pháp | Nguồn |
| --- | --- | --- |
| A–B | STT, đơn vị ban hành QĐ | QĐ khắc phục và cơ quan áp dụng ngăn chặn theo cách nhóm được duyệt. |
| C–D | Khôi phục tình trạng ban đầu | `remedies`; mỗi cặp là cá nhân/tổ chức; đếm distinct QĐ theo loại biện pháp và nhóm đối tượng. |
| E–F | Phá dỡ công trình xây dựng vi phạm | Như C–D. |
| G–H | Khắc phục ô nhiễm môi trường, lây lan dịch bệnh | Như C–D. |
| I–J | Đưa ra khỏi lãnh thổ hoặc tái xuất | Như C–D. |
| K–L | Tiêu hủy hàng hóa, vật phẩm theo quy định | Như C–D. |
| M–N | Cải chính thông tin sai sự thật/gây nhầm lẫn | Như C–D. |
| O–P | Loại bỏ yếu tố vi phạm | Như C–D. |
| Q–R | Thu hồi sản phẩm/hàng hóa không bảo đảm chất lượng | Như C–D. |
| S–T | Nộp lại số lợi bất hợp pháp hoặc tiền bằng giá trị tang vật/phương tiện theo quy định | Như C–D. Chỉ tiêu đếm QĐ theo loại biện pháp. |
| U–V | Khắc phục hậu quả khác | Chọn mã chi tiết và ánh xạ vào nhóm “khác” theo phiên bản mẫu. |
| W | Tạm giữ người | `preventive_actions`, đếm số lần áp dụng thực tế đã ghi, theo ngày áp dụng, căn cứ và đơn vị. |
| X | Áp giải người vi phạm | Như W. |
| Y | Tạm giữ tang vật, phương tiện, giấy phép, chứng chỉ | Như W. Một biện pháp có nhiều tài sản chỉ là một lần áp dụng trong cách đếm đề xuất. |
| Z | Khám người | Như W. |
| AD | Khám phương tiện vận tải, đồ vật | Như W. |
| AE | Khám nơi cất giấu tang vật, phương tiện | Như W. |
| AF | Quản lý người nước ngoài trong thời gian làm thủ tục xuất cảnh | Như W. |
| AG | Giao cho gia đình/tổ chức quản lý trong thời gian làm thủ tục áp dụng biện pháp xử lý hành chính | Như W; có thể liên kết hồ sơ Mẫu 04. |
| AH | Truy tìm đối tượng phải chấp hành QĐ áp dụng biện pháp xử lý hành chính trong trường hợp bỏ trốn | Như W; có thể liên kết hồ sơ Mẫu 04. |

Cột AA:AC ẩn trong tệp gốc. Khóa ánh xạ theo tọa độ và mã chỉ tiêu, giữ vùng gộp và cột ẩn khi xuất.

## Mẫu 04 · Áp dụng biện pháp xử lý hành chính năm 2026

Mẫu này lấy từ hồ sơ áp dụng biện pháp xử lý hành chính chuyên biệt. Danh sách “Biện pháp áp dụng” trong phần mềm trích từ QĐ xử phạt để tra cứu đối tượng và biện pháp, nên Mẫu 04 cần nguồn ngoài sổ khi lập báo cáo.

| Các cột theo bốn nhóm | Dữ liệu |
| --- | --- |
| A–B | STT, đơn vị ban hành QĐ. Chốt cách nhóm đơn vị cho hồ sơ đề nghị chưa có QĐ. |
| C, R, AG, AV | Bốn nhóm: giáo dục tại xã/phường/thị trấn, đưa vào trường giáo dưỡng, đưa vào cơ sở giáo dục bắt buộc, đưa vào cơ sở cai nghiện bắt buộc. Xác nhận tên danh mục hiển thị theo thời kỳ pháp luật. |
| D:E, S:T, AH:AI, AW:AX | Hồ sơ đã lập đề nghị theo nam/nữ. Cần hồ sơ đề nghị áp dụng biện pháp xử lý hành chính tại đơn vị. |
| F:G, U:V, AJ:AK, AY:AZ | F:G và AY:AZ ghi “đối tượng bị áp dụng”. U:V và AJ:AK ghi “người chưa thành niên được áp dụng biện pháp thay thế XLVPHC” trùng ý với nhóm chi tiết thay thế bên cạnh. Hai cặp sau cần xác nhận ý nghĩa trước khi xuất báo cáo chính thức. Cần nguồn hồ sơ và QĐ chuyên biệt để đối soát. |
| H:K, W:Z, AL:AO, BA:BD | Biện pháp thay thế, tách quản lý tại gia đình và giáo dục dựa vào cộng đồng, theo nam/nữ. Cần nguồn chuyên biệt về biện pháp thay thế, giới tính và tuổi theo quy tắc kỳ. |
| L:Q, AA:AF, AP:AU, BE:BJ | Các chỉ tiêu chấp hành trong biểu mẫu gốc. Với cột đếm quyết định đã phát sinh về tạm đình chỉ, giảm, hoãn hoặc miễn, chỉ đếm khi có văn bản và đúng quy tắc kỳ. Cột “đang chấp hành” và cột cần dữ liệu tồn/trạng thái tại mốc báo cáo lấy từ nguồn nghiệp vụ ngoài sổ hồi cứu. |

Hàng 7 của Mẫu 04 có số thứ tự “12” tại J7 và M7, thiếu số 9 theo dãy. Dùng mã chỉ tiêu ổn định và tọa độ ô khi ánh xạ. Đầu cột Mẫu 01–03 cũng có lỗi gõ và khoảng trắng trong bản tham chiếu. Hiển thị nhãn chuẩn hóa trong ứng dụng, giữ mẫu gốc theo phiên bản khi xuất.

## Quy tắc nghiệm thu báo cáo

- Đối chiếu với bảng mẫu đã chốt theo từng ô, bao gồm tình huống 1 đối tượng nhiều vụ, 1 QĐ nhiều người, 1 chủ thể nhiều hành vi, khoảng ngày qua hai kỳ, chuyển UBND và QĐ bị sửa/hủy.
- Hiển thị hàng “Chưa phân nhóm” trong màn đối soát đối với nhóm khác, giới tính chưa map và hồ sơ thiếu ngày. Người duyệt có danh sách dòng nguồn. Chỉ ghi vào cột của mẫu sau khi có quy tắc duyệt.
- Chốt riêng đơn vị đếm, mốc tuổi, ký hiệu mẫu, mốc ngày nghiệp vụ, nguồn bổ sung cho chỉ tiêu tồn và số liệu liên đơn vị và nghĩa chính thức của U:V/AJ:AK Mẫu 04. Ghi phiên bản và người duyệt.
- Giữ trường nguồn và phép đếm ở mức vụ, chủ thể, quyết định và biện pháp tương ứng. Xuất bản XLSX có số liệu, cấu trúc cột, vùng gộp, định dạng tiền và phiên bản mẫu. Một lần xuất lại của kỳ đã khóa dùng cùng tập dữ liệu chốt.
