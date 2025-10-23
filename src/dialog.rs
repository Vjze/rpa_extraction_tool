use makepad_widgets::*;
live_design!(
    use link::theme::*;
    use link::shaders::*;
    use link::widgets::*;


    pub ErrorDialog = {{ErrorDialog}} {
        width: Fit,
        height: Fit,

        wrapper = <RoundedShadowView> {
            flow: Down
            width: 600
            height: Fit
            padding: {top: 25, right: 25 bottom: 25 left: 25}
            spacing: 15

            title = <View> {
                width: Fill,
                height: Fit,
                flow: Right
                padding: {top: 0, bottom: 15}
                align: {x: 0.5, y: 0.0}
                <Label> {
                    text: "提示"
                    draw_text: {
                        text_style: <THEME_FONT_BOLD>{font_size: 16},
                        color: #000
                    }
                }
            }
            body = <View> {
                width: Fill,
                height: Fit,
                flow: Down,
                spacing: 40,
                // show_bg: true,


                prompt = <Label> {
                    width: Fill
                    draw_text: {
                        text_style: <THEME_FONT_REGULAR>{
                            font_size: 14,
                        },
                        color: #000
                        wrap: Word
                    }
                    text: "提示内容"
                }
                <View> {
                    width: Fill, height: Fit
                    flow: Right,
                    align: {x: 1.0, y: 1.0}
                    spacing: 20



                    accept_button = <Button> {
                        width: 100
                        height: 30
                        padding: {left: 15, right: 15}

                        text: "确定"
                        draw_text:{
                            color: #000
                        }
                    }
                }
            }
        }

    }
);
#[derive(Clone)]
pub struct ErrorDialogProps {
    pub error_text: String,
}
// 添加 ErrorDialog 结构体和实现
#[derive(Live, LiveHook, Widget)]
pub struct ErrorDialog {
    #[deref]
    view: View,
}
#[derive(Clone, Debug, DefaultNone)]
pub enum ErrprModalAction {
    None,
    Close,
}
impl Widget for ErrorDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        self.widget_match_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}
impl WidgetMatchEvent for ErrorDialog {
    fn handle_actions(&mut self, _cx: &mut Cx, actions: &Actions, _scope: &mut Scope) {
        let accept_button = self.button(id!(accept_button));
        let accept_button_clicked = accept_button.clicked(actions);
        if accept_button_clicked {
            Cx::post_action(ErrprModalAction::Close);
        }
    }
}
impl ErrorDialog {
    fn initialize_with_data(&mut self, cx: &mut Cx, error_text: String) {
        self.label(id!(prompt)).set_text(cx, &error_text);
    }
}

impl ErrorDialogRef {
    pub fn initialize_with_data(&self, cx: &mut Cx, error_text: String) {
        if let Some(mut inner) = self.borrow_mut() {
            inner.initialize_with_data(cx, error_text);
        }
    }
}
