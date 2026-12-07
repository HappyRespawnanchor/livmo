use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use rayon::prelude::*;
use walkdir::WalkDir;

mod i18n;
mod transcode;
use i18n::Lang;
use transcode::FfmpegTranscoder;

use livmo_core::{
    ConvertMode, ConvertOptions, InspectReport, MediaKind, MotionPhotoVersion,
    extract_motion_video, find_live_photo_video_pair, inspect_path, live_to_motion_with_transcoder,
    motion_to_live_with_transcoder, pair_to_live_with_transcoder, to_huawei_live_with_transcoder,
    to_vivo_live_with_transcoder,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum TargetFormat {
    /// Auto-flip: Motion/Huawei/Vivo -> Live Photo, Live Photo -> Motion Photo
    Auto,
    /// Apple Live Photo (.jpg/.heic + .mov pair)
    #[value(alias = "apple", alias = "live-photo")]
    Live,
    /// Google/Samsung Motion Photo (.jpg)
    #[value(alias = "google", alias = "motion-photo")]
    Motion,
    /// Huawei / HarmonyOS Live Photo (.jpg)
    #[value(alias = "harmony", alias = "harmonyos", alias = "huawei-live")]
    Huawei,
    /// vivo / iQOO OriginOS Live Photo (.jpg)
    #[value(alias = "iqoo", alias = "originos", alias = "vivo-live")]
    Vivo,
}

#[derive(Parser)]
#[command(
    name = "livmo",
    version,
    disable_version_flag = true,
    about = "Lossless 4-way converter between Google Motion Photo, Apple Live Photo, Huawei Live Photo, and vivo Live Photo",
    args_conflicts_with_subcommands = true,
    arg_required_else_help = true,
    after_help = "\
Examples:
  livmo ./photos -t huawei -o ./out     Convert all live/motion photos to Huawei Live Photo
  livmo ./photos -t vivo -o ./out       Convert all live/motion photos to vivo Live Photo
  livmo ./photos -t motion -o ./out     Convert all to Google Motion Photo (.jpg)
  livmo ./photos -t live -o ./out       Convert all to Apple Live Photo (.jpg + .mov)
  livmo ./photos -o ./out -c            Auto-flip in compat mode (HEIC->JPG, LPCM->AAC)
  livmo IMG_001.jpg --video a.mov -t huawei  Convert explicit pair to Huawei Live Photo
  livmo inspect ./photos --json         Inspect metadata as JSON"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Input files or directories (shorthand for `livmo convert <INPUTS>...`)
    inputs: Vec<PathBuf>,

    /// Target format: auto, live, motion, huawei, vivo
    #[arg(short = 't', long = "to", value_enum, default_value_t = TargetFormat::Auto)]
    to: TargetFormat,

    /// Explicit paired .mov video path (single-file conversion)
    #[arg(long)]
    video: Option<PathBuf>,

    /// Explicit UUID AssetIdentifier (single-file conversion to live)
    #[arg(long)]
    asset_id: Option<String>,

    /// Output directory (defaults to each input file's directory)
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Overwrite existing output files
    #[arg(short = 'y', long = "overwrite")]
    overwrite: bool,

    /// Compatibility mode: transcode HEIC->JPEG & LPCM->AAC via ffmpeg when needed (video copied bit-exact)
    #[arg(short = 'c', long = "compat")]
    compat: bool,

    /// Suppress non-error output
    #[arg(short, long, global = true)]
    quiet: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect one or more files or directories
    #[command(aliases = ["info", "i"])]
    Inspect {
        /// Input files or directories
        #[arg(required = true)]
        paths: Vec<PathBuf>,

        /// Output machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Convert Google Motion Photo(s) to Apple Live Photo (.jpg + .mov)
    #[command(aliases = ["live", "tolive", "mp2lp"])]
    ToLive {
        /// Input Motion Photo files or directories
        #[arg(required = true)]
        inputs: Vec<PathBuf>,

        /// Output directory (defaults to each input file's directory)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Overwrite existing output files
        #[arg(short = 'y', long = "overwrite")]
        overwrite: bool,

        /// Compatibility mode (enable selective transcoding if needed)
        #[arg(short = 'c', long = "compat")]
        compat: bool,

        /// Explicit UUID AssetIdentifier (single-file conversion)
        #[arg(long)]
        asset_id: Option<String>,
    },

    /// Convert Apple Live Photo pair(s) to Google Motion Photo (.jpg)
    #[command(aliases = ["motion", "tomotion", "lp2mp"])]
    ToMotion {
        /// Input Live Photo image files or directories
        #[arg(required = true)]
        inputs: Vec<PathBuf>,

        /// Explicit paired .mov video path (single-file conversion)
        #[arg(long)]
        video: Option<PathBuf>,

        /// Output directory (defaults to each input file's directory)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Overwrite existing output files
        #[arg(short = 'y', long = "overwrite")]
        overwrite: bool,

        /// Compatibility mode: transcode HEIC->JPEG & LPCM->AAC via ffmpeg when needed (video copied bit-exact)
        #[arg(short = 'c', long = "compat")]
        compat: bool,
    },

    /// Convert Apple Live Photo pair(s) or Google/Samsung Motion Photo(s) to Huawei/HarmonyOS Live Photo (.jpg)
    #[command(aliases = ["huawei", "harmony", "tohuawei", "to-harmony"])]
    ToHuawei {
        /// Input Live Photo or Motion Photo files or directories
        #[arg(required = true)]
        inputs: Vec<PathBuf>,

        /// Explicit paired .mov video path (single-file conversion)
        #[arg(long)]
        video: Option<PathBuf>,

        /// Output directory (defaults to each input file's directory)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Overwrite existing output files
        #[arg(short = 'y', long = "overwrite")]
        overwrite: bool,

        /// Compatibility mode: transcode HEIC->JPEG & LPCM->AAC via ffmpeg when needed (video copied bit-exact)
        #[arg(short = 'c', long = "compat")]
        compat: bool,
    },

    /// Convert Apple Live Photo pair(s) or Motion Photo(s) to vivo/iQOO OriginOS Live Photo (.jpg)
    #[command(aliases = ["vivo", "iqoo", "tovivo"])]
    ToVivo {
        /// Input Live Photo or Motion Photo files or directories
        #[arg(required = true)]
        inputs: Vec<PathBuf>,

        /// Explicit paired .mov video path (single-file conversion)
        #[arg(long)]
        video: Option<PathBuf>,

        /// Output directory (defaults to each input file's directory)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Overwrite existing output files
        #[arg(short = 'y', long = "overwrite")]
        overwrite: bool,

        /// Compatibility mode: transcode HEIC->JPEG & LPCM->AAC via ffmpeg when needed (video copied bit-exact)
        #[arg(short = 'c', long = "compat")]
        compat: bool,
    },

    /// Auto-detect or convert any input format to a target format (`live`, `motion`, `huawei`, `vivo`) in parallel
    #[command(aliases = ["conv", "c"])]
    Convert {
        /// Input files or directories
        #[arg(required = true)]
        inputs: Vec<PathBuf>,

        /// Target format: auto, live, motion, huawei, vivo
        #[arg(short = 't', long = "to", value_enum, default_value_t = TargetFormat::Auto)]
        to: TargetFormat,

        /// Explicit paired .mov video path (single-file conversion)
        #[arg(long)]
        video: Option<PathBuf>,

        /// Explicit UUID AssetIdentifier (single-file conversion to live)
        #[arg(long)]
        asset_id: Option<String>,

        /// Output directory (defaults to each input file's directory)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Overwrite existing output files
        #[arg(short = 'y', long = "overwrite")]
        overwrite: bool,

        /// Compatibility mode: transcode HEIC->JPEG & LPCM->AAC via ffmpeg when needed (video copied bit-exact)
        #[arg(short = 'c', long = "compat")]
        compat: bool,
    },

    /// Extract the embedded video stream (.mp4) from Motion Photos or Live Photos
    #[command(aliases = ["ex"])]
    Extract {
        /// Input Motion Photo or Live Photo files / directories
        #[arg(value_name = "PATH")]
        inputs: Vec<PathBuf>,
        /// Output directory (defaults to each input file's directory)
        #[arg(short, long, value_name = "DIR")]
        output: Option<PathBuf>,
        /// Overwrite existing output files
        #[arg(short = 'y', long)]
        overwrite: bool,
    },

    /// Print version (hidden subcommand alias)
    #[command(hide = true, aliases = ["ver"])]
    Version,
}

fn main() -> ExitCode {
    let lang = i18n::detect_lang();
    let cmd = i18n::localize_command(Cli::command(), lang);
    let matches = cmd.get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    match run(cli, lang) {
        Ok(has_errors) => {
            if has_errors {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(msg) => {
            eprintln!("{}: {msg}", i18n::err_prefix(lang));
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli, lang: Lang) -> Result<bool, String> {
    let quiet = cli.quiet;
    match cli.command {
        None => {
            if cli.inputs.is_empty() {
                return Err(i18n::msg_no_inputs_specified(lang).into());
            }
            run_convert(
                ConvertRequest {
                    inputs: cli.inputs,
                    target: cli.to,
                    video: cli.video,
                    asset_id: cli.asset_id,
                    output: cli.output,
                    overwrite: cli.overwrite,
                    compat: cli.compat,
                    quiet,
                    label: "convert",
                },
                lang,
            )
        }
        Some(Commands::Inspect { paths, json }) => {
            let (files, missing) = collect_files(&paths);
            if files.is_empty() && missing.is_empty() {
                return Err(i18n::msg_no_input_files_found(lang).into());
            }
            let mut results: Vec<(PathBuf, Result<InspectReport, String>)> = files
                .par_iter()
                .map(|p| (p.clone(), inspect_path(p).map_err(|e| e.to_string())))
                .collect();
            for p in missing {
                results.push((p, Err(missing_path_message(lang).to_string())));
            }

            let mut had_err = false;
            if json {
                println!("[");
                for (i, (p, res)) in results.iter().enumerate() {
                    let comma = if i + 1 < results.len() { "," } else { "" };
                    match res {
                        Ok(r) => println!("  {}{comma}", report_to_json(r)),
                        Err(e) => {
                            had_err = true;
                            println!(
                                "  {{\"path\": {}, \"error\": {}}}{comma}",
                                json_str(&p.display().to_string()),
                                json_str(e)
                            );
                        }
                    }
                }
                println!("]");
            } else {
                for (p, res) in results {
                    match res {
                        Ok(r) => {
                            if !quiet {
                                print_report(&r, lang);
                            }
                        }
                        Err(e) => {
                            had_err = true;
                            eprintln!("{}: {}: {e}", p.display(), i18n::err_prefix(lang));
                        }
                    }
                }
            }
            Ok(had_err)
        }

        Some(Commands::ToLive {
            inputs,
            output,
            overwrite,
            compat,
            asset_id,
        }) => run_convert(
            ConvertRequest {
                inputs,
                target: TargetFormat::Live,
                video: None,
                asset_id,
                output,
                overwrite,
                compat,
                quiet,
                label: "to-live",
            },
            lang,
        ),

        Some(Commands::ToMotion {
            inputs,
            video,
            output,
            overwrite,
            compat,
        }) => run_convert(
            ConvertRequest {
                inputs,
                target: TargetFormat::Motion,
                video,
                asset_id: None,
                output,
                overwrite,
                compat,
                quiet,
                label: "to-motion",
            },
            lang,
        ),

        Some(Commands::ToHuawei {
            inputs,
            video,
            output,
            overwrite,
            compat,
        }) => run_convert(
            ConvertRequest {
                inputs,
                target: TargetFormat::Huawei,
                video,
                asset_id: None,
                output,
                overwrite,
                compat,
                quiet,
                label: "to-huawei",
            },
            lang,
        ),

        Some(Commands::ToVivo {
            inputs,
            video,
            output,
            overwrite,
            compat,
        }) => run_convert(
            ConvertRequest {
                inputs,
                target: TargetFormat::Vivo,
                video,
                asset_id: None,
                output,
                overwrite,
                compat,
                quiet,
                label: "to-vivo",
            },
            lang,
        ),

        Some(Commands::Convert {
            inputs,
            to,
            video,
            asset_id,
            output,
            overwrite,
            compat,
        }) => run_convert(
            ConvertRequest {
                inputs,
                target: to,
                video,
                asset_id,
                output,
                overwrite,
                compat,
                quiet,
                label: "convert",
            },
            lang,
        ),

        Some(Commands::Extract {
            inputs,
            output,
            overwrite,
        }) => run_extract(inputs, output, overwrite, cli.quiet, lang),

        Some(Commands::Version) => {
            println!("livmo {}", env!("CARGO_PKG_VERSION"));
            Ok(false)
        }
    }
}

struct ConvertRequest {
    inputs: Vec<PathBuf>,
    target: TargetFormat,
    video: Option<PathBuf>,
    asset_id: Option<String>,
    output: Option<PathBuf>,
    overwrite: bool,
    compat: bool,
    quiet: bool,
    label: &'static str,
}

enum JobOutcome {
    Converted(String),
    Skipped(String),
}

#[derive(Clone)]
struct InputFile {
    path: PathBuf,
    base_dir: Option<PathBuf>,
}

enum ConvertJob {
    ToLive {
        input: PathBuf,
        base_dir: Option<PathBuf>,
        video: Option<PathBuf>,
    },
    ToMotion {
        image: PathBuf,
        base_dir: Option<PathBuf>,
        video: Option<PathBuf>,
        from_tag: &'static str,
    },
    ToHuawei {
        image: PathBuf,
        base_dir: Option<PathBuf>,
        video: Option<PathBuf>,
        from_tag: &'static str,
    },
    ToVivo {
        image: PathBuf,
        base_dir: Option<PathBuf>,
        video: Option<PathBuf>,
        from_tag: &'static str,
    },
    Skip {
        input: PathBuf,
        format_name: &'static str,
    },
}

fn is_huawei_report(report: &InspectReport) -> bool {
    report.kind == MediaKind::MotionPhoto
        && report.motion_version == Some(MotionPhotoVersion::HuaweiLive)
}

fn is_vivo_report(report: &InspectReport) -> bool {
    report.kind == MediaKind::MotionPhoto
        && report.motion_version == Some(MotionPhotoVersion::VivoLive)
}

fn is_candidate_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "heic" | "heif"
            )
        })
}

fn is_mov_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case("mov") || ext.eq_ignore_ascii_case("mp4")
        })
}

fn find_cross_input_mov(
    report: &InspectReport,
    explicit_movs: &[&InspectReport],
    single_image_input: bool,
) -> Option<PathBuf> {
    if explicit_movs.is_empty() {
        return None;
    }
    if let Some(ref aid) = report.asset_id
        && let Some(m) = explicit_movs
            .iter()
            .find(|m| m.asset_id.as_deref() == Some(aid.as_str()))
    {
        return Some(m.path.clone());
    }
    if let Some(stem) = report.path.file_stem()
        && let Some(m) = explicit_movs
            .iter()
            .find(|m| m.path.file_stem().is_some_and(|ms| ms.eq_ignore_ascii_case(stem)))
    {
        return Some(m.path.clone());
    }
    if single_image_input && explicit_movs.len() == 1 {
        return Some(explicit_movs[0].path.clone());
    }
    None
}

fn run_convert(req: ConvertRequest, lang: Lang) -> Result<bool, String> {
    let (files, missing) = collect_files_with_base(&req.inputs, true);
    if files.is_empty() && missing.is_empty() {
        return Err(i18n::msg_no_input_files_found(lang).into());
    }
    if req.asset_id.is_some() && files.len() > 1 {
        return Err(i18n::msg_asset_id_single_only(lang).into());
    }
    if req.video.is_some() && files.len() > 1 {
        return Err(i18n::msg_video_single_only(lang).into());
    }

    let mut jobs: Vec<ConvertJob> = Vec::new();
    let mut inspect_errors: Vec<(PathBuf, Result<JobOutcome, String>)> = missing
        .into_iter()
        .map(|p| (p, Err(missing_path_message(lang).to_string())))
        .collect();

    if files.is_empty() {
        return Ok(report_batch(req.label, &inspect_errors, req.quiet, lang));
    }

    if let Some(video_path) = req.video.clone() {
        let item = files[0].clone();
        match req.target {
            TargetFormat::Auto | TargetFormat::Motion => jobs.push(ConvertJob::ToMotion {
                image: item.path,
                base_dir: item.base_dir,
                video: Some(video_path),
                from_tag: "live->motion",
            }),
            TargetFormat::Huawei => jobs.push(ConvertJob::ToHuawei {
                image: item.path,
                base_dir: item.base_dir,
                video: Some(video_path),
                from_tag: "live->huawei",
            }),
            TargetFormat::Vivo => jobs.push(ConvertJob::ToVivo {
                image: item.path,
                base_dir: item.base_dir,
                video: Some(video_path),
                from_tag: "live->vivo",
            }),
            TargetFormat::Live => jobs.push(ConvertJob::ToLive {
                input: item.path,
                base_dir: item.base_dir,
                video: Some(video_path),
            }),
        }
    } else if req.inputs.len() == 1 && req.inputs[0].is_file() && req.target != TargetFormat::Auto {
        let item = files[0].clone();
        match req.target {
            TargetFormat::Live => {
                if let Ok(r) = inspect_path(&item.path)
                    && r.kind == MediaKind::LivePhotoImage
                    && find_live_photo_video_pair(&item.path).is_some()
                {
                    jobs.push(ConvertJob::Skip {
                        input: item.path,
                        format_name: "live_photo",
                    });
                } else {
                    jobs.push(ConvertJob::ToLive {
                        input: item.path,
                        base_dir: item.base_dir,
                        video: None,
                    });
                }
            }
            TargetFormat::Motion => jobs.push(ConvertJob::ToMotion {
                image: item.path,
                base_dir: item.base_dir,
                video: None,
                from_tag: "to-motion",
            }),
            TargetFormat::Huawei => jobs.push(ConvertJob::ToHuawei {
                image: item.path,
                base_dir: item.base_dir,
                video: None,
                from_tag: "to-huawei",
            }),
            TargetFormat::Vivo => jobs.push(ConvertJob::ToVivo {
                image: item.path,
                base_dir: item.base_dir,
                video: None,
                from_tag: "to-vivo",
            }),
            TargetFormat::Auto => unreachable!(),
        }
    } else {
        // Inspect all candidate inputs in parallel so we can pair Live Photos cleanly,
        // surface read/parse errors on candidate images, and avoid treating `.mov` sidecars as standalone inputs.
        let inspected: Vec<(&InputFile, Result<InspectReport, livmo_core::LivmoError>)> = files
            .par_iter()
            .map(|f| (f, inspect_path(&f.path)))
            .collect();

        let mut reports: Vec<(&InputFile, InspectReport)> = Vec::new();
        for (f, res) in inspected {
            match res {
                Ok(report) => reports.push((f, report)),
                Err(e) => {
                    inspect_errors.push((f.path.clone(), Err(i18n::format_core_error(lang, &e))));
                }
            }
        }

        let explicit_movs: Vec<&InspectReport> = reports
            .iter()
            .filter(|(f, r)| {
                f.base_dir.is_none()
                    && (is_mov_ext(&r.path)
                        || matches!(r.kind, MediaKind::LivePhotoVideo | MediaKind::Video))
            })
            .map(|(_, r)| r)
            .collect();

        let image_count = reports
            .iter()
            .filter(|(_, r)| !matches!(r.kind, MediaKind::LivePhotoVideo | MediaKind::Video))
            .count();
        let single_image_input = image_count == 1;

        for (f, report) in &reports {
            let is_huawei = is_huawei_report(report);
            let is_vivo = is_vivo_report(report);
            let is_motion = report.kind == MediaKind::MotionPhoto && !is_huawei && !is_vivo;
            let explicit_pair = if matches!(report.kind, MediaKind::LivePhotoImage | MediaKind::StillImage) {
                find_cross_input_mov(report, &explicit_movs, single_image_input)
            } else {
                None
            };
            let live_pair = if matches!(report.kind, MediaKind::LivePhotoImage | MediaKind::StillImage)
            {
                explicit_pair
                    .clone()
                    .or_else(|| find_live_photo_video_pair(&report.path))
            } else {
                None
            };
            let base_dir = f.base_dir.clone();

            match req.target {
                TargetFormat::Auto => {
                    if report.kind == MediaKind::MotionPhoto {
                        jobs.push(ConvertJob::ToLive {
                            input: report.path.clone(),
                            base_dir,
                            video: None,
                        });
                    } else if let Some(mov) = live_pair {
                        jobs.push(ConvertJob::ToMotion {
                            image: report.path.clone(),
                            base_dir,
                            video: Some(mov),
                            from_tag: "live->motion",
                        });
                    }
                }
                TargetFormat::Live => {
                    if report.kind == MediaKind::MotionPhoto {
                        jobs.push(ConvertJob::ToLive {
                            input: report.path.clone(),
                            base_dir,
                            video: None,
                        });
                    } else if let Some(mov) = explicit_pair {
                        jobs.push(ConvertJob::ToLive {
                            input: report.path.clone(),
                            base_dir,
                            video: Some(mov),
                        });
                    } else if report.kind == MediaKind::LivePhotoImage && live_pair.is_some() {
                        jobs.push(ConvertJob::Skip {
                            input: report.path.clone(),
                            format_name: "live_photo",
                        });
                    } else if let Some(mov) = live_pair {
                        jobs.push(ConvertJob::ToLive {
                            input: report.path.clone(),
                            base_dir,
                            video: Some(mov),
                        });
                    }
                }
                TargetFormat::Motion => {
                    if let Some(mov) = live_pair {
                        jobs.push(ConvertJob::ToMotion {
                            image: report.path.clone(),
                            base_dir,
                            video: Some(mov),
                            from_tag: "live->motion",
                        });
                    } else if is_huawei || is_vivo {
                        jobs.push(ConvertJob::ToMotion {
                            image: report.path.clone(),
                            base_dir,
                            video: None,
                            from_tag: if is_huawei { "huawei->motion" } else { "vivo->motion" },
                        });
                    } else if is_motion {
                        jobs.push(ConvertJob::Skip {
                            input: report.path.clone(),
                            format_name: "motion_photo",
                        });
                    }
                }
                TargetFormat::Huawei => {
                    if let Some(mov) = live_pair {
                        jobs.push(ConvertJob::ToHuawei {
                            image: report.path.clone(),
                            base_dir,
                            video: Some(mov),
                            from_tag: "live->huawei",
                        });
                    } else if is_motion || is_vivo {
                        jobs.push(ConvertJob::ToHuawei {
                            image: report.path.clone(),
                            base_dir,
                            video: None,
                            from_tag: if is_vivo { "vivo->huawei" } else { "motion->huawei" },
                        });
                    } else if is_huawei {
                        jobs.push(ConvertJob::Skip {
                            input: report.path.clone(),
                            format_name: "huawei_live",
                        });
                    }
                }
                TargetFormat::Vivo => {
                    if let Some(mov) = live_pair {
                        jobs.push(ConvertJob::ToVivo {
                            image: report.path.clone(),
                            base_dir,
                            video: Some(mov),
                            from_tag: "live->vivo",
                        });
                    } else if is_motion || is_huawei {
                        jobs.push(ConvertJob::ToVivo {
                            image: report.path.clone(),
                            base_dir,
                            video: None,
                            from_tag: if is_huawei { "huawei->vivo" } else { "motion->vivo" },
                        });
                    } else if is_vivo {
                        jobs.push(ConvertJob::Skip {
                            input: report.path.clone(),
                            format_name: "vivo_live",
                        });
                    }
                }
            }
        }
    }

    if jobs.is_empty() && inspect_errors.is_empty() {
        if !req.quiet {
            println!("{}", i18n::msg_no_convertible(lang));
        }
        return Ok(false);
    }

    let opts = ConvertOptions {
        overwrite: req.overwrite,
        asset_id: req.asset_id,
        mode: if req.compat {
            ConvertMode::Compat
        } else {
            ConvertMode::Lossless
        },
    };
    let transcoder = FfmpegTranscoder { lang };
    let tc_opt: Option<&dyn livmo_core::MediaTranscoder> =
        if req.compat { Some(&transcoder) } else { None };

    let mut outcomes: Vec<(PathBuf, Result<JobOutcome, String>)> = jobs
        .par_iter()
        .map(|job| match job {
            ConvertJob::ToLive {
                input,
                base_dir,
                video,
            } => {
                let out_dir = resolve_output_dir(input, base_dir.as_deref(), req.output.as_deref());
                let res = std::fs::create_dir_all(&out_dir)
                    .map_err(|e| e.to_string())
                    .and_then(|()| ensure_safe_output_dir(&out_dir, input, video.as_deref(), lang))
                    .and_then(|()| {
                        let call = match video {
                            Some(v) => pair_to_live_with_transcoder(input, v, &out_dir, &opts, tc_opt),
                            None => motion_to_live_with_transcoder(input, &out_dir, &opts, tc_opt),
                        };
                        call.map(|o| {
                            let src = match video {
                                Some(v) => format!("{} + {}", input.display(), v.display()),
                                None => format!("{}", input.display()),
                            };
                            JobOutcome::Converted(format!(
                                "[->live] {src} -> {} + {} (asset_id={})",
                                o.image_path.display(),
                                o.video_path.display(),
                                o.asset_id
                            ))
                        })
                        .map_err(|e| i18n::format_core_error(lang, &e))
                    });
                (input.clone(), res)
            }
            ConvertJob::ToMotion {
                image,
                base_dir,
                video,
                from_tag,
            } => {
                let out_dir = resolve_output_dir(image, base_dir.as_deref(), req.output.as_deref());
                let res = std::fs::create_dir_all(&out_dir)
                    .map_err(|e| e.to_string())
                    .and_then(|()| ensure_safe_output_dir(&out_dir, image, video.as_deref(), lang))
                    .and_then(|()| {
                        live_to_motion_with_transcoder(
                            image,
                            video.as_deref(),
                            &out_dir,
                            &opts,
                            tc_opt,
                        )
                        .map(|o| {
                            let src = match video {
                                Some(v) => format!("{} + {}", image.display(), v.display()),
                                None => format!("{}", image.display()),
                            };
                            JobOutcome::Converted(format!(
                                "[{from_tag}] {src} -> {} (video={} bytes)",
                                o.output_path.display(),
                                o.video_size
                            ))
                        })
                        .map_err(|e| i18n::format_core_error(lang, &e))
                    });
                (image.clone(), res)
            }
            ConvertJob::ToHuawei {
                image,
                base_dir,
                video,
                from_tag,
            } => {
                let out_dir = resolve_output_dir(image, base_dir.as_deref(), req.output.as_deref());
                let res = std::fs::create_dir_all(&out_dir)
                    .map_err(|e| e.to_string())
                    .and_then(|()| ensure_safe_output_dir(&out_dir, image, video.as_deref(), lang))
                    .and_then(|()| {
                        to_huawei_live_with_transcoder(
                            image,
                            video.as_deref(),
                            &out_dir,
                            &opts,
                            tc_opt,
                        )
                        .map(|o| {
                            let src = match video {
                                Some(v) => format!("{} + {}", image.display(), v.display()),
                                None => format!("{}", image.display()),
                            };
                            JobOutcome::Converted(format!(
                                "[{from_tag}] {src} -> {} (huawei_live, video={} bytes)",
                                o.output_path.display(),
                                o.video_size
                            ))
                        })
                        .map_err(|e| i18n::format_core_error(lang, &e))
                    });
                (image.clone(), res)
            }
            ConvertJob::ToVivo {
                image,
                base_dir,
                video,
                from_tag,
            } => {
                let out_dir = resolve_output_dir(image, base_dir.as_deref(), req.output.as_deref());
                let res = std::fs::create_dir_all(&out_dir)
                    .map_err(|e| e.to_string())
                    .and_then(|()| ensure_safe_output_dir(&out_dir, image, video.as_deref(), lang))
                    .and_then(|()| {
                        to_vivo_live_with_transcoder(
                            image,
                            video.as_deref(),
                            &out_dir,
                            &opts,
                            tc_opt,
                        )
                        .map(|o| {
                            let src = match video {
                                Some(v) => format!("{} + {}", image.display(), v.display()),
                                None => format!("{}", image.display()),
                            };
                            JobOutcome::Converted(format!(
                                "[{from_tag}] {src} -> {} (vivo_live, video={} bytes)",
                                o.output_path.display(),
                                o.video_size
                            ))
                        })
                        .map_err(|e| i18n::format_core_error(lang, &e))
                    });
                (image.clone(), res)
            }
            ConvertJob::Skip { input, format_name } => (
                input.clone(),
                Ok(JobOutcome::Skipped(format!(
                    "[skip] {} ({})",
                    input.display(),
                    i18n::msg_already_format(lang, format_name)
                ))),
            ),
        })
        .collect();
    outcomes.extend(inspect_errors);

    Ok(report_batch(req.label, &outcomes, req.quiet, lang))
}

fn run_extract(
    inputs: Vec<PathBuf>,
    output: Option<PathBuf>,
    overwrite: bool,
    quiet: bool,
    lang: Lang,
) -> Result<bool, String> {
    if inputs.is_empty() {
        return Err(i18n::msg_no_inputs_specified(lang).into());
    }
    let (files, missing) = collect_files_with_base(&inputs, true);
    if files.is_empty() && missing.is_empty() {
        return Err(i18n::msg_no_input_files_found(lang).into());
    }

    let inspected: Vec<(&InputFile, Result<InspectReport, livmo_core::LivmoError>)> = files
        .par_iter()
        .map(|f| (f, inspect_path(&f.path)))
        .collect();

    let mut targets: Vec<&InputFile> = Vec::new();
    let mut inspect_errors: Vec<(PathBuf, Result<JobOutcome, String>)> = missing
        .into_iter()
        .map(|p| (p, Err(missing_path_message(lang).to_string())))
        .collect();

    for (f, res) in inspected {
        match res {
            Ok(report) => {
                let extractable = report.kind == MediaKind::MotionPhoto
                    || (report.kind == MediaKind::LivePhotoImage
                        && find_live_photo_video_pair(&report.path).is_some());
                if extractable || f.base_dir.is_none() && !is_mov_ext(&report.path) {
                    targets.push(f);
                }
            }
            Err(e) => {
                inspect_errors.push((f.path.clone(), Err(i18n::format_core_error(lang, &e))));
            }
        }
    }

    if targets.is_empty() && inspect_errors.is_empty() {
        if !quiet {
            println!("{}", i18n::msg_no_extractable(lang));
        }
        return Ok(false);
    }

    let mut outcomes: Vec<(PathBuf, Result<JobOutcome, String>)> = targets
        .par_iter()
        .map(|item| {
            let out_dir = resolve_output_dir(&item.path, item.base_dir.as_deref(), output.as_deref());
            let stem = item
                .path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("motion");
            let out_mp4 = out_dir.join(format!("{stem}.mp4"));

            let res = if !overwrite && out_mp4.exists() {
                Err(format!(
                    "output file already exists: {} (pass -y / --overwrite)",
                    out_mp4.display()
                ))
            } else {
                std::fs::create_dir_all(&out_dir)
                    .map_err(|e| e.to_string())
                    .and_then(|()| {
                        extract_motion_video(&item.path, &out_mp4)
                            .map(|bytes| {
                                JobOutcome::Converted(format!(
                                    "[extract] {} -> {} ({bytes} bytes)",
                                    item.path.display(),
                                    out_mp4.display()
                                ))
                            })
                            .map_err(|e| i18n::format_core_error(lang, &e))
                    })
            };
            (item.path.clone(), res)
        })
        .collect();
    outcomes.extend(inspect_errors);

    Ok(report_batch("extract", &outcomes, quiet, lang))
}

fn missing_path_message(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "文件或目录不存在",
        Lang::En => "no such file or directory",
    }
}

fn collect_files(inputs: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (files, missing) = collect_files_with_base(inputs, false);
    (files.into_iter().map(|f| f.path).collect(), missing)
}

fn collect_files_with_base(inputs: &[PathBuf], filter_dir_images: bool) -> (Vec<InputFile>, Vec<PathBuf>) {
    let mut files = Vec::new();
    let mut missing = Vec::new();
    let mut seen = HashSet::new();

    for path in inputs {
        if path.is_file() {
            let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            if seen.insert(key) {
                files.push(InputFile {
                    path: path.clone(),
                    base_dir: None,
                });
            }
        } else if path.is_dir() {
            for entry in WalkDir::new(path)
                .into_iter()
                .filter_entry(|e| e.depth() == 0 || !is_ignored_dir_or_hidden(e))
                .filter_map(Result::ok)
            {
                if entry.file_type().is_file() {
                    let p = entry.into_path();
                    if filter_dir_images && !is_candidate_image_ext(&p) {
                        continue;
                    }
                    let key = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
                    if seen.insert(key) {
                        files.push(InputFile {
                            path: p,
                            base_dir: Some(path.clone()),
                        });
                    }
                }
            }
        } else {
            missing.push(path.clone());
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    (files, missing)
}

fn is_ignored_dir_or_hidden(entry: &walkdir::DirEntry) -> bool {
    entry.file_name().to_str().is_some_and(|name| {
        name.starts_with('.') || (entry.file_type().is_dir() && name == "livmo_out")
    })
}

fn ensure_safe_output_dir(
    out_dir: &Path,
    image: &Path,
    video: Option<&Path>,
    lang: Lang,
) -> Result<(), String> {
    let out_canon = std::fs::canonicalize(out_dir).unwrap_or_else(|_| out_dir.to_path_buf());
    let img_parent = image
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let img_parent_canon =
        std::fs::canonicalize(img_parent).unwrap_or_else(|_| img_parent.to_path_buf());
    let same_img_dir = out_canon == img_parent_canon;

    let same_vid_dir = video.is_some_and(|v| {
        let vp = v
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let vp_canon = std::fs::canonicalize(vp).unwrap_or_else(|_| vp.to_path_buf());
        out_canon == vp_canon
    });

    if same_img_dir || same_vid_dir {
        let stem = image.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let img_ext = image
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        let collides_img = same_img_dir
            && matches!(img_ext.as_deref(), Some("jpg" | "jpeg" | "heic" | "heif"))
            && image.file_stem().and_then(|s| s.to_str()) == Some(stem);
        let collides_vid = same_vid_dir
            && video
                .and_then(|v| v.extension().and_then(|e| e.to_str()))
                .is_some_and(|e| e.eq_ignore_ascii_case("mov"));
        if collides_img || collides_vid {
            return Err(match lang {
                Lang::Zh => format!(
                    "输出目录与输入文件相同（{}），为防止覆盖原图请省略 -o（将输出到 livmo_out/）或指定其他 -o 目录",
                    out_dir.display()
                ),
                Lang::En => format!(
                    "output directory matches input ({}); omit -o (uses livmo_out/) or choose a different -o directory to avoid overwriting source files",
                    out_dir.display()
                ),
            });
        }
    }
    Ok(())
}

fn resolve_output_dir(
    input: &Path,
    base_dir: Option<&Path>,
    explicit: Option<&Path>,
) -> PathBuf {
    match explicit {
        Some(dir) => {
            if let Some(base) = base_dir
                && let Ok(rel_parent) = input
                    .parent()
                    .unwrap_or_else(|| Path::new(""))
                    .strip_prefix(base)
                && !rel_parent.as_os_str().is_empty()
            {
                return dir.join(rel_parent);
            }
            dir.to_path_buf()
        }
        None => {
            if let Some(base) = base_dir {
                let default_root = base.join("livmo_out");
                if let Ok(rel_parent) = input
                    .parent()
                    .unwrap_or_else(|| Path::new(""))
                    .strip_prefix(base)
                    && !rel_parent.as_os_str().is_empty()
                {
                    return default_root.join(rel_parent);
                }
                return default_root;
            }
            let parent = input
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            parent.join("livmo_out")
        }
    }
}

fn report_batch(
    label: &str,
    outcomes: &[(PathBuf, Result<JobOutcome, String>)],
    quiet: bool,
    lang: Lang,
) -> bool {
    let mut ok_count = 0usize;
    let mut skip_count = 0usize;
    let mut err_count = 0usize;
    for (input, res) in outcomes {
        match res {
            Ok(JobOutcome::Converted(msg)) => {
                ok_count += 1;
                if !quiet {
                    println!("{msg}");
                }
            }
            Ok(JobOutcome::Skipped(msg)) => {
                skip_count += 1;
                if !quiet {
                    println!("{msg}");
                }
            }
            Err(err) => {
                err_count += 1;
                eprintln!("{}: {}: {err}", input.display(), i18n::err_prefix(lang));
            }
        }
    }
    if !quiet {
        println!(
            "{}",
            i18n::msg_batch_summary(lang, label, ok_count, skip_count, err_count)
        );
    }
    err_count > 0
}

fn print_report(r: &InspectReport, lang: Lang) {
    println!("{}", r.path.display());
    println!("  {}: {}", i18n::label_kind(lang), i18n::kind_display(lang, r.kind));
    if let Some(fmt) = r.image_format {
        println!("  image_format: {}", fmt.as_str());
    }
    if let Some(ver) = r.motion_version {
        println!("  motion_version: {}", ver.as_str());
    }
    if let Some(id) = &r.asset_id {
        println!("  asset_id: {id}");
    }
    if let Some(off) = r.video_offset {
        println!("  video_offset: {off}");
    }
    if let Some(len) = r.video_length {
        println!("  video_length: {len}");
    }
    if let Some(pts) = r.presentation_timestamp_us {
        println!("  presentation_timestamp_us: {pts}");
    }
    if r.has_still_image_time {
        println!("  has_still_image_time: true");
    }
    println!("  file_size: {}", r.file_size);
}

fn report_to_json(r: &InspectReport) -> String {
    let opt_str = |v: Option<&str>| match v {
        Some(s) => json_str(s),
        None => "null".to_string(),
    };
    let opt_u64 = |v: Option<u64>| match v {
        Some(n) => n.to_string(),
        None => "null".to_string(),
    };
    let opt_i64 = |v: Option<i64>| match v {
        Some(n) => n.to_string(),
        None => "null".to_string(),
    };

    format!(
        "{{\"path\": {}, \"kind\": {}, \"image_format\": {}, \"motion_version\": {}, \"asset_id\": {}, \"video_offset\": {}, \"video_length\": {}, \"presentation_timestamp_us\": {}, \"has_still_image_time\": {}, \"file_size\": {}}}",
        json_str(&r.path.display().to_string()),
        json_str(r.kind.as_str()),
        opt_str(r.image_format.map(|f| f.as_str())),
        opt_str(r.motion_version.map(|v| v.as_str())),
        opt_str(r.asset_id.as_deref()),
        opt_u64(r.video_offset),
        opt_u64(r.video_length),
        opt_i64(r.presentation_timestamp_us),
        r.has_still_image_time,
        r.file_size
    )
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
