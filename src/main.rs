mod camera;
mod cli;
mod config;
mod event;
mod print;
mod program;
mod repair;
mod session;
mod sound;
mod storage;
mod ui;

use std::path;
use std::process::ExitCode;

use clap::Parser;
use eframe::egui;

use crate::camera::CameraChoice;
use crate::cli::Args;

fn main() -> ExitCode {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("photobooth=info,warn"),
    )
    .init();
    let args = Args::parse();
    if args.list_cameras {
        return list_cameras();
    }

    let loaded = config::load(args.config.as_deref());
    let mut config = loaded.config;
    match (&loaded.path, &loaded.warning) {
        (Some(file), _) => log::info!("Settings from {}", file.display()),
        (None, None) => log::info!(
            "No {} found: using the default settings",
            config::DEFAULT_FILE_NAME
        ),
        (None, Some(_)) => {} // the warning below says what went wrong
    }
    let warnings: Vec<String> = loaded.warning.into_iter().collect();
    for warning in &warnings {
        log::warn!("{warning}");
    }
    let output_dir =
        path::absolute(&config.output_dir).unwrap_or_else(|_| config.output_dir.clone());
    log::info!("Photos are saved in {}", output_dir.display());
    match program::ProgramFiles::current() {
        Ok(files) => {
            let backup = if files.as_backup { " (the backup)" } else { "" };
            match program::seal_of_file(&files.running) {
                Ok(Some(seal)) => log::info!(
                    "Running {}{backup}, version {}",
                    files.running.display(),
                    seal.version
                ),
                Ok(None) => log::info!(
                    "Running {}{backup}: it is not sealed, so it cannot be checked",
                    files.running.display()
                ),
                Err(e) => log::warn!("Cannot read {}: {e}", files.running.display()),
            }
        }
        Err(e) => log::warn!("Cannot find the running program: {e}"),
    }

    if args.windowed {
        config.fullscreen = false;
    }
    let choice = if args.test_pattern {
        CameraChoice::TestPattern {
            width: config.camera_width,
            height: config.camera_height,
        }
    } else {
        CameraChoice::Webcam {
            index: config.camera_index,
            width: config.camera_width,
            height: config.camera_height,
        }
    };

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_title("PhotoBooth")
            .with_inner_size([1280.0, 720.0])
            .with_fullscreen(config.fullscreen),
        ..Default::default()
    };
    let result = eframe::run_native(
        "PhotoBooth",
        options,
        Box::new(move |cc| {
            Ok(Box::new(ui::PhotoboothApp::new(
                cc, config, warnings, choice,
            )))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!(
                "Could not open the window: {e}. The graphics driver needs OpenGL 2.0 or newer."
            );
            ExitCode::FAILURE
        }
    }
}

/// `--list-cameras`: one `index  name` line per camera.
fn list_cameras() -> ExitCode {
    match camera::webcam::list_cameras() {
        Ok(cameras) if cameras.is_empty() => {
            println!("No cameras found");
            ExitCode::SUCCESS
        }
        Ok(cameras) => {
            for camera in cameras {
                println!("{}  {}", camera.index, camera.name);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
