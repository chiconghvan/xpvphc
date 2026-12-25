use gpui_kit::base::Root;
use gpui_kit::component::{ActiveTheme, WindowExt};
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{
    AppContext, Entity, ScrollDelta, TestAppContext, VisualTestContext, WindowHandle, point, px,
    size,
};
use so_xu_phat::domain::{Ledger, SubjectProfile};
use so_xu_phat::shell::{
    Shell,
    navigation::{CaseTab, Child, Page},
};

fn open_shell(
    cx: &mut TestAppContext,
    ledger: Ledger,
    width: f32,
) -> (WindowHandle<Root>, Entity<Shell>) {
    cx.update(so_xu_phat::init);
    let mut shell = None;
    let window = cx.open_window(size(px(width), px(900.0)), |window, cx| {
        let view = so_xu_phat::build_view(ledger, true, window, cx);
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    VisualTestContext::from_window(window.into(), cx).simulate_accessibility_activation();
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let item = window.within("sidebar").find_by_label("Sổ vụ việc");
        window
            .within(item.path()[item.path().len() - 2].clone())
            .click("sidebar-item", cx);
    })
    .unwrap();
    (window, shell.expect("window built the production shell"))
}

#[gpui_kit::test]
fn lookup_keeps_case_selection_and_restores_the_open_button(cx: &mut TestAppContext) {
    let ledger = so_xu_phat::demo::ledger();
    let first_case = ledger.cases[0].id;
    let query = ledger.cases[1].decision().unwrap().number.clone();
    let target = ledger.cases[1].id;
    let (window, shell) = open_shell(cx, ledger, 1440.0);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).selected_case(), Some(first_case));
        let sidebar = window.within("sidebar").find_by_label("Đối tượng");
        let preview = window.find("case-preview");
        assert!(preview.bounds().origin.x > sidebar.bounds().origin.x);

        window.click("lookup-input-nav-cases", cx);
        window.input(&query, cx);
        window.press("enter", cx);
    })
    .unwrap();

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).selected_case(), Some(target));
        assert_eq!(shell.read(cx).active_child(), None);

        window.click("open-case", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(target, CaseTab::Overview))
        );
        window.press("escape", cx);
        assert_eq!(shell.read(cx).active_child(), None);
        assert_eq!(shell.read(cx).selected_case(), Some(target));
        window.press("enter", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(target, CaseTab::Overview))
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn sidebar_header_toggles_the_kit_sidebar(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, so_xu_phat::demo::ledger(), 1440.0);
    let visual = VisualTestContext::from_window(handle.into(), cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let title = window.find("app-title").bounds();
        let toggle = window.find("collapse").bounds();
        assert!(toggle.right() <= title.origin.x);
        let expanded = window.find("table").bounds();
        window.find_by_label("Thu gọn thanh bên");
        window.click("collapse", cx);
        window.find_by_label("Mở rộng thanh bên");
        assert!(window.try_find("app-title").is_none());
        let heading = window.find("sidebar-heading").bounds();
        assert_eq!(
            window.find("collapse").bounds().center().x,
            heading.center().x
        );
        assert!(window.find("table").bounds().size.width > expanded.size.width);
        window.click("collapse", cx);
        window.find_by_label("Thu gọn thanh bên");
        assert!(window.find("app-title").visible());
        assert_eq!(
            window.find("table").bounds().size.width,
            expanded.size.width
        );
    })
    .unwrap();

    visual.simulate_resize(size(px(320.0), px(420.0)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Mở rộng thanh bên");
        let table = window.find("table").bounds();
        window.click("collapse", cx);
        let overlay = window.find("sidebar-overlay").bounds();
        assert!(overlay.right() > table.origin.x && overlay.right() < px(320.0));
        assert_eq!(window.find("table").bounds(), table);
        window.press("escape", cx);
        assert!(window.try_find("sidebar-overlay").is_none());
        window.click("collapse", cx);
        let item = window
            .within("sidebar")
            .find_by_label(Page::Subjects.label());
        window
            .within(item.path()[item.path().len() - 2].clone())
            .click("sidebar-item", cx);
        assert_eq!(shell.read(cx).page(), Page::Subjects);
        assert!(window.try_find("sidebar-overlay").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn sidebar_and_settings_remain_available_below_the_old_minimum(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, so_xu_phat::demo::ledger(), 680.0);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("change-theme").is_none());
        for page in [
            Page::Subjects,
            Page::Measures,
            Page::NumberedDocuments,
            Page::Trash,
        ] {
            let item = window.within("sidebar").find_by_label(page.label());
            assert!(item.visible());
            let row = item.path()[item.path().len() - 2].clone();
            window.within(row).click("sidebar-item", cx);
            assert_eq!(shell.read(cx).page(), page);
            if page == Page::Measures {
                assert!(window.find("table").bounds().origin.y < px(200.0));
            }
            if page == Page::NumberedDocuments {
                assert!(window.find("new-numbered-document").visible());
                window.click("new-numbered-document", cx);
                assert_eq!(shell.read(cx).active_child(), None);
            }
        }
        window.within("settings-menu").click("sidebar-item", cx);
        assert_eq!(shell.read(cx).page(), Page::Settings);
        let database_path = window.find("storage-database-path");
        let directory_path = window.find("storage-directory-path");
        let folder = window.find("choose-storage-directory");
        let file = window.find("import-database-file");
        assert_eq!(
            database_path.label(),
            Some("Tệp cơ sở dữ liệu đang dùng, chỉ đọc")
        );
        assert_eq!(
            directory_path.label(),
            Some("Thư mục lưu trữ của ứng dụng, chỉ đọc")
        );
        assert_eq!(folder.label(), Some("Chọn thư mục lưu trữ…"));
        assert_eq!(file.label(), Some("Mở tệp SQLite…"));
        assert!(database_path.bounds().bottom() < directory_path.bounds().top());
        assert_eq!(
            database_path.bounds().left(),
            directory_path.bounds().left()
        );
        assert_eq!(folder.bounds().right(), file.bounds().right());
        assert!(window.try_find("database-drop").is_none());
        for (id, path, picker) in [
            ("storage-database-path", database_path, file),
            ("storage-directory-path", directory_path, folder),
        ] {
            assert_eq!(path.bounds().center().y, picker.bounds().center().y);
            assert!(path.bounds().right() < picker.bounds().left());
            let value = path.value().unwrap().to_owned();
            window.click(id, cx);
            window.input("không được sửa đường dẫn", cx);
            assert_eq!(window.find(id).value(), Some(value.as_str()));
        }
        for (label, control) in [
            ("Lĩnh vực xử phạt", "add-sector"),
            ("Giao diện", "settings-theme"),
        ] {
            let tab = window.within("settings-tabs").find_by_label(label);
            let path = tab.path();
            let (tab_id, parent) = path.split_last().unwrap();
            let parent_id = parent.last().unwrap().clone();
            window.within(parent_id).click(tab_id.clone(), cx);
            let button = window.find(control);
            assert!(button.visible());
            if control == "add-sector" {
                assert_eq!(button.label(), Some("Thêm lĩnh vực"));
                let tab = window.within("settings-tabs").find_by_label(label);
                assert!(button.bounds().bottom() < tab.bounds().top());
                assert!(window.find("table").bounds().top() - tab.bounds().bottom() < px(20.0));
            }
        }
        window.click("settings-theme-dark", cx);
        assert!(cx.theme().is_dark());
        assert!(window.try_find("global-search").is_none());
        assert!(window.try_find("nav-reports").is_none());
        assert!(window.try_find("nav-import").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn record_needs_only_a_case_name_with_an_empty_subject_list(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, Ledger::default(), 1024.0);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).selected_case(), None);
        window.click("record-case", cx);
        assert_eq!(shell.read(cx).active_child(), Some(Child::Record));
        assert!(window.find("record-new-subject").visible());
        window.click("record-next", cx);
        assert!(window.try_find("form-errors").is_none());
        window.click("record-next", cx);
        assert!(window.find("form-errors").visible());
        window.click("case-name", cx);
        window.input("Vụ việc chỉ có tên", cx);
        window.click("record-next", cx);
        window.click("record-next", cx);
        assert!(matches!(
            shell.read(cx).active_child(),
            Some(Child::Case(_, CaseTab::Overview))
        ));
    })
    .unwrap();
}

#[gpui_kit::test]
fn duplicate_cccd_marks_the_person_identity_field_invalid(cx: &mut TestAppContext) {
    let ledger = so_xu_phat::demo::ledger();
    let identity_number = ledger
        .subjects
        .iter()
        .find_map(|subject| match &subject.profile {
            SubjectProfile::Individual(person) => Some(person.identity_number.clone()),
            SubjectProfile::Organization(_) => None,
        })
        .unwrap();
    let (window, _) = open_shell(cx, ledger, 1440.0);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let subjects_page = window
            .within("sidebar")
            .find_by_label(Page::Subjects.label());
        let row = subjects_page.path()[subjects_page.path().len() - 2].clone();
        window.within(row).click("sidebar-item", cx);
        window.render_frame(cx);
        window.click("add-subject", cx);
        window.render_frame(cx);
        window.click("person-id", cx);
        window.input(&identity_number, cx);
        window.click("save-subject", cx);
        window.render_frame(cx);
        assert!(window.find("person-id-validation").visible());
        assert!(window.find("form-errors").visible());
        window.click("back", cx);
        assert!(window.has_active_dialog(cx));
        window.click("keep-editing", cx);
        assert!(window.find("person-id-validation").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn records_can_start_with_an_accent_insensitive_subject_search(cx: &mut TestAppContext) {
    let ledger = so_xu_phat::demo::ledger();
    let (window, shell) = open_shell(cx, ledger, 1440.0);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("record-case", cx);
        window.click("record-subject", cx);
        window.input("sao sang", cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window.into(), |_, window, cx| {
        window.press("enter", cx);
    })
    .unwrap();

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let picker = window.find("record-subject");
        assert!(
            picker
                .value()
                .is_some_and(|value| value.contains("Sao Sáng"))
        );
        window.click("record-next", cx);
        assert_eq!(shell.read(cx).active_child(), Some(Child::Record));
        assert!(window.find("has-minutes").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn case_and_subject_profiles_expose_edit_and_delete_commands(cx: &mut TestAppContext) {
    let ledger = so_xu_phat::demo::ledger();
    let case_id = ledger.cases[0].id;
    let subject_id = ledger.cases[0].parties[0].id;
    let (window, shell) = open_shell(cx, ledger, 1440.0);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("global-search").is_none());
        assert!(window.find("case-preview").visible());
        window.click("preview-edit-case", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::EditCase(case_id))
        );
        window.press("escape", cx);
        window.click("preview-delete-case", cx);
        assert!(window.has_active_dialog(cx));
        window.press("escape", cx);
        assert!(!window.has_active_dialog(cx));

        window.click("open-case", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(case_id, CaseTab::Overview))
        );
        window.click(format!("case-party-{subject_id}"), cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Subject(subject_id))
        );
        window.render_frame(cx);
        assert!(window.find(format!("related-{}", case_id)).visible());
        window.press("escape", cx);

        let subject_page = window
            .within("sidebar")
            .find_by_label(Page::Subjects.label());
        let row = subject_page.path()[subject_page.path().len() - 2].clone();
        window.within(row).click("sidebar-item", cx);
        window.render_frame(cx);
        assert!(window.find("subject-preview").visible());
        window.click("preview-edit-subject", cx);
        assert!(matches!(
            shell.read(cx).active_child(),
            Some(Child::EditSubject(_))
        ));
        window.press("escape", cx);
        window.click("preview-delete-subject", cx);
        assert!(window.has_active_dialog(cx));
        window.press("escape", cx);
        assert!(!window.has_active_dialog(cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn document_sheet_fits_a_narrow_case_profile(cx: &mut TestAppContext) {
    let ledger = so_xu_phat::demo::ledger();
    let case_id = ledger.cases[0].id;
    let (handle, shell) = open_shell(cx, ledger, 1440.0);
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("tai-lieu-ho-so.pdf");
    std::fs::write(&file, b"%PDF-1.4 test fixture").unwrap();

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("open-case", cx);
        let tab = window
            .within("case-tabs")
            .find_by_label(CaseTab::Documents.label());
        let path = tab.path();
        let (tab_id, parent) = path.split_last().unwrap();
        window
            .within(parent.last().unwrap().clone())
            .click(tab_id.clone(), cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(case_id, CaseTab::Documents))
        );
        window.click("add-document", cx);
        assert!(window.has_active_sheet(cx));
    })
    .unwrap();

    let visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_resize(size(px(360.0), px(420.0)));
    let settle_sheet = |cx: &mut TestAppContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(160));
        cx.run_until_parked();
    };
    settle_sheet(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("choose-document").visible());
        assert!(window.try_find("close-document").is_none());
        let close = window.within("sheet-content").find("close");
        let save = window.find("store-document");
        assert!(save.visible() && close.visible());
        assert!(save.bounds().right() < close.bounds().left());
        assert_eq!(save.bounds().center().y, close.bounds().center().y);
        assert!(save.bounds().bottom() < window.find("file-kind").bounds().top());
        window.press("escape", cx);
        assert!(!window.has_active_sheet(cx));
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(case_id, CaseTab::Documents))
        );
        window.click("add-document", cx);
    })
    .unwrap();
    settle_sheet(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("choose-document", cx);
    })
    .unwrap();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("store-document", cx);
        assert!(!window.has_active_sheet(cx));
        assert!(window.find_by_label("Mở tệp tai-lieu-ho-so.pdf").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn docked_preview_keeps_its_width_and_keyboard_commands(cx: &mut TestAppContext) {
    let ledger = so_xu_phat::demo::ledger();
    let first_case = ledger.cases[0].id;
    let (window, shell) = open_shell(cx, ledger, 1024.0);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let table = window.find("table").bounds();
        let preview = window.find("case-preview").bounds();
        assert!(preview.origin.x >= table.right());
        assert_eq!(preview.origin.y, table.origin.y);

        let handle = point(preview.origin.x - px(1.0), preview.origin.y + px(80.0));
        window.drag(handle, handle + point(px(40.0), px(0.0)), cx);
        let resized_width = window.find("case-preview").bounds().size.width;
        assert!(resized_width < preview.size.width);

        window.click("hide-case-preview", cx);
        assert!(window.try_find("case-preview").is_none());
        assert!(window.find("table").bounds().size.width > table.size.width);
        assert_eq!(shell.read(cx).selected_case(), Some(first_case));

        window.press("space", cx);
        let reopened = window.find("case-preview");
        assert!(reopened.visible());
        assert_eq!(reopened.bounds().size.width, resized_width);
        window.press("escape", cx);
        assert!(window.try_find("case-preview").is_none());

        window.press("enter", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(first_case, CaseTab::Overview))
        );
        window.press("escape", cx);
        assert_eq!(shell.read(cx).active_child(), None);
        window.click("show-case-preview", cx);
        assert!(window.find("case-preview").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn resizing_overlays_preview_and_keeps_editor_header_visible(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, so_xu_phat::demo::ledger(), 1440.0);
    let visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_resize(size(px(640.0), px(420.0)));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let table = window.find("table").bounds();
        let preview = window.find("case-preview").bounds();
        assert!(preview.origin.x < table.right());
        assert!(preview.right() <= px(640.0));
        window.click("hide-case-preview", cx);
        window.press("space", cx);
        assert!(window.find("case-preview").visible());
        window.press("escape", cx);
        assert!(window.try_find("case-preview").is_none());

        window.click("record-case", cx);
        assert_eq!(shell.read(cx).active_child(), Some(Child::Record));
        assert!(window.find("record-next").bounds().bottom() <= px(420.0));
        window.click("back", cx);
        window.click("show-case-preview", cx);
    })
    .unwrap();

    visual.simulate_resize(size(px(1440.0), px(900.0)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let table = window.find("table").bounds();
        let preview = window.find("case-preview").bounds();
        assert!(preview.origin.x >= table.right());
    })
    .unwrap();
}

#[gpui_kit::test]
fn every_lookup_preview_resizes_when_docked_or_overlaid(cx: &mut TestAppContext) {
    let mut ledger = so_xu_phat::demo::ledger();
    ledger.cases[1].trashed = true;
    let (handle, _) = open_shell(cx, ledger, 1440.0);
    let visual = VisualTestContext::from_window(handle.into(), cx);

    for (width, height) in [(1440.0, 900.0), (640.0, 420.0), (320.0, 420.0)] {
        visual.simulate_resize(size(px(width), px(height)));
        cx.update_window(handle.into(), |_, window, cx| {
            for (page, name) in [
                (Page::Cases, "case"),
                (Page::Subjects, "subject"),
                (Page::Trash, "trash"),
            ] {
                window.render_frame(cx);
                let item = window.within("sidebar").find_by_label(page.label());
                window
                    .within(item.path()[item.path().len() - 2].clone())
                    .click("sidebar-item", cx);
                let id = format!("{name}-preview");
                let starting = window.find(id.clone()).bounds();
                let seam = point(starting.origin.x - px(1.0), starting.origin.y + px(60.0));
                window.drag(seam, seam + point(px(16.0), px(0.0)), cx);
                let narrower = window.find(id.clone()).bounds();
                assert!(
                    narrower.size.width < starting.size.width,
                    "{name} at {width}"
                );
                assert_eq!(narrower.right(), starting.right());

                let seam = point(narrower.origin.x - px(1.0), narrower.origin.y + px(60.0));
                window.drag(seam, seam - point(px(12.0), px(0.0)), cx);
                let wider = window.find(id.clone()).bounds();
                assert!(wider.size.width > narrower.size.width, "{name} at {width}");
                assert!(wider.right() <= px(width));

                window.click(format!("hide-{name}-preview"), cx);
                assert!(window.try_find(id.clone()).is_none());
                window.click(format!("show-{name}-preview"), cx);
                assert_eq!(window.find(id).bounds().size.width, wider.size.width);
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn record_primary_action_stays_visible_at_supported_window_sizes(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(cx, so_xu_phat::demo::ledger(), 1440.0);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("record-case", cx);
        window.click("record-next", cx);
    })
    .unwrap();
    let visual = VisualTestContext::from_window(handle.into(), cx);
    for (width, height) in [(1440., 900.), (1024., 768.), (640., 420.), (320., 240.)] {
        visual.simulate_resize(size(px(width), px(height)));
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            let button = window.find("record-next");
            assert!(button.visible(), "primary action at {width}×{height}");
            assert!(button.bounds().right() <= px(width));
            assert!(button.bounds().bottom() <= px(height));
            assert_eq!(
                button.bounds().center().y,
                window.find("back").bounds().center().y
            );
            assert_eq!(
                button.bounds().center().y,
                window.find("record-previous").bounds().center().y
            );
            assert!(window.try_find("record-cancel").is_none());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn numbering_combines_dropped_scan_pages_into_one_stored_pdf(cx: &mut TestAppContext) {
    use gpui_kit::{ExternalPaths, FileDropEvent, InputEvent};
    use so_xu_phat::shell::settings::AppSettings;
    use so_xu_phat::store::LocalStore;

    let directory = tempfile::tempdir().unwrap();
    let scans = (1..=2)
        .map(|page| {
            let path = directory.path().join(format!("{page:02}.png"));
            image::DynamicImage::new_rgb8(100, 120).save(&path).unwrap();
            path
        })
        .collect::<Vec<_>>();
    let store = LocalStore::open(directory.path()).unwrap();
    let settings = AppSettings {
        storage_directory: directory.path().to_owned(),
        active_database_file: Some(store.path().to_owned()),
        ..AppSettings::default()
    };
    cx.update(so_xu_phat::init);
    let handle = cx.open_window(size(px(1440.0), px(900.0)), |window, cx| {
        Root::new(
            so_xu_phat::build_view_with_store(
                store.load().unwrap(),
                store.clone(),
                settings,
                window,
                cx,
            ),
            window,
            cx,
        )
    });
    VisualTestContext::from_window(handle.into(), cx).simulate_accessibility_activation();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let item = window
            .within("sidebar")
            .find_by_label(Page::NumberedDocuments.label());
        window
            .within(item.path()[item.path().len() - 2].clone())
            .click("sidebar-item", cx);
        window.click("new-numbered-document", cx);
        window.click_at("quick-create-case", point(px(10.0), px(10.0)), cx);
        window.click("case-name", cx);
        window.input("Vụ việc scan nhiều trang", cx);
        window.click("summary", cx);
        window.input("Biên bản scan", cx);
        window.within("numbering-kind").click("input", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
        let position = window.find("numbering-file-drop").bounds().center();
        for event in [
            FileDropEvent::Entered {
                position,
                paths: ExternalPaths(scans.iter().cloned().collect()),
            },
            FileDropEvent::Pending { position },
            FileDropEvent::Submit { position },
            FileDropEvent::Ended,
        ] {
            window.dispatch_event(event.to_platform_input(), cx);
            window.render_frame(cx);
        }
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("issue-numbered-document", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let documents = store.numbered_documents().unwrap();
    assert_eq!(documents.len(), 1);
    assert_eq!(documents[0].number, 1);
    let pdf = lopdf::Document::load(directory.path().join(&documents[0].relative_path)).unwrap();
    assert_eq!(pdf.get_pages().len(), 2);
}

#[gpui_kit::test]
fn numbered_document_form_saves_a_dropped_file_and_restores_the_list(cx: &mut TestAppContext) {
    use gpui_kit::{FileDropEvent, InputEvent};
    use so_xu_phat::domain::NumberedDocumentKind;
    use so_xu_phat::shell::settings::AppSettings;
    use so_xu_phat::store::LocalStore;

    fn drop_file(window: &mut gpui_kit::Window, file: &std::path::Path, cx: &mut gpui_kit::App) {
        let position = window.find("numbering-file-drop").bounds().center();
        window.dispatch_event(
            FileDropEvent::Entered {
                position,
                paths: gpui_kit::ExternalPaths(std::iter::once(file.to_owned()).collect()),
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        window.dispatch_event(FileDropEvent::Pending { position }.to_platform_input(), cx);
        window.render_frame(cx);
        assert!(cx.has_active_drag());
        window.dispatch_event(FileDropEvent::Submit { position }.to_platform_input(), cx);
        window.dispatch_event(FileDropEvent::Ended.to_platform_input(), cx);
        window.render_frame(cx);
        assert!(window.find("remove-numbered-file").visible());
    }

    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("van-ban.pdf");
    std::fs::write(&file, b"%PDF-1.4 test fixture").unwrap();
    let store = LocalStore::open(directory.path()).unwrap();
    let settings = AppSettings {
        storage_directory: directory.path().join("thu-muc-luu-tru"),
        active_database_file: Some(store.path().to_owned()),
        window_size: Some([1440.0, 900.0]),
        ..AppSettings::default()
    };
    let expected_directory = settings.storage_directory.to_string_lossy().into_owned();
    cx.update(so_xu_phat::init);
    let mut shell = None;
    let handle = cx.open_window(size(px(1440.0), px(900.0)), |window, cx| {
        let view = so_xu_phat::build_view_with_store(
            store.load().unwrap(),
            store.clone(),
            settings,
            window,
            cx,
        );
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    let shell = shell.unwrap();
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_accessibility_activation();

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.within("settings-menu").click("sidebar-item", cx);
        assert_eq!(
            window.find("storage-database-path").value(),
            store.path().to_str()
        );
        assert_eq!(
            window.find("storage-directory-path").value(),
            Some(expected_directory.as_str())
        );
        let tab = window.within("settings-tabs").find_by_label("Sổ văn bản");
        let (tab_id, parent) = tab.path().split_last().unwrap();
        window
            .within(parent.last().unwrap().clone())
            .click(tab_id.clone(), cx);
        let add = window.find("add-document-book");
        assert_eq!(add.label(), Some("Tạo sổ văn bản"));
        let tab = window.within("settings-tabs").find_by_label("Sổ văn bản");
        assert!(add.bounds().bottom() < tab.bounds().top());
        window.click("add-document-book", cx);
        window.click("catalog-name", cx);
        window.input("Sổ văn bản kiểm tra", cx);
        window.click("catalog-save", cx);
        assert_eq!(store.document_books().unwrap().len(), 2);
        assert_eq!(
            store.document_books().unwrap()[0].name,
            "Sổ văn bản kiểm tra"
        );
        assert_eq!(store.document_books().unwrap()[0].code, "S002");

        let item = window
            .within("sidebar")
            .find_by_label(Page::NumberedDocuments.label());
        let row = item.path()[item.path().len() - 2].clone();
        window.within(row).click("sidebar-item", cx);
        window.click("new-numbered-document", cx);
        assert_eq!(shell.read(cx).active_child(), Some(Child::NumberDocument));
        window.click("issue-numbered-document", cx);
        assert!(store.numbered_documents().unwrap().is_empty());
        assert_eq!(shell.read(cx).active_child(), Some(Child::NumberDocument));

        window.click_at("quick-create-case", point(px(10.0), px(10.0)), cx);
        window.click("case-name", cx);
        window.input("Kiểm tra cấp số", cx);
        window.click("summary", cx);
        window.input("Thông báo kiểm tra", cx);

        drop_file(window, &file, cx);
        window.click("issue-numbered-document", cx);
        assert!(store.numbered_documents().unwrap().is_empty());
        assert!(store.load().unwrap().cases.is_empty());
        window.within("numbering-kind").click("input", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        assert_eq!(window.find("numbering-kind").value(), Some("BB VPHC"));
        window.click("issue-numbered-document", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        let documents = store.numbered_documents().unwrap();
        assert_eq!(documents.len(), 1);
        assert_eq!(documents[0].file_name, "van-ban.pdf");
        assert_eq!(documents[0].book_id, store.document_books().unwrap()[0].id);
        assert_eq!(documents[0].number, 1);
        assert_eq!(
            documents[0].kind,
            Some(NumberedDocumentKind::ViolationMinutes)
        );
        assert!(documents[0].numbered_at.is_some());
        assert_eq!(documents[0].summary, "Thông báo kiểm tra");
        assert_eq!(shell.read(cx).active_child(), None);

        let preview = window.find("numbered-document-preview").bounds();
        assert!(preview.origin.x >= window.find("table").bounds().right());
        assert!(window.try_find("numbered-document-actions").is_none());

        window.click("numbered-document-search", cx);
        window.input("bb vphc", cx);
        window.click_at("table", point(px(100.0), px(55.0)), cx);
        window.press("escape", cx);
        assert!(window.try_find("numbered-document-preview").is_none());
        window.press("space", cx);
        window
            .within("numbered-document-preview")
            .click("open-numbered-case", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(documents[0].case_id, CaseTab::Overview))
        );
        let tab = window.within("case-tabs").find_by_label("BB VPHC");
        let (tab_id, parent) = tab.path().split_last().unwrap();
        window
            .within(parent.last().unwrap().clone())
            .click(tab_id.clone(), cx);
        let card = window.within(format!("case-file-{}", documents[0].attachment_id.unwrap()));
        let metadata = format!("BB VPHC · Số 1 · {}", documents[0].numbering_date_label());
        assert_eq!(
            card.find("file-description").value(),
            Some(metadata.as_str())
        );
        window.press("escape", cx);
        window.click("hide-numbered-document-preview", cx);
        window.press("enter", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(documents[0].case_id, CaseTab::Overview))
        );
        window.press("escape", cx);
        window.click("show-numbered-document-preview", cx);
        window.click("preview-save-numbered-document", cx);
        window.click("preview-edit-numbered-document", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::EditNumberedDocument)
        );
        window.render_frame(cx);
        assert!(window.find_by_label("Mở tệp van-ban.pdf").visible());
        window.click("summary", cx);
        window.press("cmd-a", cx);
        window.input("Thông báo đã cập nhật", cx);
        window.within("numbering-kind").click("input", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    let copy = directory.path().join("ban-sao.pdf");
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| Some(copy.clone()));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        assert_eq!(window.find("numbering-kind").value(), Some("QĐ XPHC"));
        window.click("issue-numbered-document", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(std::fs::read(&copy).unwrap(), std::fs::read(&file).unwrap());
    assert_eq!(
        store.numbered_documents().unwrap()[0].summary,
        "Thông báo đã cập nhật"
    );

    let document = store.numbered_documents().unwrap().remove(0);
    assert_eq!(document.kind, Some(NumberedDocumentKind::SanctionDecision));
    let stored_file = directory.path().join(&document.relative_path);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("preview-edit-numbered-document", cx);
        window.click(format!("delete-numbered-file-{}", document.id), cx);
        assert!(window.has_active_dialog(cx));
        window.click("cancel-delete-file", cx);
        assert!(stored_file.is_file());
        window.click(format!("delete-numbered-file-{}", document.id), cx);
        window.click("confirm-delete-file", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!stored_file.exists());
    assert!(file.is_file());
    let detached = store.numbered_documents().unwrap().remove(0);
    assert_eq!(detached.id, document.id);
    assert_eq!(detached.number, document.number);
    assert_eq!(detached.kind, document.kind);
    assert_eq!(detached.numbered_at, document.numbered_at);
    assert!(detached.attachment_id.is_none());
    assert!(detached.relative_path.is_empty());
    assert!(
        store
            .load()
            .unwrap()
            .case(document.case_id)
            .unwrap()
            .attachments
            .is_empty()
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find(format!("delete-numbered-file-{}", document.id))
                .is_none()
        );
        drop_file(window, &file, cx);
        window.click("issue-numbered-document", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let reattached = store.numbered_documents().unwrap().remove(0);
    assert_eq!(reattached.id, document.id);
    assert_eq!(reattached.kind, document.kind);
    assert_eq!(reattached.numbered_at, document.numbered_at);
    assert_ne!(reattached.attachment_id, document.attachment_id);
    assert!(directory.path().join(reattached.relative_path).is_file());
    assert_eq!(
        store
            .load()
            .unwrap()
            .case(document.case_id)
            .unwrap()
            .attachments
            .len(),
        1
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("new-numbered-document", cx);
        window.within("numbering-book").click("input", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.click_at("quick-create-case", point(px(10.0), px(10.0)), cx);
        window.click("case-name", cx);
        window.input("Vụ việc ở sổ mặc định", cx);
        window.click("summary", cx);
        window.input("Văn bản ở sổ mặc định", cx);
        window.within("numbering-kind").click("input", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("issue-numbered-document", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let documents = store.numbered_documents().unwrap();
    assert_eq!(documents.len(), 2);
    let without_file = documents
        .iter()
        .find(|document| document.book_id == so_xu_phat::domain::DEFAULT_DOCUMENT_BOOK_ID)
        .unwrap();
    assert_eq!(without_file.number, 1);
    assert_eq!(without_file.attachment_id, None);
    assert!(without_file.file_name.is_empty());
    assert!(without_file.relative_path.is_empty());
    let ledger = store.load().unwrap();
    assert!(
        ledger
            .case(without_file.case_id)
            .unwrap()
            .attachments
            .is_empty()
    );

    visual.simulate_resize(size(px(320.0), px(240.0)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let preview = window.find("numbered-document-preview").bounds();
        assert!(preview.origin.x < window.find("table").bounds().right());
        assert!(preview.right() <= px(320.0));
        window.click("hide-numbered-document-preview", cx);
        assert!(window.try_find("numbered-document-preview").is_none());
        window.click("show-numbered-document-preview", cx);
        assert_eq!(window.find("numbered-document-preview").bounds(), preview);
        window.click("new-numbered-document", cx);
        let submit = window.find("issue-numbered-document").bounds();
        assert!(submit.bottom() <= px(240.0) && submit.right() <= px(320.0));
        assert_eq!(submit.center().y, window.find("back").bounds().center().y);
        assert!(window.try_find("cancel-numbered-document").is_none());
        let viewport = window.find("page-scroll").bounds();
        let track = window.find("page-scrollbar").bounds();
        assert_eq!(track.right(), viewport.right());
        assert_eq!(track.top(), viewport.top());
        assert_eq!(track.bottom(), viewport.bottom());
        let summary = window.find("summary").bounds();
        assert!(summary.right() <= track.left());

        window.scroll(
            "page-scroll",
            ScrollDelta::Pixels(point(px(0.0), px(-24.0))),
            cx,
        );
        let scrolled = window.find("summary").bounds();
        assert!(scrolled.top() < summary.top());
        let thumb = point(track.center().x, track.top() + px(16.0));
        window.drag(thumb, thumb + point(px(0.0), px(40.0)), cx);
        assert!(window.find("summary").bounds().top() < scrolled.top());
        assert_eq!(window.find("page-scrollbar").bounds(), track);
        assert_eq!(window.find("issue-numbered-document").bounds(), submit);
        window.press("escape", cx);
        assert_eq!(shell.read(cx).active_child(), None);
    })
    .unwrap();

    visual.simulate_resize(size(px(1440.0), px(900.0)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("preview-delete-numbered-document", cx);
        assert!(window.has_active_dialog(cx));
        window.click("cancel-delete-numbered-document", cx);
        assert_eq!(store.numbered_documents().unwrap().len(), 2);
        window.click("preview-delete-numbered-document", cx);
        window.click("confirm-delete-numbered-document", cx);
        assert_eq!(store.numbered_documents().unwrap()[0].id, reattached.id);
        assert!(window.try_find("numbered-document-preview").is_none());
    })
    .unwrap();

    // Legacy numbered documents have an issue date but no recorded numbering time.
    rusqlite::Connection::open(store.path())
        .unwrap()
        .execute(
            "UPDATE numbered_documents SET issue_date='2026-12-09', numbered_at='' WHERE id=?1",
            [reattached.id.to_string()],
        )
        .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        for page in [Page::Cases, Page::NumberedDocuments] {
            let item = window.within("sidebar").find_by_label(page.label());
            let row = item.path()[item.path().len() - 2].clone();
            window.within(row).click("sidebar-item", cx);
        }
        window.click_at("table", point(px(100.0), px(55.0)), cx);
        window.press("enter", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(reattached.case_id, CaseTab::Overview))
        );
        let tab = window.within("case-tabs").find_by_label("QĐ XPHC");
        let (tab_id, parent) = tab.path().split_last().unwrap();
        window
            .within(parent.last().unwrap().clone())
            .click(tab_id.clone(), cx);
        let card = window.within(format!("case-file-{}", reattached.attachment_id.unwrap()));
        assert_eq!(
            card.find("file-description").value(),
            Some("QĐ XPHC · Số 1 · 09/12/2026")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn case_preview_and_tabs_show_the_same_files_in_their_respective_groups(cx: &mut TestAppContext) {
    use so_xu_phat::domain::{Attachment, Id};
    let mut ledger = so_xu_phat::demo::ledger();
    let case = &mut ledger.cases[0];
    case.minutes = None;
    let case_id = case.id;
    let minutes = Id::new_v4();
    let related = Id::new_v4();
    case.attachments = vec![
        Attachment {
            id: minutes,
            name: "bien-ban-moi.pdf".into(),
            document_type: "Biên bản VPHC".into(),
            folio: "01".into(),
            bytes: 1,
            sha256: String::new(),
        },
        Attachment {
            id: related,
            name: "bien-ban-cu.pdf".into(),
            document_type: "Biên bản".into(),
            folio: String::new(),
            bytes: 1,
            sha256: String::new(),
        },
    ];
    let (handle, shell) = open_shell(cx, ledger, 1440.0);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .within("case-preview")
                .try_find(format!("case-file-{minutes}"))
                .is_some()
        );
        assert!(
            window
                .within("case-preview")
                .try_find(format!("case-file-{related}"))
                .is_some()
        );
        let preview = window.within("case-preview");
        preview.find_by_label("Mở tệp bien-ban-moi.pdf");
        preview.find_by_label("Lưu tệp bien-ban-moi.pdf");
        window.click("open-case", cx);
        for (tab, file, other) in [
            (CaseTab::Minutes, minutes, related),
            (CaseTab::Documents, related, minutes),
        ] {
            let item = window.within("case-tabs").find_by_label(tab.label());
            let (id, parent) = item.path().split_last().unwrap();
            window
                .within(parent.last().unwrap().clone())
                .click(id.clone(), cx);
            window.render_frame(cx);
            assert_eq!(
                shell.read(cx).active_child(),
                Some(Child::Case(case_id, tab))
            );
            assert!(window.try_find(format!("case-file-{file}")).is_some());
            assert!(window.try_find(format!("case-file-{other}")).is_none());
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn trash_preview_opens_read_only_and_can_restore_or_purge(cx: &mut TestAppContext) {
    let mut ledger = so_xu_phat::demo::ledger();
    let restored = ledger.cases[0].id;
    let purged = ledger.cases[1].id;
    ledger.cases[0].trashed = true;
    ledger.cases[1].trashed = true;
    let (handle, shell) = open_shell(cx, ledger, 1440.0);
    cx.update_window(handle.into(), |_, window, cx| {
        let item = window.within("sidebar").find_by_label(Page::Trash.label());
        window
            .within(item.path()[item.path().len() - 2].clone())
            .click("sidebar-item", cx);
        window.render_frame(cx);
        assert!(window.find("trash-preview").visible());
        window.within("trash-preview").click("open-case", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(restored, CaseTab::Overview))
        );
        assert!(window.try_find("edit-case").is_none());
        window.click(format!("restore-case-{restored}"), cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).active_child(), None);
        window.click(format!("purge-case-{purged}"), cx);
        assert!(window.has_active_dialog(cx));
        window.click("confirm-purge", cx);
        window.render_frame(cx);
        assert!(window.try_find("trash-preview").is_none());
        assert!(window.try_find(format!("purge-case-{purged}")).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn excel_import_renders_review_and_writes_only_after_confirmation(cx: &mut TestAppContext) {
    use gpui_kit::{ExternalPaths, FileDropEvent, InputEvent};
    use rust_xlsxwriter::Workbook;
    use so_xu_phat::shell::settings::AppSettings;
    use so_xu_phat::store::LocalStore;

    fn drop_workbook(
        window: &mut gpui_kit::Window,
        file: &std::path::Path,
        cx: &mut gpui_kit::App,
    ) {
        let position = window.find("excel-drop").bounds().center();
        for event in [
            FileDropEvent::Entered {
                position,
                paths: ExternalPaths(std::iter::once(file.to_owned()).collect()),
            },
            FileDropEvent::Pending { position },
            FileDropEvent::Submit { position },
            FileDropEvent::Ended,
        ] {
            window.dispatch_event(event.to_platform_input(), cx);
            window.render_frame(cx);
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ca-nhan.xlsx");
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet().set_name("Cá nhân").unwrap();
    for (col, label) in [
        "Họ và tên *",
        "Ngày sinh *",
        "Giới tính",
        "Số CCCD *",
        "Ngày cấp CCCD",
        "Nơi cấp CCCD",
        "Địa chỉ thường trú",
        "Địa chỉ cư trú",
        "Số điện thoại",
    ]
    .into_iter()
    .enumerate()
    {
        sheet.write_string(0, col as u16, label).unwrap();
    }
    for (col, value) in ["Người Kiểm Thử", "30/04/1990", "Nam", "001090000099"]
        .into_iter()
        .enumerate()
    {
        sheet.write_string(1, col as u16, value).unwrap();
    }
    sheet.write_string(1, 6, "Địa chỉ kiểm thử").unwrap();
    workbook.save(&path).unwrap();

    let invalid_path = dir.path().join("khong-hop-le.xlsx");
    let sheet = workbook.worksheet_from_index(0).unwrap();
    sheet.write_string(1, 3, "123").unwrap();
    workbook.save(&invalid_path).unwrap();

    let store = LocalStore::open(dir.path()).unwrap();
    let settings = AppSettings {
        storage_directory: dir.path().to_owned(),
        active_database_file: Some(store.path().to_owned()),
        ..AppSettings::default()
    };
    cx.update(so_xu_phat::init);
    let handle = cx.open_window(size(px(1440.0), px(900.0)), |window, cx| {
        let shell = so_xu_phat::build_view_with_store(
            store.load().unwrap(),
            store.clone(),
            settings,
            window,
            cx,
        );
        Root::new(shell, window, cx)
    });
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_accessibility_activation();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let item = window.within("sidebar").find_by_label("Cài đặt");
        window
            .within(item.path()[item.path().len() - 2].clone())
            .click("sidebar-item", cx);
        let tab = window.find_by_label("Nhập Excel");
        window.click(tab.path().last().unwrap().clone(), cx);
        assert!(window.find_by_label("Tải mẫu Excel…").visible());
        assert!(window.find_by_label("Chọn tệp Excel…").visible());
        drop_workbook(window, &invalid_path, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Dữ liệu rà soát").visible());
        assert!(window.find_by_label("Xác nhận nhập").visible());
        window.click("excel-confirm", cx);
        assert!(store.load().unwrap().subjects.is_empty());
        window.click("excel-back", cx);
        drop_workbook(window, &path, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let table = window.find_by_label("Dữ liệu rà soát").bounds();
        let cell = window.find_by_label("Người Kiểm Thử").bounds();
        window.click_at("table", cell.center() - table.origin, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("excel-close-detail").visible());
        assert!(
            window.find("Cá nhân!A2").bounds().bottom() <= window.find("Cá nhân!B2").bounds().top()
        );
        let name = window.within("Cá nhân!A2").find("excel-field-value");
        assert!(name.visible());
        assert_eq!(name.value(), Some("Người Kiểm Thử"));
        let heading = window.find("excel-row-title").bounds();
        let first_field = window.find("Cá nhân!A2").bounds();
        assert!((px(0.0)..=px(16.0)).contains(&(first_field.top() - heading.bottom())));
        let pane = window.find("excel-row-preview").bounds();
        let seam = point(pane.origin.x - px(1.0), pane.origin.y + px(60.0));
        window.drag(seam, seam - point(px(72.0), px(0.0)), cx);
        let wider = window.find("excel-row-preview").bounds();
        assert!(wider.size.width > pane.size.width);
        assert_eq!(wider.right(), pane.right());
        let seam = point(wider.origin.x - px(1.0), wider.origin.y + px(60.0));
        window.drag(seam, seam + point(px(32.0), px(0.0)), cx);
        let adjusted = window.find("excel-row-preview").bounds();
        assert!(adjusted.size.width < wider.size.width);
        window.click("excel-close-detail", cx);
        window.click("excel-details", cx);
        assert_eq!(
            window.find("excel-row-preview").bounds().size.width,
            adjusted.size.width,
        );
        window.double_click("Cá nhân!A2", cx);
        assert!(window.find("excel-apply-cell").visible());
        window.input(" Sẽ hủy", cx);
        window.press("escape", cx);
        assert!(window.try_find("excel-apply-cell").is_none());
        assert!(window.find("excel-close-detail").visible());
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        so_xu_phat::shell::theme::apply(gpui_kit::component::ThemeMode::Dark, cx);
    });
    visual.simulate_resize(size(px(320.0), px(240.0)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("excel-confirm").bounds().bottom() <= px(240.0));
    })
    .unwrap();
    visual.simulate_resize(size(px(550.0), px(620.0)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Dữ liệu rà soát").visible());
        assert!(store.load().unwrap().subjects.is_empty());
        let table = window.find_by_label("Dữ liệu rà soát").bounds();
        let cell = window.find_by_label("Người Kiểm Thử").bounds();
        window.click_at("table", cell.center() - table.origin, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("excel-details").visible());
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("excel-row-preview").visible());
        let pane = window.find("excel-row-preview").bounds();
        let seam = point(pane.origin.x - px(1.0), pane.origin.y + px(60.0));
        window.drag(seam, seam + point(px(40.0), px(0.0)), cx);
        let narrower = window.find("excel-row-preview").bounds();
        assert!(narrower.size.width < pane.size.width);
        assert_eq!(narrower.right(), pane.right());
        let seam = point(narrower.origin.x - px(1.0), narrower.origin.y + px(60.0));
        window.drag(seam, seam - point(px(20.0), px(0.0)), cx);
        let resized = window.find("excel-row-preview").bounds();
        assert!(
            resized.size.width > narrower.size.width,
            "{pane:?} {narrower:?} {resized:?}"
        );
        window.double_click("Cá nhân!A2", cx);
        assert!(window.find("excel-apply-cell").visible());
        window.press("escape", cx);
        assert!(window.try_find("excel-apply-cell").is_none());
        assert!(window.find("excel-row-preview").visible());
        window.double_click("Cá nhân!A2", cx);
        window.press("cmd-a", cx);
        window.press("backspace", cx);
        window.input("Người Đã Sửa", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("excel-apply-cell").is_none());
        assert!(window.find_by_label("Người Đã Sửa").visible());
        assert!(store.load().unwrap().subjects.is_empty());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("excel-row-preview").is_none());
        assert!(window.find_by_label("Xác nhận nhập 1 đối tượng").visible());
        window.click("excel-confirm", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Hồ sơ đã nhập").visible());
        assert_eq!(store.load().unwrap().subjects.len(), 1);
        assert_eq!(store.load().unwrap().subjects[0].code, "DT-000001");
        assert_eq!(store.load().unwrap().subjects[0].name(), "Người Đã Sửa");
        window.click("excel-open-ledger", cx);
        assert!(window.find_by_label("Danh sách đối tượng").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn numbering_reviews_docx_before_creating_the_subject_and_case(cx: &mut TestAppContext) {
    use gpui_kit::{ElementId, ExternalPaths, FileDropEvent, InputEvent};
    use so_xu_phat::{
        domain::NumberedDocumentKind, shell::settings::AppSettings, store::LocalStore,
    };
    use std::io::Write;

    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("biên bản thử.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    let paragraphs = [
        "Số: 20/BB-VPHC",
        "BIÊN BẢN VI PHẠM HÀNH CHÍNH",
        "Hôm nay, ngày 10 tháng 10 năm 2025 tại địa điểm lập",
        "Tiến hành lập biên bản vi phạm hành chính đối với tổ chức có tên sau đây:",
        "Mã số doanh nghiệp: 0123456789",
        "Đã có các hành vi vi phạm hành chính: Hành vi đã duyệt",
    ];
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#).unwrap();
    for paragraph in paragraphs {
        write!(zip, "<w:p><w:r><w:t>{paragraph}</w:t></w:r></w:p>").unwrap();
    }
    write!(zip, "</w:body></w:document>").unwrap();
    zip.finish().unwrap();

    let store = LocalStore::open(directory.path()).unwrap();
    let settings = AppSettings {
        storage_directory: directory.path().to_owned(),
        active_database_file: Some(store.path().to_owned()),
        ..AppSettings::default()
    };
    cx.update(so_xu_phat::init);
    let handle = cx.open_window(size(px(1360.), px(900.)), |window, cx| {
        Root::new(
            so_xu_phat::build_view_with_store(
                store.load().unwrap(),
                store.clone(),
                settings,
                window,
                cx,
            ),
            window,
            cx,
        )
    });
    VisualTestContext::from_window(handle.into(), cx).simulate_accessibility_activation();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let item = window
            .within("sidebar")
            .find_by_label(Page::NumberedDocuments.label());
        let row = item.path()[item.path().len() - 2].clone();
        window.within(row).click("sidebar-item", cx);
        window.click("new-numbered-document", cx);
        window.click_at("quick-create-case", point(px(10.), px(10.)), cx);
        window.click("case-name", cx);
        window.input("Vụ việc có biên bản", cx);
        window.click("summary", cx);
        window.input("Biên bản đã duyệt", cx);
        let position = window.find("numbering-file-drop").bounds().center();
        window.dispatch_event(
            FileDropEvent::Entered {
                position,
                paths: ExternalPaths(std::iter::once(file).collect()),
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        window.dispatch_event(FileDropEvent::Pending { position }.to_platform_input(), cx);
        window.render_frame(cx);
        window.dispatch_event(FileDropEvent::Submit { position }.to_platform_input(), cx);
        window.dispatch_event(FileDropEvent::Ended.to_platform_input(), cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        assert!(window.find("approve-numbered-import").visible());
        assert!(store.load().unwrap().cases.is_empty());
        let organization = ElementId::NamedChild(
            std::sync::Arc::new(ElementId::from("import-0-Some(0)-0")),
            "value".into(),
        );
        window.click(organization, cx);
        window.input("Công ty Mẫu", cx);
        window.click(("import-select-party-fields", 0usize), cx);
        window.press("escape", cx);
        assert!(!window.has_active_dialog(cx));
    })
    .unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("review-numbered-file", cx);
    })
    .unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("approve-numbered-import", cx);
        assert_eq!(window.find("numbering-kind").value(), Some("BB VPHC"));
        assert!(store.load().unwrap().subjects.is_empty());
    })
    .unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("issue-numbered-document", cx);
    })
    .unwrap();
    cx.run_until_parked();

    let issued = store.numbered_documents().unwrap().remove(0);
    assert_eq!(issued.kind, Some(NumberedDocumentKind::ViolationMinutes));
    assert_eq!(issued.number, 1);
    let ledger = store.load().unwrap();
    let case = ledger.case(issued.case_id).unwrap();
    assert_eq!(case.behavior, "Hành vi đã duyệt");
    let minutes = case.minutes.as_ref().unwrap();
    assert_eq!(minutes.number, issued.display_number());
    assert_eq!(minutes.date, Some(issued.issue_date));
    assert_eq!(
        ledger.subject(case.parties[0].id).unwrap().name(),
        "Công ty Mẫu"
    );
}

#[gpui_kit::test]
fn dashboard_and_status_stay_inside_the_workspace(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(cx, so_xu_phat::demo::ledger(), 1440.);
    let visual = VisualTestContext::from_window(handle.into(), cx);
    cx.update_window(handle.into(), |_, window, cx| {
        let item = window.within("sidebar").find_by_label("Tổng quan");
        window
            .within(item.path()[item.path().len() - 2].clone())
            .click("sidebar-item", cx);
        assert_eq!(shell.read(cx).page(), Page::Dashboard);
        assert!(window.find("dashboard-period").visible());
        assert!(window.find("dashboard-sector").visible());
        assert_eq!(window.find("dashboard-reset").label(), Some("Đặt lại"));
        assert!(window.try_find("detail-table-Lĩnh vực").is_none());
        assert!(window.try_find("detail-table-Kết quả").is_none());
        assert!(window.try_find("nav-import").is_none());
    })
    .unwrap();
    for (width, height) in [
        (1920., 1080.),
        (1440., 900.),
        (1024., 768.),
        (800., 600.),
        (640., 480.),
        (320., 240.),
    ] {
        visual.simulate_resize(size(px(width), px(height)));
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            let stats = window.find("dashboard-stats").bounds();
            let chart = window.find("dashboard-chart").bounds();
            if width >= 1024. {
                assert!(stats.right() < chart.origin.x);
                assert_eq!(stats.origin.y, chart.origin.y);
                assert_eq!(stats.size.height, chart.size.height);
            } else if width <= 640. {
                assert!(stats.bottom() < chart.origin.y);
            }
            let status = window.find("app-status-bar").bounds();
            let content = window.find("page-content").bounds();
            assert!(status.origin.x >= content.origin.x);
            assert!(status.origin.y >= content.bottom());
            assert!(status.bottom() <= px(height));
            assert!(status.size.height > px(0.));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn preview_actions_and_open_record_use_separate_rows(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(cx, so_xu_phat::demo::ledger(), 1440.);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let edit = window.find("preview-edit-case").bounds();
        let delete = window.find("preview-delete-case").bounds();
        let hide = window.find("hide-case-preview").bounds();
        let open = window.find("open-case").bounds();
        let code = window.find("preview-case-code").bounds();
        assert!(edit.right() <= delete.left());
        assert!(delete.right() <= hide.left());
        assert_eq!(edit.center().y, hide.center().y);
        assert!(open.top() >= hide.bottom());
        assert!((open.center().y - code.center().y).abs() <= px(1.));
        assert!(open.left() >= code.right());
        assert!(open.right() <= window.find("case-preview").bounds().right());
    })
    .unwrap();
}

#[gpui_kit::test]
fn case_fine_inputs_group_thousands_and_save_whole_dong(cx: &mut TestAppContext) {
    let mut ledger = so_xu_phat::demo::ledger();
    ledger.cases[0].name = "Vụ việc kiểm thử tiền phạt".into();
    let case_id = ledger.cases[0].id;
    if let so_xu_phat::domain::Outcome::Sanctioned(decision) = &mut ledger.cases[0].outcome {
        let measure = &mut decision.measures[0];
        measure.sanction_kind = Some(so_xu_phat::domain::SanctionKind::Fine);
        measure.fine = Some(1_250_000);
    }
    let (handle, shell) = open_shell(cx, ledger, 1440.);
    VisualTestContext::from_window(handle.into(), cx).simulate_resize(size(px(1440.), px(1800.)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("preview-edit-case", cx);
        assert_eq!(window.find("fine").value(), Some("2.500.000"));
        assert_eq!(window.find("extra-fine").value(), Some("1.250.000"));
        window.click("fine", cx);
        window.press("cmd-a", cx);
    })
    .unwrap();
    for digit in ["1", "2", "3", "4", "5", "6", "7"] {
        cx.update_window(handle.into(), |_, window, cx| window.input(digit, cx))
            .unwrap();
    }
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("fine").value(), Some("1.234.567"));
        window.click("extra-fine", cx);
        window.press("cmd-a", cx);
        window.input("2.345.678", cx);
        assert_eq!(window.find("extra-fine").value(), Some("2.345.678"));
        window.click("record-next", cx);
        window.click("record-next", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(case_id, CaseTab::Overview))
        );
        window.click("edit-case", cx);
        assert_eq!(window.find("fine").value(), Some("1.234.567"));
        assert_eq!(window.find("extra-fine").value(), Some("2.345.678"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn case_overview_shows_the_outcome_and_links_to_the_decision(cx: &mut TestAppContext) {
    let ledger = so_xu_phat::demo::ledger();
    let case = ledger.cases[0].id;
    let (window, shell) = open_shell(cx, ledger, 1440.);
    cx.update_window(window.into(), |_, window, cx| {
        window.click("open-case", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(case, CaseTab::Overview))
        );
        assert!(window.find("case-decision-summary").visible());
        assert!(window.find("case-fine-summary").visible());
        window.click("overview-show-decision", cx);
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(case, CaseTab::Decision))
        );
        assert!(window.find("case-decision-summary").visible());
    })
    .unwrap();
}
