use super::*;
use chrono::Datelike;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::{chart::BarChart, status_bar::StatusBar};
use widgets::section;

fn stats_share(bars: usize) -> f32 {
    match bars {
        0..=3 => 0.50,
        4..=6 => 0.45,
        7..=9 => 0.40,
        10..=12 => 0.35,
        _ => 0.30,
    }
}

#[derive(Default)]
pub(super) struct DashboardData {
    count: usize,
    subjects: usize,
    sanctioned: usize,
    fine: i64,
    months: std::collections::BTreeMap<String, usize>,
    missing: usize,
}

impl DashboardData {
    fn calculate(
        ledger: &Ledger,
        period: usize,
        sector: &Option<String>,
        now: chrono::NaiveDate,
    ) -> Self {
        let cases: Vec<_> = ledger
            .cases
            .iter()
            .filter(|c| !c.trashed)
            .filter(|c| {
                if period == 0 {
                    return true;
                }
                c.period.start.or(c.period.end).is_some_and(|d| {
                    d.year() == now.year()
                        && match period {
                            2 => d.month0() / 3 == now.month0() / 3,
                            3 => d.month() == now.month(),
                            _ => true,
                        }
                })
            })
            .filter(|c| sector.as_ref().is_none_or(|sector| &c.sector == sector))
            .collect();
        let subjects = cases
            .iter()
            .flat_map(|c| c.parties.iter().map(|p| p.id))
            .collect::<std::collections::HashSet<_>>()
            .len();
        let mut months = std::collections::BTreeMap::<String, usize>::new();
        let mut missing = 0;
        for case in &cases {
            if let Some(date) = case.period.start.or(case.period.end) {
                *months
                    .entry(format!("{:04}-{:02}", date.year(), date.month()))
                    .or_default() += 1;
            } else {
                missing += 1;
            }
        }

        Self {
            count: cases.len(),
            subjects,
            sanctioned: cases
                .iter()
                .filter(|case| case.decision().is_some())
                .count(),
            fine: cases.iter().map(|case| case.fine()).sum(),
            months,
            missing,
        }
    }
}

pub(super) type DashboardCache = std::cell::RefCell<
    Option<(
        (usize, Option<String>, chrono::NaiveDate),
        std::rc::Rc<DashboardData>,
    )>,
>;

impl Shell {
    pub(super) fn render_status_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let page = self.navigation.page();
        let info = if let Some(child) = self.navigation.child() {
            match child {
                Child::Record => self.record.as_ref().map_or_else(
                    || child.label().to_owned(),
                    |draft| format!("Bước {}/3", draft.step + 1),
                ),
                Child::Case(id, _) | Child::EditCase(id) => self
                    .ledger
                    .case(id)
                    .map(|c| {
                        format!(
                            "{} · {} đối tượng · {} tệp",
                            c.code,
                            c.parties.len(),
                            c.attachments.len()
                        )
                    })
                    .unwrap_or_default(),
                _ => child.label().to_owned(),
            }
        } else {
            match page {
                Page::Cases | Page::Subjects | Page::Measures | Page::Trash => {
                    let table = self.lookup(page).table.read(cx);
                    let unit = match page {
                        Page::Subjects => "đối tượng",
                        Page::Measures => "biện pháp",
                        _ => "vụ việc",
                    };
                    let shown = table.delegate().rows.len();
                    let total = match page {
                        Page::Cases | Page::Trash => self
                            .ledger
                            .cases
                            .iter()
                            .filter(|case| case.trashed == (page == Page::Trash))
                            .count(),
                        Page::Subjects => self.ledger.subjects.len(),
                        _ => shown,
                    };
                    format!(
                        "{} {}{}",
                        if shown == total {
                            shown.to_string()
                        } else {
                            format!("{shown} / {total}")
                        },
                        unit,
                        if table.selected_row().is_some() {
                            " · Đã chọn 1"
                        } else {
                            ""
                        }
                    )
                }
                Page::NumberedDocuments => self.numbered_documents.status_summary(cx),
                Page::Dashboard => format!(
                    "{} vụ việc · {} đối tượng",
                    self.ledger.cases.iter().filter(|c| !c.trashed).count(),
                    self.ledger.subjects.len()
                ),
                Page::Settings
                    if self.settings_tab == super::settings::SettingsTab::ExcelImport =>
                {
                    self.excel_import.status_summary()
                }
                _ => page.label().to_owned(),
            }
        };
        div().id("app-status-bar").test_support().flex_none().child(
            StatusBar::new()
                .left(div().min_w_0().truncate().child(info))
                .right(
                    div()
                        .truncate()
                        .child(self.banner.clone().unwrap_or_else(|| {
                            if self.form_busy() {
                                "Đang xử lý…".into()
                            } else if self
                                .navigation
                                .child()
                                .zip(self.draft_baselines.last())
                                .is_some_and(|(child, baseline)| {
                                    self.form_snapshot(child, cx) != *baseline
                                })
                            {
                                "Chưa lưu thay đổi".into()
                            } else if self.local_store.is_some() {
                                "Sẵn sàng · SQLite".into()
                            } else {
                                "Chưa kết nối kho dữ liệu".into()
                            }
                        })),
                ),
        )
    }

    pub(super) fn render_dashboard(&self, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let now = crate::now_in_vietnam().date_naive();
        let key = (self.dashboard_period, self.dashboard_sector.clone(), now);
        let data = {
            let mut cache = self.dashboard_cache.borrow_mut();
            if cache.as_ref().is_none_or(|(old, _)| old != &key) {
                *cache = Some((
                    key,
                    std::rc::Rc::new(DashboardData::calculate(
                        &self.ledger,
                        self.dashboard_period,
                        &self.dashboard_sector,
                        now,
                    )),
                ));
            }
            cache.as_ref().unwrap().1.clone()
        };
        let compact = width < cx.theme().font_size * 30.;
        let weak = cx.weak_entity();
        let toolbar = h_flex().gap_2().flex_wrap().child(
            Button::new("dashboard-period")
                .small()
                .outline()
                .label(
                    ["Tất cả thời gian", "Năm này", "Quý này", "Tháng này"][self.dashboard_period],
                )
                .dropdown_menu(move |menu, _, _| {
                    ["Tất cả thời gian", "Năm này", "Quý này", "Tháng này"]
                        .into_iter()
                        .enumerate()
                        .fold(menu, |menu, (i, label)| {
                            let weak = weak.clone();
                            menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                                let _ = weak.update(cx, |shell, cx| {
                                    shell.dashboard_period = i;
                                    cx.notify();
                                });
                            }))
                        })
                }),
        );
        let weak = cx.weak_entity();
        let sector_options = self.settings.sectors.clone();
        let sector_menu = Button::new("dashboard-sector")
            .small()
            .outline()
            .tooltip("Lọc theo lĩnh vực")
            .accessibility_label("Lọc theo lĩnh vực")
            .when(compact, |button| button.label("Lĩnh vực"))
            .when(!compact, |button| {
                button.label(
                    self.dashboard_sector
                        .clone()
                        .unwrap_or_else(|| "Tất cả lĩnh vực".into()),
                )
            })
            .dropdown_menu(move |menu, _, _| {
                std::iter::once(None)
                    .chain(sector_options.iter().cloned().map(Some))
                    .fold(menu, |menu, sector| {
                        let weak = weak.clone();
                        menu.item(
                            PopupMenuItem::new(
                                sector.clone().unwrap_or_else(|| "Tất cả lĩnh vực".into()),
                            )
                            .on_click(move |_, _, cx| {
                                let _ = weak.update(cx, |shell, cx| {
                                    shell.dashboard_sector = sector.clone();
                                    cx.notify();
                                });
                            }),
                        )
                    })
            });
        let mut series = std::collections::BTreeMap::<String, usize>::new();
        for (month, count) in &data.months {
            let label = if self.dashboard_quarters {
                let month_number = month[5..].parse::<usize>().expect("formatted month");
                format!("{} Q{}", &month[..4], (month_number - 1) / 3 + 1)
            } else {
                month.clone()
            };
            *series.entry(label).or_default() += count;
        }
        let series: Vec<_> = series.into_iter().collect();
        let rem = cx.theme().font_size;
        let stacked = width < rem * 42.;
        let share = stats_share(series.len());
        let metric = |title: &'static str, value: String| {
            v_flex()
                .id(title)
                .min_w_0()
                .flex_1()
                .justify_center()
                .gap_1()
                .p_3()
                .border_1()
                .border_color(cx.theme().border)
                .rounded(cx.theme().radius)
                .child(caption(title, cx))
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
        };
        let stats = section(
            "Thống kê",
            v_flex()
                .gap_2()
                .flex_grow(1.)
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .flex_grow(1.)
                        .when(width < rem * 21., |row| row.flex_col())
                        .child(metric("Tổng vụ việc", data.count.to_string()))
                        .child(metric("Đối tượng", data.subjects.to_string())),
                )
                .child(metric("Đã xử phạt", data.sanctioned.to_string()))
                .child(metric("Tổng tiền phạt", format!("{} đ", money(data.fine)))),
        )
        .min_w_0()
        .when(!stacked, |panel| {
            panel.flex_basis(gpui_kit::relative(share)).min_w(rems(19.))
        });
        let chart_width = if stacked {
            width
        } else {
            (width * (1. - share)).min(width - rem * 19.)
        };
        let plot = div().min_h(rems(18.)).flex_grow(1.).w_full();
        let plot = if series.is_empty() {
            plot.flex()
                .items_center()
                .justify_center()
                .child(caption("Không có dữ liệu trong kỳ", cx))
        } else {
            let show_values = chart_width >= rem * (5. + series.len() as f32 * 3.);
            let mut chart = BarChart::new(series)
                .accessibility_label("Số vụ việc theo thời gian")
                .band(|v: &(String, usize)| v.0.clone())
                .value(|v| v.1 as f64)
                .band_tick_count(((chart_width / rem - 5.) / 5.).max(1.) as usize)
                .padding_inner(0.32)
                .padding_outer(0.16)
                .max_band_width(rem * 6.)
                .value_axis(true);
            if show_values {
                chart = chart.label(|v| v.1.to_string());
            }
            plot.child(chart)
        };
        let panels = div()
            .flex()
            .gap_4()
            .when(stacked, |row| row.flex_col())
            .child(stats.id("dashboard-stats").test_support())
            .child(
                section("Vụ việc theo thời gian", plot)
                    .id("dashboard-chart")
                    .test_support()
                    .min_w_0()
                    .when(!stacked, |panel| panel.flex_1()),
            );
        let body = v_flex()
            .gap_2()
            .child(panels)
            .when(data.missing > 0, |body| {
                body.child(caption(
                    format!("{} vụ việc chưa có ngày vi phạm", data.missing),
                    cx,
                ))
            });
        v_flex()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(scene_header("Tổng quan", cx))
            .child(
                toolbar
                    .child(sector_menu)
                    .child(
                        Button::new("dashboard-grouping")
                            .small()
                            .outline()
                            .label(if self.dashboard_quarters {
                                "Theo quý"
                            } else {
                                "Theo tháng"
                            })
                            .on_click(cx.listener(|shell, _, _, cx| {
                                shell.dashboard_quarters = !shell.dashboard_quarters;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("dashboard-reset")
                            .small()
                            .outline()
                            .label("Đặt lại")
                            .tooltip("Đặt lại bộ lọc")
                            .on_click(cx.listener(|shell, _, _, cx| {
                                shell.dashboard_period = 1;
                                shell.dashboard_sector = None;
                                shell.dashboard_quarters = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(widgets::scene_body(&self.scroll, body))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn dashboard_panel_proportions() {
        for (range, share) in [
            (0..=3, 0.50),
            (4..=6, 0.45),
            (7..=9, 0.40),
            (10..=12, 0.35),
            (13..=24, 0.30),
        ] {
            for bars in range {
                assert_eq!(stats_share(bars), share);
            }
        }
    }

    #[test]
    fn totals_exclude_trash_and_deduplicate_subjects() {
        let mut ledger = crate::demo::ledger();
        let mut case = ledger.cases[0].clone();
        case.trashed = false;
        case.period.start = NaiveDate::from_ymd_opt(2026, 12, 1);
        case.period.end = None;
        case.sector = "A".into();
        let mut duplicate = case.clone();
        duplicate.id = Id::new_v4();
        let mut deleted = case.clone();
        deleted.id = Id::new_v4();
        deleted.trashed = true;
        ledger.cases = vec![case.clone(), duplicate, deleted];
        let now = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let data = DashboardData::calculate(&ledger, 1, &None, now);
        assert_eq!(data.count, 2);
        assert_eq!(data.subjects, case.parties.len());
        assert_eq!(data.fine, case.fine() * 2);
        assert_eq!(data.months.get("2026-12"), Some(&2));
        assert_eq!(
            DashboardData::calculate(&ledger, 1, &Some("B".into()), now).count,
            0
        );
    }

    #[test]
    fn date_filters_handle_missing_start_end_and_empty_ledgers() {
        let mut ledger = crate::demo::ledger();
        let mut case = ledger.cases[0].clone();
        case.trashed = false;
        case.period.start = None;
        case.period.end = None;
        ledger.cases = vec![case];
        let now = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        assert_eq!(DashboardData::calculate(&ledger, 0, &None, now).missing, 1);
        assert_eq!(DashboardData::calculate(&ledger, 1, &None, now).count, 0);
        ledger.cases[0].period.end = NaiveDate::from_ymd_opt(2026, 10, 1);
        assert_eq!(DashboardData::calculate(&ledger, 2, &None, now).count, 1);
        assert_eq!(DashboardData::calculate(&ledger, 3, &None, now).count, 0);
        ledger.cases.clear();
        assert_eq!(DashboardData::calculate(&ledger, 0, &None, now).fine, 0);
    }
}
