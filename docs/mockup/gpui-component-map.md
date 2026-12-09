# Bản đồ component FigCraft ↔ GPUI Kit 0.13.0

Bản đối chiếu cho [Sổ xử phạt](so-xu-phat.figcraft), kiểm tra ngày 09/12/2026. Phiên bản Rust API dùng để đối chiếu là `gpui-kit = "=0.13.0"`, theo [kế hoạch triển khai](../../specs/001-create-desktop-shell/plan.md). Tên và phương thức bên dưới đã được rà trong mã nguồn các crate công khai đúng phiên bản. [Rust API GPUI Kit 0.13.0][kit] · [Mã nguồn gpui-component 0.13.0][src] · [Ghi chú phát hành][release]

**Cách tra** · Tìm tên layer ở cột đầu. Tên bắt đầu bằng `component::` được import qua `gpui_kit::component::`. Tên bắt đầu bằng `gpui_kit::` là API lớp GPUI do Kit xuất lại. Các layer lặp theo hồ sơ, kích thước và theme dùng chung quy tắc. Lớp **ghép** dùng các component trong bảng cùng bố cục do ứng dụng sở hữu. [Mockup HTML][mock] · [Hợp đồng giao diện desktop][contract]

**Phạm vi kiểm tra** · 12 trang, 195 khung màn hình, 63 nhóm layer, 27 component gốc, 55 nhãn trường và 17 biến thể icon. Đã đối chiếu tên layer và ID với tệp `.figcraft`, còn các API đích được kiểm tra theo mã nguồn 0.13.0. Kiểm thử hành vi trên cửa sổ native thuộc bước triển khai ứng dụng.

## Vỏ cửa sổ và nền tảng

| Layer FigCraft | Rust API 0.13.0 | Cách dùng trong Sổ xử phạt |
| --- | --- | --- |
| Frame màn hình, lớp nền cửa sổ | `component::Root`, `gpui_kit::WindowOptions`, `gpui_kit::open_window` | Một Root cho cửa sổ. Facade mở cửa sổ bất đồng bộ và dựng Root. Kích thước logic, route mặc định và trạng thái phiên do ứng dụng giữ. [Root][root] |
| `TitleBar / Thanh trên` | `component::toolbar::Toolbar` và `gpui_kit::WindowOptions` | **Ghép.** Đây là thanh công cụ trong vùng nội dung vì kế hoạch dùng thanh tiêu đề theo hệ điều hành. `component::TitleBar` là API cho phương án dùng chrome tùy biến. [Toolbar][toolbar] · [TitleBar][titlebar] |
| `TitleBar / Nhận diện cửa sổ` | `component::h_flex` + `component::Icon` + `component::label::Label` | **Ghép.** Biểu tượng và tên Sổ xử phạt trong thanh trên. |
| `Input Group / Tìm hồ sơ` | `component::input::{InputGroup, InputGroupAddon, Input, InputState}` | `InputGroup::input` nhận `Input`, hai addon ghép biểu tượng tìm và phím tắt. Ứng dụng quản lý hành động Ctrl/Cmd+K và Enter ở mẫu nghiệp vụ. [Input Group][inputgroup] |
| `Kbd / Phím tắt` | `component::kbd::Kbd` | Lấy hiển thị từ phím đã bind cho Action, có thể dùng `Kbd::binding_for_action`. [Kbd][kbd] |
| `Button / Default · AHAn HòaCán bộ ghi sổ`, `Avatar / Người dùng` | `component::button::Button` + `component::avatar::Avatar` | **Ghép.** `Avatar::name` tạo chữ viết tắt, tên/vai trò là nội dung nút. Bản khung hiển thị nhận diện phiên mẫu. [Avatar][avatar] |
| `Sidebar / Điều hướng` | `component::sidebar::{Sidebar, SidebarHeader, SidebarFooter}` hoặc `component::v_flex` theo hành vi bên dưới | Khung sidebar chứa đơn vị, sáu đích và nút đổi theme. Dùng layout ứng dụng khi cần trực tiếp đặt các Button có điểm Tab độc lập. |
| `SidebarMenu / Sáu mục`, `SidebarMenuItem` | Bản khung hiện hành dùng `component::v_flex` + sáu `component::button::Button`. Native tương ứng là `component::sidebar::{SidebarMenu, SidebarMenuItem}` | **Ghép theo hợp đồng.** `SidebarMenu` của 0.13.0 dùng một điểm dừng Tab và các phím mũi tên, Home/End trong menu. Đặc tả dự án yêu cầu Tab/Shift+Tab đi qua từng điểm mở. Nếu chốt mô hình phím native sau này, dùng `SidebarMenuItem::id` và `active`. Mục đang chọn giữ dấu cạnh trái và chữ nhấn. [Sidebar][sidebar] · [Ghi chú phát hành][release] · [Hợp đồng][contract] |
| Chân sidebar, nút mặt trăng, mẫu Theme | `component::sidebar::SidebarFooter` hoặc `component::h_flex`, `component::button::Button`, `component::theme::{Theme, ThemeMode, ActiveTheme}` | Nút icon ghost có tên truy cập và tooltip. `Theme::change` chọn sáng/tối. Màu lấy theo vai trò, bố cục và route giữ nguyên. [Theme][theme] |
| `Scrollable / Nội dung trang`, `Scrollable / Nội dung nổi` | `component::scroll::{Scrollable, ScrollableElement}` | Dùng `overflow_y_scrollbar()` trên vùng sở hữu cuộn. Khung hẹp cuộn trang dọc, bảng cuộn ngang ở vùng riêng. Nút đóng và hành động cuối overlay ở ngoài vùng cuộn khi được ghim. [Scrollable][scroll] |
| `StatusBar / Trạng thái` | `component::status_bar::StatusBar` | `StatusBar::left` cho dữ liệu minh họa/ngoại tuyến, `right` cho ngày và giờ. [StatusBar][status] |
| `Tiêu đề trang`, `Tiêu đề nhóm`, nhãn, ghi chú và văn bản tĩnh | `component::label::Label`, text của GPUI, `component::v_flex` | **Ghép.** Dùng vai trò chữ của sản phẩm, kể cả giá trị tiền/ngày căn phải. Dấu bắt buộc của trường thuộc `Field::required`. |
| `Icon / Biểu tượng`, `Icon / Contour` | `component::Icon`, `gpui_kit::assets::IconName` | SVG con là hình học của một icon. Biểu tượng tích hợp trong Select, DatePicker, Checkbox, Radio và nút đóng đi theo component sở hữu. [Icon][icon] |
| `Viền phân vùng`, `Dấu hiệu đang chọn`, `Focus ring`, các layer `Vùng` | `component::separator::Separator` cho divider có vai trò, `gpui_kit::div`, `component::{h_flex,v_flex}` và style cho hình học · `gpui_kit::FocusHandle` cho focus | **Ghép.** Viền ô, nền trạng thái và vòng focus thuộc control. Wrapper chung dùng flex/spacing. Lớp minh họa scrim thuộc Dialog/Sheet · chip trạng thái thư viện dùng Tag. [Focus][focus] |

## Bảng, danh sách và các vùng dữ liệu

| Layer FigCraft | Rust API 0.13.0 | Cách dùng trong Sổ xử phạt |
| --- | --- | --- |
| `Chỉ số / Bố cục tùy chỉnh` | `gpui_kit::div` hoặc `h_flex` | **Ghép.** Dãy bốn chỉ số. Ứng dụng quyết định số cột theo chiều rộng. |
| `GroupBox / Chỉ số` | `component::group_box::GroupBox` + `component::{Icon,label::Label}` | **Ghép.** Một GroupBox cho mỗi chỉ số vụ việc, đối tượng, quyết định, tiền phạt. Nhãn và giá trị là hai text riêng. [GroupBox][groupbox] |
| `GroupBox / Vùng nghiệp vụ`, `GroupBox / Tiêu đề` | `component::group_box::GroupBox`, `GroupBox::title`, `GroupBox::footer` | Tiêu đề là slot của panel, có thể đặt nhóm chữ hoặc hành động. Bảng/form bên trong sở hữu trạng thái. |
| `Resizable / Bố cục vùng` | `component::{h_flex,v_flex}` · API kéo giãn tương ứng là `component::resizable::h_resizable` | **Ghép theo đặc tả hiện hành.** Bố cục mẫu dùng ngăn bên phải ở 1440 và xếp dọc ở 1024. Chỉ dùng `h_resizable` nếu triển khai tay nắm kéo giãn. [Resizable][resize] |
| `Toolbar / Tìm và lọc` | `component::toolbar::Toolbar` + `component::input::{Input,InputState}` + `component::select::{Select,SelectState}` | Tìm vụ việc/lĩnh vực, tìm đối tượng/loại, tìm biện pháp/nhóm. Nhãn của bộ lọc dùng `Label`. Ở khung desktop các thao tác chưa khả dụng thể hiện disabled. |
| `DataTable / Bảng dữ liệu` tại Sổ vụ việc, Đối tượng, Biện pháp | `component::table::{DataTable,TableState,TableDelegate,Column}` | Bảng tra cứu lớn hoặc dùng chọn hàng để đổi ngăn chi tiết. View giữ `Entity<TableState<D>>`. Sổ nhận `TableEvent::SelectRow` và đổi từ chỉ số hiển thị sang ID vụ, sau đó cập nhật vùng xem nhanh. [DataTable][datatable] |
| `DataTable / Đầu cột`, `DataTable / Dữ liệu`, `DataTable / Hàng`, `DataTable / Ô` của ba bảng tra cứu | `Column`, `TableDelegate::render_td`, `TableState` | Đây là các phần do DataTable render. Ghép `Button::ghost()` vào ô mã/tên có hành động rõ ràng. Tiền và số vụ căn phải. Chọn hàng là trạng thái của bảng, giữ ổn định theo ID qua lọc/sắp xếp. |
| Cùng bốn layer con và `DataTable / Bảng dữ liệu` tại Vụ việc liên quan, Quyết định, Báo cáo, đối soát nguồn, Danh mục | `component::table::{Table,TableHeader,TableBody,TableRow,TableHead,TableCell}` | Các bảng nhỏ có cấu trúc tĩnh dùng Table. Chỉ tiêu báo cáo, hồ sơ liên quan và danh mục vẫn có thể chứa Button ở ô cần mở chi tiết. Cuộn ngang khi vượt khung dùng `ScrollableElement::overflow_x_scrollbar()`. [Table][table] |
| `StatusBar / Chân bảng` | `GroupBox::footer` + `component::h_flex` + `component::label::Label` | **Ghép.** Số dòng, mô tả thứ tự hoặc kỳ báo cáo thuộc panel dữ liệu. Riêng nút “Mở hồ sơ” là Button ở chân ngăn xem nhanh. |
| `DescriptionList / Nhãn và giá trị`, `DescriptionList / Tóm tắt` | `component::description_list::{DescriptionList,DescriptionItem}` | Dùng `DescriptionList::horizontal()` cho nhãn cạnh giá trị, `vertical().columns(...)` cho tóm tắt hàng ngang. Giá trị có hành động có thể đưa Button vào `DescriptionText::AnyElement`. [DescriptionList][desc] |
| `TabBar / Chi tiết vụ việc`, `Tab` | `component::tab::{TabBar,Tab}` | `TabBar::underline().selected_index(...)`. Bốn tab Tổng quan, Biên bản, Quyết định, Tài liệu. Trang giữ ID hồ sơ và tab, đổi tab chỉ đổi nội dung hồ sơ hiện tại. [Tabs][tabs] |
| `List / Tài liệu`, `Attachment / Tài liệu` | `component::v_flex` + `component::attachment::{Attachment,AttachmentContent,AttachmentTitle,AttachmentDescription}` | **Ghép.** Danh sách tệp ngắn, không có chọn hàng riêng. Mỗi tệp dùng Attachment và có thể thêm nhãn PDF nếu cần. Khi chuyển sang danh sách lớn có chọn hàng thì cân nhắc `component::list::{List,ListState,ListDelegate}`. [Attachment][attachment] · [List][list] |
| `Empty / Trạng thái trống` | `component::empty::{Empty,EmptyHeader,EmptyTitle,EmptyDescription,EmptyContent}` | Không khớp bộ lọc, thiếu biên bản, chưa chọn tệp, không có hồ sơ nguồn và Mẫu 04 thiếu dữ liệu. Nếu có “Xóa bộ lọc” thì đặt Button trong EmptyContent. [Empty][empty] |
| `Skeleton / Hàng chờ tải` | `component::skeleton::Skeleton` | Giữ chiều cao của hàng trong khi đợi dữ liệu. “Đang tải…” là Label đi kèm. [Skeleton][skeleton] |

## Điều khiển, biểu mẫu và phản hồi

| Layer FigCraft | Rust API 0.13.0 | Cách dùng trong Sổ xử phạt |
| --- | --- | --- |
| `Button`, `Button / Default`, `Button / Primary`, `Button / Ghost`, `Button / Quay lại` | `component::button::{Button,ButtonVariants}` | Default cho lệnh thường. `primary()` cho lệnh chính như Tiếp tục/Xác nhận. `ghost()` cho mã hồ sơ, số quyết định, lệnh đóng/quay lại. Nút có viền dùng `outline()` theo đúng biến thể. Dùng `component::Disableable` cho trạng thái disabled và tên truy cập cho nút chỉ có icon. [Button][button] |
| `ButtonGroup / Hành động biểu mẫu` | `component::h_flex` + `component::button::Button` | **Ghép.** Lệnh Hủy/Quay lại và Tiếp tục/Lưu là các hành động độc lập. Chỉ dùng `component::button::ButtonGroup` cho cụm chọn Cá nhân/Tổ chức. |
| `Form / Vùng nhập liệu`, `Form / Lưới hai cột` | `component::form::{Form,Field}` | `Form::vertical().columns(2)` cho nhãn trên control · `Field::col_span(2)` cho trường dài. Màn hẹp và Sheet dùng số cột phù hợp lượng chỗ. App quản lý nháp, gửi dữ liệu và lỗi. [Form][form] |
| `Field`, `Field / Lỗi tại trường` | `component::form::Field`, `component::label::Label` | `Field::label`, `required` và `description` ghép nhãn, dấu sao và lỗi. Nếu điều khiển bọc bằng InputGroup, `InputGroup::invalid` cung cấp trạng thái cho nhóm. App sở hữu kết quả kiểm tra và điểm focus. |
| `Input` | `component::input::{Input,InputState}` | Trường văn bản và tìm kiếm. CCCD, số điện thoại, mã số và số bút lục là chuỗi. Mật khẩu dùng Input với `InputState::masked(true)`. |
| `NumberInput` | `component::input::{NumberInput,InputState}` | `NumberInput::new(&state)` dùng InputState. Mức phạt lưu số đồng nguyên. Hiện đơn vị mà không đưa chuỗi định dạng vào dữ liệu nghiệp vụ. [NumberInput][number] |
| `Textarea` | `component::input::{Textarea,TextareaState}` | Văn bản nhiều dòng có state riêng. [Textarea][textarea] |
| `Select` | `component::select::{Select,SelectState}` | Danh sách lựa chọn ngắn. Giữ giá trị riêng với nhãn hiển thị. Layer FigCraft ghép nhiều chuỗi trong tên của Select bộ lọc vẫn là một Select. [Select][select] |
| `DatePicker` | `component::date_picker::{DatePicker,DatePickerState}` | Mỗi ô ngày có state riêng. “Từ ngày” và “Đến ngày” là hai DatePicker đơn để đúng hình học bản vẽ. Kiểm tra ngày kết thúc ở cấp form. [DatePicker][date] |
| `Checkbox` | `component::checkbox::Checkbox` | “Có biên bản”, “Nhập khoảng thời gian”. `checked(...).on_change(...)` gửi yêu cầu đổi giá trị về chủ sở hữu trạng thái. [Checkbox][checkbox] |
| `RadioGroup / Chọn đối tượng`, `Radio / Đối tượng`, `Radio` | `component::radio::{RadioGroup,Radio}` | Một nhóm chọn một đối tượng. Mỗi thẻ là một Radio kèm tên và dòng mã/loại/định danh đã che. Dùng chỉ số chọn của Group để cập nhật ID đối tượng trong nháp. [Radio][radio] |
| `Stepper / Ghi sổ vụ việc`, `Stepper / Số bước` | `component::stepper::{Stepper,StepperItem}` | `Stepper::selected_index` hiển thị bước hiện tại. “Đối tượng”, “Hồ sơ xử phạt”, “Xác nhận thông tin” là ba StepperItem. Bước thay đổi qua Button của luồng. State bước do view giữ. [Stepper][stepper] |
| `Attachment / Vùng nhận tệp` | `gpui_kit::div` nhận `gpui_kit::ExternalPaths` qua `on_drop` + `component::button::Button` gọi `gpui_kit::App::prompt_for_paths` với `gpui_kit::PathPromptOptions` | **Ghép.** Kéo thả và chọn bằng bàn phím cùng cập nhật tệp nguồn. Bản khung thể hiện giới hạn, giai đoạn nghiệp vụ mới đọc tệp. Attachment được dùng sau khi có tệp. [Attachment][attachment] |
| `Attachment` tại trường “Tài liệu” | `component::form::Field` + `component::button::Button` + `component::label::Label` hoặc `component::attachment::Attachment` khi có tệp | **Ghép.** Có nút chọn tệp, tên đang chọn và giá trị chưa chọn. |
| `Sheet / Thêm tài liệu hồ sơ`, `Sheet / Tài liệu` | `component::sheet::Sheet`, `component::WindowExt::open_sheet` | Overlay cạnh phải. Layer phủ mờ và layer thân cùng ánh xạ về một Sheet. Tạo state trường một lần cho mỗi lần mở, đóng và trả focus về nút mở. [Sheet][sheet] |
| `Dialog / Thông tin` và mọi layer `Dialog / …` | `component::dialog::{Dialog,DialogHeader,DialogTitle,DialogDescription,DialogContent,DialogFooter}`, `component::WindowExt::open_dialog` | Hộp quy tắc biểu mẫu, đối soát chỉ tiêu và chi tiết danh mục. API mở trả `DialogId` ở 0.13.0. Frame mô phỏng menu chọn mẫu trong FigCraft vẫn triển khai bằng popup của `Select`, xem phần Báo cáo. [Dialog][dialog] · [Ghi chú phát hành][release] |
| `Alert / Phản hồi` | `component::alert::Alert` | `Alert::warning` cho ngoại tuyến, thiếu quyền hoặc thiếu nguồn · `Alert::error` cho lỗi tải, trùng hồ sơ, xung đột và tóm tắt lỗi. App đặt thông báo cạnh vùng liên quan và quản lý lệnh thử lại/đưa focus. [Alert][alert] |
| `Notification / Phản hồi` | `component::notification::Notification`, `component::WindowExt::push_notification` | “Đã ghi sổ vụ việc minh họa” dùng `Notification::success` ở luồng thử. [Notification][notification] |
| `Tag / Warning` và nhãn trạng thái dạng chip | `component::tag::Tag` | `Tag::warning` cho mẫu thư viện. Văn bản kết quả xử lý trong các ô của Sổ vụ việc hiện là chữ trong ô. [Tag][tag] |

## Ánh xạ theo điểm sử dụng

| Trang hoặc vùng FigCraft | Điểm thao tác và component đích |
| --- | --- |
| Sổ vụ việc | “Ghi sổ vụ việc” = Button primary. Mã vụ trong DataTable chọn hàng và cập nhật ngăn xem nhanh. “Mở hồ sơ” = Button primary mở chi tiết đúng vụ đang chọn. “Xóa bộ lọc” trong Empty = Button ghost. Bộ lọc Lĩnh vực = Select. |
| Đối tượng | Tìm họ tên/tổ chức/mã = Input. Bộ lọc Cá nhân/Tổ chức = Select. “Thêm đối tượng” = Button primary. Tên đối tượng trong ô = Button ghost mở hồ sơ. Chi tiết đối tượng = DescriptionList và Table vụ liên quan. Nút “Ghi sổ vụ việc” đi vào bước 1 với lựa chọn đối tượng hiện tại. |
| Biện pháp áp dụng | Input tìm đối tượng, biện pháp hoặc số QĐ. Select lọc nhóm. Số QĐ trong ô = Button ghost mở đúng tab Quyết định, nguồn quay lại do route giữ. |
| Ghi sổ vụ việc | Stepper, RadioGroup ở bước 1, Form ở bước 2, DescriptionList ở bước 3. “Hủy” = Button ghost, “Quay lại” = Button default kèm icon, “Tiếp tục” và “Xác nhận và ghi sổ” = Button primary. Tóm tắt lỗi dùng Alert error với các nút ghost đưa focus đến Field. |
| Chi tiết vụ việc | Mã vụ và hành vi là Label/text. Quay lại = Button ghost. Tổng quan/Biên bản/Quyết định/Tài liệu = bốn Tab của TabBar. Tên đối tượng trong Tổng quan = Button ghost. “Thêm tài liệu” = Button primary mở Sheet, “Đóng” = Button ghost, “Lưu vào hồ sơ” = Button primary. |
| Thêm đối tượng | Cụm Cá nhân/Tổ chức = ButtonGroup + Button. Một lựa chọn hoạt động, nháp giữ khi đổi loại. “Thêm người được ủy quyền”/“Thu gọn” = Button default điều khiển `component::collapsible::Collapsible::open` · form bổ sung dùng Field. “Xác nhận đối tượng” = Button primary. [Collapsible][collapse] |
| Báo cáo | “Biểu mẫu” = Select với bốn mẫu. Frame `Dialog / Chọn biểu mẫu báo cáo` và các nút Mẫu 01–04 chỉ mô phỏng lựa chọn, tương ứng trực tiếp với bốn mục trong popup của Select. Kỳ báo cáo = hai DatePicker đơn. “Tính số liệu” = Button primary, “Tải bảng minh họa” = Button default. Kết quả chỉ tiêu = Button ghost trong Table. Đối soát và quy tắc = Dialog. Mẫu 04 = Empty + Alert warning. |
| Nhập dữ liệu | Vùng tệp nguồn = GroupBox, drop zone ghép API thả/chọn tệp. “Chưa chọn tệp” = Empty. Preview đã chọn = Attachment + Label mô tả trạng thái đọc. |
| Danh mục & quản trị | Bốn danh mục là Button ghost trong Table. “Vai trò và phạm vi” và “Nhật ký thao tác” = Button ghost có Icon. Bấm mở Dialog trong mẫu nghiệp vụ. Bản khung dùng Button disabled với chú thích giới hạn. |
| Đăng nhập minh họa | Form + Input cho tài khoản/mật khẩu, Select cho đơn vị, Button primary “Vào sổ vụ việc”. Bản khung theo đặc tả mở thẳng vào Sổ vụ việc. |
| Trạng thái tương tác | Đang tải = Skeleton + Label. Tải thất bại = Alert error + Button default “Thử lại”. Ngoại tuyến = Alert warning + StatusBar. Thiếu quyền = Alert warning và Button disabled. Trùng hồ sơ/xung đột = Alert error ở bước 3. Chọn dòng và focus là trạng thái của DataTable/Button/Input, dùng cùng vai trò màu sáng/tối. |

### Đối chiếu từng trường nhập

Mỗi trường bên dưới nằm trong `component::form::Field`, trừ bộ lọc trong Toolbar và radio/checkbox có nhãn của chính control. Một hàng liệt kê các trường dùng chung đúng một loại control.

| Nhóm | Nhãn trường trong mockup | Control |
| --- | --- | --- |
| Tìm và lọc | Tìm kiếm hồ sơ toàn cục · Tìm vụ việc · Tìm đối tượng · Tìm đối tượng hoặc biện pháp | `input::Input` + `input::InputState` · tìm toàn cục nằm trong `input::InputGroup` |
| Tìm và lọc | Lĩnh vực của sổ vụ việc · Loại đối tượng · Nhóm biện pháp | `select::Select` + `select::SelectState` |
| Bước 1 | Từng đối tượng vi phạm | `radio::Radio` trong `radio::RadioGroup` |
| Bước 2 | Có biên bản · Nhập khoảng thời gian | `checkbox::Checkbox` |
| Bước 2 · Biên bản | Số biên bản · Người lập · Địa điểm lập · Địa điểm vi phạm ghi trên BB | `input::Input` + `input::InputState` |
| Bước 2 · Biên bản | Ngày lập | `date_picker::DatePicker` + `date_picker::DatePickerState` |
| Bước 2 · Quyết định | Kết quả xử lý · Lĩnh vực · Nguồn phát hiện · Hình thức chính · Hình thức bổ sung | `select::Select` + `select::SelectState` |
| Bước 2 · Quyết định | Ngày vi phạm hoặc Từ ngày/Đến ngày · Ngày ban hành | `date_picker::DatePicker` + `date_picker::DatePickerState` cho từng ô |
| Bước 2 · Quyết định | Địa điểm vi phạm · Cơ quan lưu hồ sơ · Số quyết định · Cơ quan ban hành · Người ký · Chức vụ / chức danh · Văn bản · Điều, khoản, điểm · Biện pháp khắc phục · Biện pháp ngăn chặn · Lý do áp dụng ngăn chặn | `input::Input` + `input::InputState` |
| Bước 2 · Quyết định | Mức phạt (đồng) | `input::NumberInput` + `input::InputState`, chỉ hiện khi hình thức chính là phạt tiền |
| Bước 2 · Quyết định | Hành vi vi phạm · Tình tiết tăng nặng hoặc giảm nhẹ | `input::Textarea` + `input::TextareaState` |
| Bước 2 · Kết quả khác | Số văn bản liên quan | `input::Input` + `input::InputState` |
| Bước 2 · Kết quả khác | Căn cứ và nội dung kết quả | `input::Textarea` + `input::TextareaState` |
| Bước 2 · Chung | Ghi chú | `input::Textarea` + `input::TextareaState` |
| Cá nhân/Đại diện/Ủy quyền | Họ và tên · Số CCCD · Địa chỉ thường trú · Địa chỉ cư trú · Nơi cấp CCCD · Số điện thoại | `input::Input` + `input::InputState`, mỗi nhóm có state riêng |
| Cá nhân/Đại diện/Ủy quyền | Ngày sinh · Ngày cấp CCCD | `date_picker::DatePicker` + `date_picker::DatePickerState` |
| Cá nhân/Đại diện/Ủy quyền | Giới tính | `select::Select` + `select::SelectState` |
| Đại diện/Ủy quyền | Chức vụ của người đại diện · Số văn bản ủy quyền · Phạm vi ủy quyền | `input::Input` + `input::InputState` |
| Tổ chức | Tên tổ chức · Mã số doanh nghiệp · Mã định danh tổ chức · Địa chỉ trụ sở · Số GCN đăng ký kinh doanh · Nơi cấp GCN | `input::Input` + `input::InputState` |
| Tổ chức | Ngày cấp GCN | `date_picker::DatePicker` + `date_picker::DatePickerState` |
| Báo cáo | Biểu mẫu · Đơn vị | `select::Select` + `select::SelectState` |
| Báo cáo | Từ ngày · Đến ngày | `date_picker::DatePicker` + `date_picker::DatePickerState` |
| Sheet tài liệu | Tài liệu | `button::Button` gọi `App::prompt_for_paths` · `label::Label` hoặc `attachment::Attachment` hiển thị tên |
| Sheet tài liệu | Số bút lục | `input::Input` + `input::InputState` |
| Sheet tài liệu | Loại tài liệu | `select::Select` + `select::SelectState` |
| Đăng nhập | Tên tài khoản · Mật khẩu | `input::Input` + `input::InputState`, bật che ký tự cho mật khẩu |
| Đăng nhập | Đơn vị | `select::Select` + `select::SelectState` |

### Biểu tượng và phần đồ họa của control

Dùng `component::Icon::new` với các biến thể `gpui_kit::assets::IconName` sau, hoặc để control render biểu tượng tích hợp. Ánh xạ theo nghĩa · nét vẽ cụ thể theo asset của Kit. Nạp `gpui_kit::assets::Assets` khi khởi tạo ứng dụng. [Icon][icon] · [Catalog Rust của bộ asset][assets]

| Dấu hiệu trong mockup | `assets::IconName` |
| --- | --- |
| Sổ/nhận diện ứng dụng | `BookText` |
| Đối tượng | `Users` |
| Vụ việc đã ghi sổ | `Folder` |
| Biên bản, quyết định, quy tắc, nhật ký | `FileText` |
| Báo cáo và chỉ số tiền | `ChartNoAxesColumn` |
| Nhập, tải bảng minh họa | `Download` |
| Danh mục & quản trị | `Settings` |
| Tìm kiếm | `Search` |
| Thêm/ghi sổ | `Plus` |
| Quay lại/Tiếp tục | `ArrowLeft` / `ArrowRight` |
| Cảnh báo | `TriangleAlert` |
| Xác nhận | `Check` |
| Đóng overlay | `X` |
| Giao diện tối | `Moon` |
| Biện pháp/quyền và phạm vi | `ShieldCheck` |
| Mũi tên Select và lịch DatePicker | `ChevronDown` / `CalendarDays` nếu cần icon rời · mặc định dùng icon tích hợp của control |

## 27 component gốc trong trang “10 · Thư viện GPUI Kit”

ID lấy từ tệp FigCraft hiện hành để đối chiếu khi tên layer lặp. Mẫu thư viện minh họa hình dạng hoặc trạng thái · cách dùng trong từng trang nghiệp vụ nằm ở các bảng trên.

| ID | Component FigCraft | Rust API chính xác |
| --- | --- | --- |
| 28999 | `Button / Primary` | `component::button::Button` + `ButtonVariants::primary` |
| 29002 | `Button / Outline` | `component::button::Button::outline` |
| 29005 | `Button / Focus` | `component::button::Button` ở trạng thái focus bàn phím |
| 29009 | `Button / Disabled` | `component::button::Button` + `component::Disableable::disabled` |
| 29012 | `Input / Search` | `component::input::{Input,InputState}`, tìm toàn cục thêm `InputGroup` |
| 29015 | `Input / Invalid` | `component::input::{Input,InputGroup}` với `InputGroup::invalid` + lỗi ở `component::form::Field::description` |
| 29018 | `Select / Default` | `component::select::{Select,SelectState}` |
| 29021 | `Combobox / Mở rộng` | `component::combobox::{Combobox,ComboboxState}` · mẫu mở rộng trong thư viện khi danh sách cần tìm kiếm |
| 29024 | `DatePicker / Default` | `component::date_picker::{DatePicker,DatePickerState}` |
| 29027 | `NumberInput / VND` | `component::input::{NumberInput,InputState}` |
| 29030 | `Checkbox / Checked` | `component::checkbox::Checkbox::checked` |
| 29033 | `Radio / Selected` | `component::radio::Radio::checked`, hoặc `RadioGroup::selected_index` trong nhóm |
| 29036 | `Tab / Selected` | `component::tab::{Tab,TabBar}`, trạng thái từ `TabBar::selected_index` |
| 29039 | `Stepper / Current` | `component::stepper::{Stepper,StepperItem}`, trạng thái từ `Stepper::selected_index` |
| 29042 | `SidebarMenuItem / Selected` | `component::sidebar::SidebarMenuItem::active` ở mẫu native. Bản khung dùng Button theo hợp đồng bàn phím. |
| 29046 | `DataTable / Selected row` | `component::table::{DataTable,TableState}`, trạng thái qua `TableState::selected_row` / `set_selected_row` |
| 29050 | `Tag / Warning` | `component::tag::Tag::warning` |
| 29053 | `Alert / Warning` | `component::alert::Alert::warning` |
| 29056 | `Alert / Error` | `component::alert::Alert::error` |
| 29059 | `Notification / Success` | `component::notification::Notification::success` + `component::WindowExt::push_notification` |
| 29062 | `Skeleton / Row` | `component::skeleton::Skeleton`, với chiều cao hàng do layout áp dụng |
| 29065 | `Empty / Filter` | `component::empty::{Empty,EmptyHeader,EmptyTitle,EmptyDescription,EmptyContent}` |
| 29068 | `Attachment / File` | `component::attachment::{Attachment,AttachmentContent,AttachmentTitle,AttachmentDescription}` |
| 29071 | `Sheet / Header` | `component::sheet::Sheet::title`, mở qua `component::WindowExt::open_sheet` |
| 29074 | `Dialog / Header` | `component::dialog::Dialog::title` hoặc `DialogHeader` + `DialogTitle` |
| 29077 | `DescriptionList / Entry` | `component::description_list::{DescriptionList,DescriptionItem}` |
| 29080 | `StatusBar / Demo` | `component::status_bar::StatusBar::left` |

[kit]: https://docs.rs/gpui-kit/0.13.0/gpui_kit/
[src]: https://docs.rs/crate/gpui-component/0.13.0/source/src/
[release]: https://github.com/longbridge/gpui-kit/releases/tag/v0.13.0
[assets]: https://docs.rs/gpui-kit-assets/0.13.0/gpui_kit_assets/enum.IconName.html
[mock]: index.html
[contract]: ../../specs/001-create-desktop-shell/contracts/desktop-ui.md
[root]: https://gpui-kit.com/component/root/
[toolbar]: https://gpui-kit.com/component/toolbar/
[titlebar]: https://gpui-kit.com/component/title-bar/
[inputgroup]: https://gpui-kit.com/component/input-group/
[kbd]: https://gpui-kit.com/component/kbd/
[avatar]: https://gpui-kit.com/component/avatar/
[sidebar]: https://gpui-kit.com/component/sidebar/
[theme]: https://gpui-kit.com/component/theme/
[scroll]: https://gpui-kit.com/component/scrollable/
[status]: https://gpui-kit.com/component/status-bar/
[icon]: https://gpui-kit.com/component/icon/
[focus]: https://gpui-kit.com/docs/focus/
[groupbox]: https://gpui-kit.com/component/group-box/
[resize]: https://gpui-kit.com/component/resizable/
[datatable]: https://gpui-kit.com/component/data-table/
[table]: https://gpui-kit.com/component/table/
[desc]: https://gpui-kit.com/component/description-list/
[tabs]: https://gpui-kit.com/component/tabs/
[attachment]: https://gpui-kit.com/component/attachment/
[list]: https://gpui-kit.com/component/list/
[empty]: https://gpui-kit.com/component/empty/
[skeleton]: https://gpui-kit.com/component/skeleton/
[button]: https://gpui-kit.com/component/button/
[form]: https://gpui-kit.com/component/form/
[number]: https://gpui-kit.com/component/number-input/
[textarea]: https://gpui-kit.com/component/textarea/
[select]: https://gpui-kit.com/component/select/
[date]: https://gpui-kit.com/component/date-picker/
[checkbox]: https://gpui-kit.com/component/checkbox/
[radio]: https://gpui-kit.com/component/radio/
[stepper]: https://gpui-kit.com/component/stepper/
[sheet]: https://gpui-kit.com/component/sheet/
[dialog]: https://gpui-kit.com/component/dialog/
[alert]: https://gpui-kit.com/component/alert/
[notification]: https://gpui-kit.com/component/notification/
[tag]: https://gpui-kit.com/component/tag/
[collapse]: https://gpui-kit.com/component/collapsible/
