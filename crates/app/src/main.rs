use app::AppModel;
use gpui::prelude::*;
use gpui::{Application, AppContext, Model, ViewContext, Window, WindowOptions};

fn main() {
    Application::new().run(|cx: &mut AppContext| {
        let app_model = cx.new_model(|_| AppModel::new());
        cx.open_window(WindowOptions::default(), |cx| {
            root_view(cx, app_model.clone())
        })
        .unwrap();
    });
}

fn root_view(cx: &mut ViewContext<'_, Window>, _app: Model<AppModel>) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .size_full()
        .child(
            div()
                .flex()
                .flex_col()
                .w_64()
                .bg(rgb(0x2d2d2d))
                .p_4()
                .text_color(rgb(0xffffff))
                .child("Navigation")
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .bg(rgb(0x1e1e1e))
                .p_4()
                .text_color(rgb(0xffffff))
                .child("Editor")
        )
        .child(
            div()
                .flex()
                .flex_col()
                .w_64()
                .bg(rgb(0x252525))
                .p_4()
                .text_color(rgb(0xffffff))
                .child("Sidebar")
        )
}