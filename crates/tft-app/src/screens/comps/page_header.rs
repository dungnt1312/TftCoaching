//! Page header like MetaTFT's: title + one-line explanation on the left, a small "Cập nhật /
//! Phân tích" box on the right.

use crate::design_tokens::{radius, text_size, tokens};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_client;

/// "1234567.0" -> "1.234.567" (Vietnamese thousands separator).
pub fn thousands(value: f64) -> String {
    let digits = format!("{:.0}", value.max(0.));
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// "5 phút trước" / "2 giờ trước".
fn age_label(fetched_at_ms: u64) -> String {
    let minutes = metatft_client::now_ms().saturating_sub(fetched_at_ms) / 60_000;
    if minutes < 1 {
        "vừa xong".into()
    } else if minutes < 60 {
        format!("{minutes} phút trước")
    } else {
        format!("{} giờ trước", minutes / 60)
    }
}

impl CompsScreen {
    pub(crate) fn render_page_header(&self, snapshot: &MetaSnapshot, cx: &App) -> Div {
        let tk = tokens(cx);
        let analysed: f64 = snapshot.comps.iter().map(|c| c.stats.games).sum();
        let info_row = |label: &str, value: String| {
            h_flex()
                .justify_between()
                .gap(px(16.))
                .text_size(px(text_size::caption()))
                .child(div().text_color(tk.text_secondary).child(label.to_string()))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
        };
        h_flex()
            .flex_none()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap_x(px(16.))
            .gap_y(px(8.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(280.))
                    .gap(px(4.))
                    .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).child("Đội hình mạnh nhất"))
                    .child(
                        div()
                            .text_size(px(text_size::caption()))
                            .text_color(tk.text_secondary)
                            .child("Xếp hạng đội hình nên chơi trong meta hiện tại, theo dữ liệu MetaTFT. Bấm vào một đội hình để xem vị trí, lên cấp, phương án và trang bị."),
                    ),
            )
            .child(
                v_flex()
                    .flex_none()
                    .gap(px(2.))
                    .px(px(12.))
                    .py(px(8.))
                    .min_w(px(210.))
                    .rounded(px(radius::LG))
                    .bg(tk.fill_secondary)
                    .child(info_row("Cập nhật:", age_label(snapshot.fetched_at_ms)))
                    .child(info_row("Trận phân tích:", thousands(analysed))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::thousands;

    #[test]
    fn groups_digits() {
        assert_eq!(thousands(0.), "0");
        assert_eq!(thousands(999.), "999");
        assert_eq!(thousands(1000.), "1.000");
        assert_eq!(thousands(2_990_980.), "2.990.980");
    }
}
