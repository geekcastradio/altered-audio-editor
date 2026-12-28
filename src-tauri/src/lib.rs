// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Altered Audio Editor core.
//!
//! The interface never touches audio. It sends commands to this core
//! and renders the state it gets back.

// The settings sanitizer builds one large JSON object literal.
#![recursion_limit = "512"]

pub mod aaf_import;
pub mod action_registry;
pub mod ad_read;
pub mod align;
pub mod analysis;
pub mod app_core;
pub mod app_text;
pub mod assistant_change;
pub mod assistant_read;
pub mod audio_looks;
pub mod aup_import;
pub mod auto_lanes;
pub mod auto_record;
pub mod auto_take;
pub mod automation;
pub mod backup;
pub mod band_split;
pub mod bar_ruler;
mod batch_carry;
pub mod batch_recipes;
pub mod batch_rules;
pub mod bleed_copy;
pub mod bleed_notice;
pub mod breath_detect;
pub mod browse;
pub mod bug_info;
pub mod bug_report_link;
pub mod cache_clean;
pub mod captions;
pub mod chain;
pub mod chain_actions;
pub mod chain_range;
pub mod chain_run_notes;
pub mod channel_rules;
pub mod chord;
pub mod clip_edit;
pub mod clip_gain;
pub mod clip_layers;
pub mod clip_mask;
pub mod clip_math;
pub mod clip_overlap;
pub mod clip_props;
pub mod clip_select;
pub mod codecs;
pub mod colors;
pub mod commands;
pub mod controller_engine;
pub mod controller_map;
pub mod controllers;
pub mod curve_presets;
pub mod dawproject_import;
pub mod dead_space;
pub mod delivery;
pub mod dial_input;
pub mod docking;
pub mod dsp;
pub mod dynamics_curve;
pub mod edit_ops;
pub mod editor_rules;
pub mod effect_presets;
pub mod effect_ui;
pub mod engine;
pub mod envelope;
pub mod envelope_fx;
pub mod events;
pub mod export;
pub mod fader;
pub mod favorites;
pub mod fcpxml_import;
pub mod file_format;
pub mod fit_plan;
pub mod follow_rules;
pub mod graph;
pub mod guide;
pub mod host_profiles;
pub mod in_out;
pub mod isolated_clips;
pub mod js_compat;
pub mod key_dispatch;
pub mod keymap_state;
pub mod knob;
pub mod library;
pub mod library_list;
pub mod library_view;
#[cfg(target_os = "linux")]
pub mod linux_graphics;
pub mod loudness_check;
pub mod loudness_match;
pub mod marker_attach;
pub mod marker_follow;
pub mod marker_menu;
pub mod markers;
pub mod match_eq;
pub mod mcp_bridge;
pub mod menu_model;
pub mod metadata_rules;
pub mod mic_tools;
pub mod midi_edit;
pub mod midi_file;
pub mod midi_take;
pub mod mix_routing;
pub mod music_fit;
pub mod music_midi_rules;
pub mod music_remover;
pub mod native_wave;
pub mod native_wave_preview;
pub mod network_updates;
pub mod normalize;
pub mod open_rules;
pub mod otio_import;
pub mod output_format;
pub mod pads_bins;
pub mod panel_misc;
pub mod panel_nav;
pub mod paths;
pub mod peak_columns;
pub mod peaks;
pub mod perf_log;
pub mod phase_curve_ui;
pub mod pitch_edit;
pub mod playhead_keys;
pub mod playlist;
pub mod plugin_sync;
pub mod plugins;
pub mod prerender;
pub mod preset_menu;
pub mod preset_pack;
pub mod preset_picker;
pub mod ptx_import;
pub mod publish;
pub mod quickpass_edit;
pub mod quickpass_scan;
pub mod rack_import;
pub mod recording;
pub mod remover_run;
pub mod review;
pub mod rms_overview;
pub mod rows;
pub mod rpp;
pub mod rpp_import;
pub mod scrubber;
pub mod selection;
mod ses_import;
pub mod session;
pub mod session_backups;
pub mod session_rules;
pub mod session_start;
pub mod sesx;
pub mod settings_clean;
pub mod settings_draft;
pub mod settings_search;
pub mod shell_rules;
pub mod shortcut_import;
pub mod small_rules;
pub mod sound_types;
pub mod soundfont;
pub mod space_ui;
pub mod speaker_balance;
pub mod spectrum_box;
pub mod spectrum_overview;
pub mod spectrum_view;
pub mod split_channels;
pub mod startup;
pub mod store_rules;
pub mod stretch_mix;
pub mod stretch_settings;
pub mod system_sound;
pub mod tags;
pub mod takes;
pub mod tempo_map;
pub mod text_rules;
pub mod time;
pub mod time_entry;
pub mod time_input;
pub mod timeline;
pub mod track_names;
pub mod twin_check;
pub mod typeahead;
pub mod ui_switch;
pub mod undo_history;
pub mod undo_stack;
mod update_helper;
pub mod update_notes;
pub mod video_view;
pub mod view_helpers;
pub mod visibility;
pub mod voice_chain;
pub mod voice_chain_math;
pub mod wave_edit;
pub mod wave_rows;
pub mod welcome;
pub mod window_bounds;
pub mod xmeml_import;

/// The program's settings and files, built in once.
fn context() -> tauri::Context {
    tauri::generate_context!()
}

/// Starts the desktop app.
pub fn run() {
    // Started by the native interface to check for an update, or to install one.
    if let Some(job) = update_helper::asked() {
        update_helper::run(job, context());
        return;
    }
    // Settings and backups from older versions move to their folder before anything reads one.
    let sys = paths::SystemDirs::from_system();
    paths::migrate_settings(&sys);
    paths::migrate_documents(&sys);
    // Only when asked for (the Experimental switch, --ui=native or AAE_UI=native): the native
    // interface opens in this program instead. Otherwise, and whenever it cannot open, the web
    // interface starts as before.
    if ui_switch::native_took_over() {
        return;
    }
    startup::begin();
    let cwd = std::env::current_dir().unwrap_or_default();
    let launch = commands::app::file_args(std::env::args().skip(1), &cwd);
    tauri::Builder::default()
        // Opening a session or audio file from File Explorer while the app
        // runs hands it to the running window, which comes to the front,
        // instead of starting a second, empty copy.
        .plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            use crate::events::EventSinkExt;
            use tauri::Manager;
            let paths =
                commands::app::file_args(argv.into_iter().skip(1), std::path::Path::new(&cwd));
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            if !paths.is_empty() {
                let _ = app.emit_event("open-paths", paths);
            }
        }))
        .manage(commands::app::LaunchPaths(std::sync::Mutex::new(launch)))
        .manage(commands::app::LaunchTaken::default())
        .manage(controllers::Controllers::default())
        .manage(commands::native_wave::NativeWave::default())
        .manage(engine::PreviewPlayer::default())
        .manage(engine::pads::PadPlayers::default())
        .manage(engine::Transport::default())
        .manage(engine::Recorder::default())
        .manage(commands::session::OpenSession::default())
        .manage(commands::export::ExportCancel::default())
        .manage(commands::music_remover::RemoverJob::default())
        .manage(commands::batch::BatchCancel::default())
        .manage(commands::wave::OpenWave::default())
        .manage(commands::wave::ParkedWaves::default())
        .manage(commands::session::ParkedSessions::default())
        .manage(commands::wave::Playing::default())
        .manage(commands::update::PendingUpdate::default())
        .manage(commands::video::Videos::default())
        .setup(|app| {
            let sys = paths::SystemDirs::from_tauri(app.handle());
            // The assistant bridge: closed until Settings turns a switch on.
            tauri::Manager::manage(
                &*app,
                mcp_bridge::Bridge::new(
                    paths::config_dir(&sys),
                    std::sync::Arc::new(app.handle().clone()),
                    env!("CARGO_PKG_VERSION"),
                ),
            );
            // The handle core logic uses to reach the interface (Phase 0 of the native move).
            tauri::Manager::manage(
                &*app,
                app_core::AppCore::new(
                    std::sync::Arc::new(app.handle().clone()),
                    app_core::Dirs {
                        config: paths::config_dir(&sys),
                        backups: paths::backups_dir(&sys),
                        documents: tauri::Manager::path(app.handle()).document_dir().ok(),
                        home: tauri::Manager::path(app.handle()).home_dir().ok(),
                        app_cache: tauri::Manager::path(app.handle())
                            .app_cache_dir()
                            .map_err(|e| e.to_string()),
                        places: {
                            let p = tauri::Manager::path(app.handle());
                            [
                                ("Home", p.home_dir()),
                                ("Desktop", p.desktop_dir()),
                                ("Documents", p.document_dir()),
                                ("Music", p.audio_dir()),
                                ("Downloads", p.download_dir()),
                            ]
                            .into_iter()
                            .filter_map(|(n, d)| d.ok().map(|d| (n.to_string(), d)))
                            .collect()
                        },
                    },
                )
                .with_version(app.package_info().version.to_string()),
            );
            // Linux: draw the window on the graphics card.
            #[cfg(target_os = "linux")]
            if let Some(w) = tauri::Manager::get_webview_window(app, "main") {
                let _ = w.with_webview(|view| linux_graphics::apply(&view.inner()));
            }
            // The window starts hidden and the interface shows it once it has put the window back where it
            // was. If the interface never gets that far, this shows it anyway so it cannot stay hidden.
            commands::app::open_splash(app.handle());
            if let Some(w) = tauri::Manager::get_webview_window(app, "main") {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let _ = w.show();
                    commands::app::splash_close_now(&handle);
                });
            }
            // Settings from older versions are moved to the Altered Audio folder first.
            startup::mark("window and core ready");
            if let Ok(dir) = paths::config_dir(&sys) {
                startup::set_folder(&dir);
            }
            paths::migrate_settings(&sys);
            if let Ok(dir) = paths::config_dir(&sys) {
                export::parts::set_folder(&dir);
                export::parts::sweep();
            }
            // Backups and the cache move into Documents\Altered Audio with the libraries.
            paths::migrate_documents(&sys);
            if let Ok(dir) = paths::config_dir(&sys) {
                // Settings are backed up before anything reads them: one snapshot per
                // changed launch, and always one before the first launch of a new version.
                if let Ok(backups) = paths::backups_dir(&sys) {
                    let (config, version) = (dir.clone(), app.package_info().version.to_string());
                    std::thread::spawn(move || backup::on_launch(&config, &backups, &version));
                }
                plugins::load(&dir);
                startup::mark("plug-in list loaded");
            }
            // Reversed clips read reversed copies kept with the other working files.
            if let Ok(root) = commands::cache::cache_root(app.handle()) {
                engine::reverse::set_dir(root.join("Reversed"));
                engine::clip_mask::set_dir(root.join("Masked"));
                prerender::set_cache(&root);
            }
            startup::mark("setup done");
            Ok(())
        })
        // Video pictures can be fetched straight from the app, without the command layer.
        .register_asynchronous_uri_scheme_protocol(
            commands::video::FRAME_SCHEME,
            |ctx, request, responder| {
                commands::video::serve_frame(ctx.app_handle().clone(), request, responder);
            },
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::launch_paths,
            commands::app::startup_mark,
            commands::app::splash_close,
            commands::assistant::assistant_configure,
            commands::assistant::assistant_status,
            commands::assistant::assistant_ready,
            commands::assistant::assistant_answer,
            commands::assistant::assistant_companion,
            commands::app::startup_timing,
            commands::app::disk_free,
            commands::app::app_exit,
            commands::app::app_minimize,
            commands::update::update_check,
            commands::update::update_install,
            commands::browse::browse_locations,
            commands::browse::browse_list,
            commands::browse::preview_play,
            commands::browse::preview_stop,
            commands::browse::preview_status,
            commands::theme_file::theme_save,
            commands::theme_file::theme_open,
            commands::backup::backup_info,
            commands::backup::backup_pick_save,
            commands::backup::backup_pick_open,
            commands::backup::backup_export,
            commands::backup::backup_inspect,
            commands::backup::backup_import,
            commands::backup::backup_snapshot_now,
            commands::backup::backup_set_options,
            commands::twins::twin_mode,
            commands::twins::open_native_ui,
            commands::twins::twin_compare,
            commands::twins::twin_run,
            commands::keymap::keymap_load,
            commands::keymap::keymap_save,
            commands::library::library_default_root,
            commands::library::library_create,
            commands::library::library_open,
            commands::library::library_save,
            commands::library::network_library_create,
            commands::library::network_library_scan,
            commands::library::network_library_add,
            commands::library::network_library_download,
            commands::library::network_library_export,
            commands::library::network_library_import,
            commands::library::network_library_pick_export,
            commands::library::library_import,
            commands::library::library_image_data,
            commands::library::library_pick_pictures,
            commands::library::library_clean_up,
            commands::library::library_pick_folder,
            commands::links::open_link,
            commands::media::media_expand,
            commands::media::media_probe,
            commands::media::media_audio_streams,
            commands::media::media_pick_files,
            commands::media::media_pick_tracks,
            commands::media::media_unzip,
            commands::media::media_pick_folder,
            commands::media::media_reveal,
            commands::media::media_copy_in,
            commands::peaks::peaks_ensure,
            commands::native_wave::native_wave_available,
            commands::native_wave::native_wave_start,
            commands::native_wave::native_wave_rect,
            commands::native_wave::native_wave_scene,
            commands::native_wave::native_wave_visible,
            commands::peaks::peaks_level,
            commands::peaks::media_frames,
            commands::peaks::media_rms,
            commands::peaks::scope_phase,
            commands::peaks::scope_phase_at,
            commands::peaks::scope_spectrum,
            commands::preferences::preferences_load,
            commands::preferences::preferences_save,
            commands::transport::transport_play,
            commands::transport::transport_stop,
            commands::transport::transport_status,
            commands::transport::prerender_state,
            commands::transport::transport_set_mono_check,
            commands::transport::transport_set_record_silence,
            commands::transport::transport_set_listen_mute,
            commands::transport::transport_set_speed,
            commands::transport::transport_set_metronome,
            commands::amp::amp_pick,
            commands::amp::amp_load_model,
            commands::amp::amp_load_ir,
            commands::reverb::reverb_pick,
            commands::reverb::reverb_load,
            commands::plugins::plugins_registry,
            commands::plugins::plugins_set_shared,
            commands::plugins::plugins_scan,
            commands::plugins::plugins_set_folder,
            commands::plugins::plugins_scan_stop,
            commands::plugins::midi_audition,
            commands::plugins::plugin_open_window,
            commands::plugins::plugin_close_window,
            commands::plugins::plugin_events,
            commands::plugins::plugin_state,
            commands::plugins::plugin_restart,
            commands::controllers::controller_ports,
            commands::controllers::controller_open,
            commands::controllers::controller_events,
            commands::controllers::controller_send,
            commands::controllers::keys_follow,
            commands::controllers::keys_begin,
            commands::controllers::keys_note,
            commands::controllers::keys_finish,
            commands::video::video_support,
            commands::video::video_pick,
            commands::video::video_probe,
            commands::video::video_open,
            commands::video::video_allow_player,
            commands::video::video_frame,
            commands::video::video_close,
            commands::video::video_stats,
            commands::video::video_set_hardware,
            commands::video::video_set_log,
            commands::video::video_log_page,
            commands::video::video_log_path,
            commands::video::video_set_built_in,
            commands::video::video_built_in_available,
            commands::devices::audio_inputs,
            commands::devices::audio_outputs,
            commands::devices::set_audio_output,
            commands::devices::set_output_map,
            commands::devices::output_channels,
            commands::devices::audio_driver,
            commands::devices::set_audio_driver,
            commands::devices::set_audio_buffer,
            commands::devices::asio_details,
            commands::devices::asio_set_rate,
            commands::devices::asio_control_panel,
            commands::cache::cache_info,
            commands::cache::cache_clear_peaks,
            commands::cache::cache_clear_unused,
            commands::cache::cache_compress,
            commands::cache::cache_stream_copy,
            commands::cache::cache_convert_video,
            commands::cache::sniff_files,
            commands::cache::cache_set_folder,
            commands::devices::open_sound_settings,
            commands::record::record_start,
            commands::record::record_stop,
            commands::record::record_status,
            commands::record::record_monitor,
            commands::record::record_chains,
            commands::browse::pad_play,
            commands::browse::pads_stop,
            commands::quickpass::quickpass_levels,
            commands::quickpass::find_breaths,
            commands::clip_mask::clip_mask_prepare,
            commands::quickpass::quickpass_spots,
            commands::quickpass::quickpass_repair_copy,
            commands::quickpass::quickpass_cancel,
            commands::bleed::bleed_reduce_copy,
            commands::music_remover::music_remover_status,
            commands::music_remover::music_remover_pick_model,
            commands::music_remover::music_remover_cancel,
            commands::music_remover::music_remover_run,
            commands::music_remover::music_remover_pick_files,
            commands::music_remover::music_remover_files,
            commands::session_mix::session_mix_copy,
            commands::generate::generate_audio,
            commands::spectral::wave_spectrogram,
            commands::spectral::wave_spectral_edit,
            commands::spectral::wave_spectral_play,
            commands::spectral::wave_spectral_preview,
            commands::spectral::wave_spectral_chain,
            commands::wave_fx::wave_apply_chain,
            commands::wave_fx::wave_preview_columns,
            commands::wave_fx::wave_preview_cancel,
            commands::wave_fx::wave_reverse_invert,
            commands::wave_fx::wave_channel_edit,
            commands::wave_fx::wave_stretch,
            commands::wave_fx::wave_room_tone,
            commands::wave_fx::wave_fill_click,
            commands::spectral::wave_pitch,
            commands::wave_fx::wave_pitch_edit,
            commands::session::session_get,
            commands::session::session_apply,
            commands::session::session_set_view,
            commands::session::automation_live,
            commands::session::automation_live_clear,
            commands::session::session_new,
            commands::session::session_park,
            commands::session::session_resume,
            commands::session::session_forget,
            commands::session::session_save,
            commands::session::session_upgrade_notice,
            commands::session::session_late_clips,
            commands::session::session_late_clips_ops,
            commands::session::session_backups,
            commands::session::session_restore_backup,
            commands::session::session_open,
            commands::session::session_autosave,
            commands::session::session_clear_autosave,
            commands::session::session_recoverable,
            commands::session::session_recover,
            commands::session::session_discard_recovery,
            commands::session::session_pick_save,
            commands::session::session_pick_open,
            commands::session::file_pick_open,
            commands::effects::effects_catalog,
            commands::effects::learn_noise_print,
            commands::effects::effect_response,
            commands::effects::shaped_noise_curves,
            commands::effects::effect_meter,
            commands::effects::vox_tone_curve,
            commands::align::phase_align,
            commands::align::sync_tracks,
            commands::mix::mix_analyze,
            commands::musicfit::music_fit,
            commands::midi_file::midi_pick_open,
            commands::midi_file::midi_pick_save,
            commands::midi_file::midi_read,
            commands::midi_file::midi_write,
            commands::export::export_pick_path,
            commands::export::export_text,
            commands::export::export_embed_chapters,
            commands::export::export_embed_markers,
            commands::export::tags_read,
            commands::export::cover_read,
            commands::export::cover_choose,
            commands::export::cover_set,
            commands::export::cover_clear,
            commands::export::tags_write,
            commands::export::export_verify,
            commands::export::publish_write_files,
            commands::export::export_pick_folder,
            commands::interchange::export_interchange,
            commands::export::paths_exist,
            commands::batch::batch_convert,
            commands::batch::batch_cancel,
            commands::export::export_mixdown,
            commands::export::export_pick_video_path,
            commands::export::export_mix_into_video,
            commands::export::clip_reverse_prepare,
            commands::export::export_cancel,
            commands::export::loudness_check,
            commands::export::analyze_audio,
            commands::export::export_merge,
            commands::export::export_region_copy,
            commands::wave::wave_open,
            commands::wave::wave_get,
            commands::wave::wave_close,
            commands::wave::wave_park,
            commands::wave::wave_resume,
            commands::wave::wave_forget,
            commands::wave::wave_render_copy,
            commands::wave::wave_apply,
            commands::wave::wave_set_view,
            commands::wave::wave_play,
            commands::wave::wave_save,
            commands::wave::wave_save_selection,
            commands::wave::wave_peak,
            commands::wave::wave_levels,
            commands::wave::wave_zero_crossings,
            commands::wave::wave_new_from_clips,
            commands::wave::wave_new_from_mix,
            commands::wave::wave_new,
            commands::template::template_list,
            commands::template::template_save,
            commands::template::template_delete,
            commands::session::session_default_folder,
            commands::session::session_next_name,
            commands::workspace::workspace_list,
            commands::workspace::workspace_get,
            commands::workspace::workspace_put,
            commands::workspace::workspace_delete,
            commands::session::session_import_sesx,
            commands::chain::chain_pick_open,
            commands::chain::chain_load,
            commands::session::session_pick_rpp,
            commands::session::session_import_rpp,
            commands::session::session_pick_aup,
            commands::session::session_pick_import,
            commands::session::session_import_aup,
            commands::session::session_pick_otio,
            commands::session::session_import_otio,
            commands::session::session_export_sesx,
            commands::app::app_set_title,
            commands::workspace::workspace_load,
            commands::workspace::workspace_save,
            commands::workspace::workspace_clear,
        ])
        .build(context())
        .expect("error while building Altered Audio Editor")
        .run(|app, event| {
            // macOS hands Finder's "Open With" and double-clicks to the app as an event, not as
            // arguments, so without this the app started and opened nothing (discussion 376).
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = &event {
                commands::app::deliver_opened(app, commands::app::file_urls(urls));
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
