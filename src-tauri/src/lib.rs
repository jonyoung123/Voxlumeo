//! Voxlumeo native core.
//!
//! Module map (grows phase by phase; see docs/architecture):
//! - `commands`     — thin IPC entry points (main-window checks, validation)
//! - `content`      — bundled + imported Scripture, hymns and books; imports
//! - `text`         — normalisation and the ranked phrase index (one matcher)
//! - `presentation` — authoritative ProgramState, content resolution, projector window
//! - `broadcast`    — loopback-only, read-only OBS overlay server
//! - `ndi`          — optional NDI® source on the local network (user-installed runtime)
//! - `errors`       — user-safe structured errors
//! - `models`       — versioned IPC contracts
//!
//! - `audio`        — the single CPAL capture session (owner thread, ring, VAD)
//! - `recognition`  — transcription worker, matching and the suggestion queue
//! - `providers`    — opt-in online adapters (LRCLIB lyrics, SongRec fingerprinting,
//!   API.Bible text with the user's own key)

pub mod audio;
pub mod broadcast;
pub mod commands;
pub mod content;
pub mod errors;
pub mod models;
pub mod ndi;
pub mod presentation;
pub mod providers;
pub mod recognition;
pub mod text;

use std::sync::Arc;

use tauri::{Emitter, Manager, RunEvent, WindowEvent};

use broadcast::{BroadcastService, EVENT_BROADCAST_STATUS};
use content::ContentState;
use content::assets::TauriAssets;
use content::store::LibraryStore;
use presentation::{MAIN_LABEL, PresentationState};

pub const EVENT_AUDIO_STATUS: &str = "audio:status";
pub const EVENT_AUDIO_LEVEL: &str = "audio:level";
pub const EVENT_RECOGNITION_STATUS: &str = "recognition:status";
pub const EVENT_TRANSCRIPT: &str = "transcript:updated";
pub const EVENT_SUGGESTIONS: &str = "suggestions:updated";
pub const EVENT_MODEL_PROGRESS: &str = "model:progress";

/// Transcripts and suggestions are private: operator window only.
fn recognition_emitter<R: tauri::Runtime>(handle: &tauri::AppHandle<R>) -> recognition::Emit {
    let handle = handle.clone();
    Arc::new(move |event| {
        let _ = match event {
            recognition::RecognitionEvent::Status(s) => {
                handle.emit_to(MAIN_LABEL, EVENT_RECOGNITION_STATUS, s)
            }
            recognition::RecognitionEvent::Transcript(t) => {
                handle.emit_to(MAIN_LABEL, EVENT_TRANSCRIPT, t)
            }
            recognition::RecognitionEvent::Suggestions(s) => {
                handle.emit_to(MAIN_LABEL, EVENT_SUGGESTIONS, s)
            }
        };
    })
}

/// Audio events go to the operator window only (never the projector).
fn audio_emitter<R: tauri::Runtime>(handle: &tauri::AppHandle<R>) -> audio::Emit {
    let handle = handle.clone();
    Arc::new(move |event| {
        let _ = match event {
            audio::AudioEvent::Status(snapshot) => {
                handle.emit_to(MAIN_LABEL, EVENT_AUDIO_STATUS, snapshot)
            }
            audio::AudioEvent::Level(level) => handle.emit_to(MAIN_LABEL, EVENT_AUDIO_LEVEL, level),
        };
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Used only natively, to open fixed api.bible pages; the webviews
        // get no opener permission.
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir().ok();
            let data_dir_models = data_dir.as_ref().map(|d| d.join("models"));
            let config_dir = app.path().app_config_dir().ok();

            let content = Arc::new(ContentState::new(
                Arc::new(TauriAssets::new(handle.clone())),
                data_dir.map(LibraryStore::new),
            ));
            app.manage(content.clone());

            // Speech models are only ever downloaded on explicit request.
            let model_handle = handle.clone();
            let models = Arc::new(recognition::speech_models::ModelManager::new(
                data_dir_models,
                Arc::new(move |info| {
                    let _ = model_handle.emit_to(MAIN_LABEL, EVENT_MODEL_PROGRESS, info);
                }),
            ));
            let recognition =
                recognition::RecognitionService::new(content, models, recognition_emitter(&handle));
            app.manage(recognition.clone());

            // Online providers: off until the operator opts in.
            let provider_settings = Arc::new(providers::ProviderSettings::new(
                config_dir.as_ref().map(|d| d.join("providers.json")),
            ));
            app.manage(provider_settings.clone());
            app.manage(Arc::new(providers::lrclib::LrclibClient::new(
                providers::lrclib::BASE_URL,
            )?));
            app.manage(Arc::new(providers::api_bible::ApiBibleClient::new(
                providers::api_bible::BASE_URL,
                providers::api_bible::FUMS_URL,
                Box::new(providers::api_bible::SystemKeyStore),
            )?));
            let songrec = Arc::new(providers::songrec::SongRec::new(
                app.path().app_cache_dir().ok().map(|d| d.join("songrec")),
            ));
            app.manage(songrec.clone());
            recognition.set_identifier(Arc::new(providers::AutoIdentifier {
                settings: provider_settings,
                songrec,
            }));

            // One audio session for the whole app; stopped at startup. Each
            // session gets a recognition sink (dropped, and cleared, on Stop).
            let audio = Arc::new(audio::AudioService::new(
                audio_emitter(&handle),
                Some(recognition.sink_factory()),
            )?);
            app.manage(audio);

            // Every launch starts with a blank program (never restored).
            let presentation = Arc::new(PresentationState::new()?);
            app.manage(presentation.clone());

            // Follow mode (off until the operator turns it on) hears the
            // transcript and moves only within what is already live.
            let follow = Arc::new(presentation::follow::FollowService::new(
                presentation.clone(),
                app.state::<Arc<ContentState>>().inner().clone(),
                commands::follow::status_emitter(&handle),
                commands::follow::program_publisher(&handle),
            ));
            app.manage(follow.clone());
            recognition.set_heard_listener(follow);

            let broadcast = Arc::new(BroadcastService::new(
                config_dir.as_ref().map(|dir| dir.join("broadcast.json")),
            ));
            app.manage(broadcast.clone());

            // NDI output: off by default; restarted (blank) only if the
            // operator left it on and the runtime is still installed.
            let ndi = Arc::new(ndi::NdiService::new(
                config_dir.map(|dir| dir.join("ndi.json")),
                Arc::new(ndi::runtime::NdiRuntime::new()),
            ));
            app.manage(ndi.clone());
            if ndi.config().enabled {
                let program = presentation.subscribe_overlay();
                let notify = commands::ndi::status_notifier(&handle);
                let ndi_handle = handle.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if ndi.start(program, notify).is_err() {
                        log::warn!("NDI output could not be restarted");
                    }
                    let _ = ndi_handle.emit_to(MAIN_LABEL, ndi::EVENT_NDI_STATUS, ndi.status());
                });
            }

            // Bring the overlay back if the operator left it enabled, so the
            // OBS source reconnects (to a blank program) on its own.
            tauri::async_runtime::spawn(async move {
                if broadcast.enabled().await {
                    let status = broadcast
                        .start(
                            presentation.subscribe_overlay(),
                            false,
                            commands::broadcast::clients_notifier(&handle),
                        )
                        .await;
                    let _ = handle.emit_to(MAIN_LABEL, EVENT_BROADCAST_STATUS, &status);
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the operator window quits the app (and the projector
            // window with it); closing the projector changes nothing else.
            if window.label() == MAIN_LABEL && matches!(event, WindowEvent::Destroyed) {
                window.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::get_app_info,
            commands::content::search_scripture,
            commands::content::list_songs,
            commands::content::get_song,
            commands::content::search_songs,
            commands::content::import_song,
            commands::content::remove_song,
            commands::content::list_books,
            commands::content::get_book_chapter,
            commands::content::search_book_passages,
            commands::content::import_book,
            commands::content::remove_book,
            commands::content::get_library_usage,
            commands::presentation::resolve_content,
            commands::presentation::get_program_snapshot,
            commands::presentation::take_live,
            commands::presentation::navigate_program,
            commands::presentation::set_program_lock,
            commands::presentation::blank_program,
            commands::presentation::restore_program,
            commands::presentation::clear_program,
            commands::presentation::set_output_style,
            commands::presentation::get_audience_snapshot,
            commands::audio::get_audio_devices,
            commands::audio::get_audio_status,
            commands::audio::start_listening,
            commands::audio::pause_listening,
            commands::audio::resume_listening,
            commands::audio::stop_listening,
            commands::audio::switch_input_device,
            commands::audio::set_input_gain,
            commands::presentation::leave_audience_fullscreen,
            commands::recognition::get_recognition_snapshot,
            commands::recognition::set_recognition_focus,
            commands::recognition::set_recognition_edition,
            commands::recognition::set_suggestions_paused,
            commands::recognition::dismiss_candidate,
            commands::recognition::reject_identified_song,
            commands::follow::get_follow_status,
            commands::follow::set_follow_mode,
            commands::recognition::snooze_candidate,
            commands::recognition::mark_candidate,
            commands::recognition::get_speech_models,
            commands::recognition::install_speech_model,
            commands::recognition::cancel_speech_model_install,
            commands::recognition::remove_speech_model,
            commands::providers::get_providers,
            commands::providers::set_provider_consent,
            commands::providers::search_lyrics_online,
            commands::providers::get_online_lyrics,
            commands::providers::import_online_lyrics,
            commands::providers::identify_recording,
            commands::online_bible::get_online_bible_status,
            commands::online_bible::save_online_bible_key,
            commands::online_bible::remove_online_bible_key,
            commands::online_bible::list_online_bible_versions,
            commands::online_bible::get_online_bible_chapter,
            commands::online_bible::open_api_bible_page,
            commands::presentation::get_display_monitors,
            commands::presentation::get_audience_status,
            commands::presentation::open_audience_window,
            commands::presentation::close_audience_window,
            commands::broadcast::start_overlay_service,
            commands::broadcast::stop_overlay_service,
            commands::broadcast::get_overlay_status,
            commands::broadcast::rotate_overlay_token,
            commands::broadcast::set_overlay_port,
            commands::providers::open_lyrics_page,
            commands::ndi::get_ndi_status,
            commands::ndi::start_ndi_output,
            commands::ndi::stop_ndi_output,
            commands::ndi::set_ndi_config,
            commands::ndi::open_ndi_page,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            // Release the microphone first, then stop the overlay server
            // cleanly (keeping its "enabled" setting).
            handle.state::<Arc<audio::AudioService>>().shutdown();
            handle
                .state::<Arc<recognition::RecognitionService>>()
                .shutdown();
            handle.state::<Arc<ndi::NdiService>>().shutdown();
            let broadcast = handle.state::<Arc<BroadcastService>>().inner().clone();
            tauri::async_runtime::block_on(broadcast.shutdown());
        }
    });
}
