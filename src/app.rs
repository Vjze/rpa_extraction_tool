use std::path::PathBuf;
use anyhow::Result;
use makepad_widgets::*;
use tokio::runtime::Runtime;
// use tokio::runtime::Runtime;
// use tokio::runtime::Runtime;

use crate::{
    dialog::{self, ErrprModalAction},
    enums::{UnrpaState, UnrparcError}, 
    // unrpa_rayon::run_export,
    unrpa_rayon_tokio::run_export,
};

live_design!(
    use link::theme::*;
    use link::shaders::*;
    use link::widgets::*;
    use crate::dialog::*;

    App = {{App}} {
        ui : <Window>{
                // block_signal_event: true;
                // show_bg: true
            window: {inner_size: vec2(1280, 800)},

            caption_bar = {
                visible: true,
                caption_label = <View> {
                    width: Fill, height: Fill,
                    align: {x: 0.5, y: 0.5},
                    label = <Label> {
                        text: "UnRPA",
                        margin: {left: 100},
                        draw_text: {
                            color: #1C1C1C
                        }
                    }
                    }
                }
            body = {
                flow: Overlay
                width: Fill,
                height: Fill,
                root = <View> {
                    width: Fill, height: Fill,
                    flow: Down,
                    margin: 15,
                    align: {x: 0.5, y: 0.5},
                    select_btn = <Button> {
                        width: 100, height: 35,
                        text: "选择文件",
                        draw_text: {
                            text_style: <THEME_FONT_REGULAR>{font_size: 14},
                        }

                    }
                    slider = <SliderFlat> {
                        text: "进度",
                        min:0.0,
                        max: 100.0,
                        precision: 0
                    }
                   <View> {
                        width: Fill, height: 50
                        tbw = <Label> {

                        }
                        speed = <Label> {

                        }
                    }
                    <View> {
                        align: {x: 0.5, y: 0.5},
                        loader_view = <LoadingSpinner> {
                        width: 150, height: 150,
                        visible: false
                    }}
                    <View> {
                        spacing: 10,
                        align: {x: 0.5, y: 1},
                        state_label1 = <Label> {
                            text: "状态: ",
                            draw_text: {
                                text_style: <THEME_FONT_REGULAR>{font_size: 16},
                            }
                        }
                        state_label = <Label> {
                            text: "",
                            draw_text: {
                                text_style: <THEME_FONT_REGULAR>{font_size: 16},
                            }
                        }
                    }

                }
                dialog_ui = <Modal> {
                    content : {
                        dialog_ui_inner = <ErrorDialog> {
                        }
                    }
                }
            }
        }
    }
);

app_main!(App);

#[derive(Live, LiveHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
    #[rust(Runtime::new().unwrap())]
    rt: Runtime,
}

impl AppMain for App {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        self.ui.handle_event(cx, event, &mut Scope::empty());
        self.match_event(cx, event);
    }
}

impl LiveRegister for App {
    fn live_register(cx: &mut Cx) {
        makepad_widgets::live_design(cx);
        dialog::live_design(cx);
    }
}

impl MatchEvent for App {
    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(id!(select_btn)).clicked(actions) {
            self.ui.view(id!(loader_view)).set_visible(cx, true);
            Cx::post_action(UnrpaState::Starting);
        }
        for action in actions {
            if let Some(ErrprModalAction::Close) = action.downcast_ref() {
                self.ui.view(id!(loader_view)).set_visible(cx, false);
                self.ui.modal(id!(dialog_ui)).close(cx);
            }
            if let Some(unrparc_state) = action.downcast_ref() {
                match unrparc_state {
                    UnrpaState::Starting => {
                        let rt = self.rt.handle().clone();
                        std::thread::spawn(move || {
                            let _guard = rt.enter();
                            let result = rt.block_on(async move {
                                let result = match get_paths() {
                                    Ok(path) => run_export(path).await,
                                    Err(e) => Err(e),
                                };
                                result
                            });
                            match result {
                                Ok(res) => {
                                    Cx::post_action(res);
                                }
                                Err(e) => {
                                    Cx::post_action(e);
                                }
                            }
                        });
                    }
                    UnrpaState::SetTotalSize(total) => {
                        self.ui.label(id!(state_label)).set_text(cx, "正在提取文件");
                        self.ui.label(id!(tbw)).set_text(
                            cx,
                            format!("总大小:{:.2} MB", (*total as f64 / (1024.0 * 1024.0)))
                                .as_str(),
                        );
                    }
                    UnrpaState::SetProgress(res) => {
                        self.ui.label(id!(state_label)).set_text(cx, "正在导出文件");
                        self.ui.slider(id!(slider)).set_value(cx, res.0 * 100.0);
                        self.ui
                            .label(id!(speed))
                            .set_text(cx, format!("速度:{:.2} MB/S", res.1).as_str());
                    }
                    UnrpaState::ExportFinished(elapsed) => {
                        self.ui
                            .label(id!(state_label))
                            .set_text(cx, format!("导出完成,耗时:{:.2} 秒", elapsed).as_str());
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, format!("导出完成,耗时:{:.2} 秒", elapsed).as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    }
                }
            }
            if let Some(unrparc_error) = action.downcast_ref() {
                match unrparc_error {
                    UnrparcError::IoError(e) => {
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, e.to_string().as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    }
                    UnrparcError::ParseIntError(e) => {
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, e.to_string().as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    }
                    UnrparcError::SerdePickleError(e) => {
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, e.to_string().as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    }
                    UnrparcError::FileDialogClosed => {
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, UnrparcError::FileDialogClosed.to_string().as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    }
                    UnrparcError::InvalidRpaFormat => {
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, UnrparcError::InvalidRpaFormat.to_string().as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    }
                    UnrparcError::CorruptedRpaIndex => {
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, UnrparcError::CorruptedRpaIndex.to_string().as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    },
                    UnrparcError::FileNotFound(e) => {
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, e.as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    },
                    UnrparcError::UnknownError => {
                        self.ui
                            .modal(id!(dialog_ui.dialog_ui_inner))
                            .label(id!(prompt))
                            .set_text(cx, UnrparcError::UnknownError.to_string().as_str());
                        self.ui.modal(id!(dialog_ui)).open(cx);
                    },
                }
            }
        }
    }
}

fn get_paths() -> Result<PathBuf, UnrparcError> {
    let paths = rfd::FileDialog::new()
        .set_title("选择文件")
        .set_directory(".")
        .add_filter("RPA脚本", &["rpa"])
        .pick_file()
        .ok_or(UnrparcError::FileDialogClosed)?;
    // let path = paths.path().to_path_buf();
    Ok(paths)
}
