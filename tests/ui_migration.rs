use gpui_kit::base::Root;
use gpui_kit::component::{ActiveTheme, WindowExt};
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{
    AppContext, Entity, TestAppContext, VisualTestContext, WindowHandle, point, px, size,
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
                assert!(window.find("numbered-file").visible());
                assert!(window.find("issue-numbered-document").visible());
                window.click("quick-create-case", cx);
                window.render_frame(cx);
                assert!(window.find_by_label("Tên vụ việc mới").visible());
                assert!(window.find("numbering-case-subject").visible());
                assert!(window.find("numbering-add-subject").visible());
            }
        }
        window.within("settings-menu").click("sidebar-item", cx);
        assert_eq!(shell.read(cx).page(), Page::Settings);
        assert!(window.find("choose-storage-directory").visible());
        assert!(window.find("import-database-file").visible());
        for (label, control) in [
            ("Lĩnh vực xử phạt", "add-sector"),
            ("Giao diện", "settings-theme"),
        ] {
            let tab = window.within("settings-tabs").find_by_label(label);
            let path = tab.path();
            let (tab_id, parent) = path.split_last().unwrap();
            let parent_id = parent.last().unwrap().clone();
            window.within(parent_id).click(tab_id.clone(), cx);
            assert!(window.find(control).visible());
        }
        window.click("settings-theme", cx);
        assert!(cx.theme().is_dark());
        assert!(window.try_find("global-search").is_none());
        assert!(window.try_find("nav-reports").is_none());
        assert!(window.try_find("nav-import").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_record_prompts_for_a_subject_before_advancing(cx: &mut TestAppContext) {
    let (window, shell) = open_shell(cx, Ledger::default(), 1024.0);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).selected_case(), None);
        window.click("record-case", cx);
        assert_eq!(shell.read(cx).active_child(), Some(Child::Record));
        window.click("record-next", cx);
        assert!(window.find("form-errors").visible());
        window.click("record-new-subject", cx);
        assert_eq!(shell.read(cx).active_child(), Some(Child::AddSubject));
        window.click("cancel-subject", cx);
        assert_eq!(shell.read(cx).active_child(), Some(Child::Record));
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
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("choose-document").visible());
        assert!(window.find("close-document").visible());
        assert!(window.find("store-document").visible());
        window.press("escape", cx);
        assert!(!window.has_active_sheet(cx));
        assert_eq!(
            shell.read(cx).active_child(),
            Some(Child::Case(case_id, CaseTab::Documents))
        );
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
fn resizing_overlays_preview_and_keeps_editor_footer_visible(cx: &mut TestAppContext) {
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
        window.click("record-cancel", cx);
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
