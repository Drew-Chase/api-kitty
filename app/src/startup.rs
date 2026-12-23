use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::{App, AppContext, AsyncApp, TitlebarOptions, WindowOptions, point, px};
use kitten_storage::WindowPlacement;

use crate::file_picker::SystemFilePicker;
use crate::screens::shell::Shell;
use crate::services::{Backend, Services, folder_of_other_apps};
use crate::state::AppState;
use crate::window_placement::{MIN_SIZE, Opening};
use crate::{APP_ID, commands, screens, window_frame};

const APP_NAME: &str = "API Kitten";

pub fn open_app(spec: Option<PathBuf>) -> ExitCode {
    let failed = Arc::new(AtomicBool::new(false));
    let has_failed = Arc::clone(&failed);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            kitten_ui::init(cx);
            screens::register_panels(cx);
            cx.set_app_identity(APP_ID, APP_NAME);
            cx.spawn(async move |cx| {
                if let Err(error) = start(spec, cx).await {
                    tracing::error!("{error}");
                    has_failed.store(true, Ordering::Relaxed);
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
    if failed.load(Ordering::Relaxed) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

async fn start(spec: Option<PathBuf>, cx: &mut AsyncApp) -> anyhow::Result<()> {
    let backend = cx.background_spawn(async { Backend::open() }).await?;
    let (state, opening) = cx.update(|cx| {
        let services = Services::new(backend.storage, backend.http, cx.background_executor());
        let services = services.with_other_apps(folder_of_other_apps());
        let state = AppState::start(services, backend.settings, Rc::new(SystemFilePicker), cx);
        commands::register(cx);
        let opening = open_window(state.clone(), backend.window, cx);
        (state, opening)
    });
    opening.await?;
    state.updates.update(cx, |updates, cx| {
        updates.check_regularly(state.settings.clone(), cx);
    });
    state.workspace.update(cx, |workspace, cx| {
        if let Some(warning) = backend.warning {
            workspace.notify_error(warning, cx);
        }
        if let Some(spec) = spec {
            workspace.open(spec, cx);
        }
    });
    Ok(())
}

fn open_window(state: AppState, saved: Option<WindowPlacement>, cx: &mut App) -> gpui_kit::Task<anyhow::Result<()>> {
    let uses_system_frame = state.settings.read(cx).current().system_window_frame;
    let opening = Opening::new(saved, cx);
    let options = WindowOptions {
        window_bounds: Some(opening.bounds),
        display_id: opening.display,
        app_id: Some(APP_ID.to_owned()),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_NAME.into()),
            appears_transparent: !uses_system_frame,
            traffic_light_position: (!uses_system_frame).then(|| point(px(12.), px(12.))),
        }),
        window_decorations: Some(window_frame::wanted_decorations(uses_system_frame)),
        window_min_size: Some(MIN_SIZE),
        app_owns_titlebar_drag: !uses_system_frame,
        ..WindowOptions::default()
    };
    let opening = gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Shell::new(state, window, cx)));
    cx.spawn(async move |_| opening.await.map(|_| ()))
}
