//! Numeric inputs of the Tools page: each is a `− value +` stepper bound to one `Field`.

use crate::design_tokens::{text_size, tokens};
use crate::screens::tools_screen::ToolsScreen;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::h_flex;
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Level,
    Gold,
    Mine,
    Others,
    OtherTaken,
    XpLevel,
    XpCurrent,
    Rounds,
}

/// Static description of a field.
pub struct FieldSpec {
    pub label: &'static str,
    pub min: u32,
    pub max: u32,
    pub step: u32,
    pub default: u32,
}

/// Number of fields (size of the value array).
pub const FIELD_COUNT: usize = 8;

impl Field {
    pub fn spec(self) -> FieldSpec {
        let s = |label, min, max, step, default| FieldSpec { label, min, max, step, default };
        match self {
            Field::Level => s("Cấp của tôi", 1, 10, 1, 8),
            Field::Gold => s("Vàng để roll", 0, 300, 10, 30),
            Field::Mine => s("Bản tôi đang giữ", 0, 9, 1, 0),
            Field::Others => s("Bản người khác giữ", 0, 27, 1, 0),
            Field::OtherTaken => s("Bản tướng cùng giá khác đã mất", 0, 200, 5, 0),
            Field::XpLevel => s("Cấp hiện tại", 1, 9, 1, 5),
            Field::XpCurrent => s("XP hiện có", 0, 83, 1, 0),
            Field::Rounds => s("Vòng sẽ qua (+2 XP/vòng)", 0, 12, 1, 0),
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn defaults() -> [u32; FIELD_COUNT] {
        use Field::*;
        let mut v = [0; FIELD_COUNT];
        for f in [Level, Gold, Mine, Others, OtherTaken, XpLevel, XpCurrent, Rounds] {
            v[f.index()] = f.spec().default;
        }
        v
    }
}

/// `label  [−] value [+]` with a fixed-width value cell.
pub fn stepper(this: &ToolsScreen, field: Field, cx: &mut Context<ToolsScreen>) -> Div {
    let tk = tokens(cx);
    let spec = field.spec();
    let value = this.values[field.index()];
    let id = |suffix: &str| SharedString::from(format!("tools-{field:?}-{suffix}"));
    let btn = |suffix: &'static str, text: &'static str, delta: i32, cx: &mut Context<ToolsScreen>| {
        ui_button(id(suffix), ButtonVariant::Secondary, ButtonSize::Sm, true, false, cx)
            .child(text)
            .on_click(cx.listener(move |this, _, _, cx| this.bump(field, delta, cx)))
    };
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .child(div().w(px(190.)).text_size(px(text_size::body())).text_color(tk.text_secondary).child(spec.label))
        .child(btn("dec", "−", -(spec.step as i32), cx))
        .child(div().w(px(44.)).text_center().font_weight(FontWeight::SEMIBOLD).child(value.to_string()))
        .child(btn("inc", "+", spec.step as i32, cx))
}
