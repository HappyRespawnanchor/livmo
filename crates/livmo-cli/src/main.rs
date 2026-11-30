use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use rayon::prelude::*;
use walkdir::WalkDir;

mod i18n;
mod transcode;
use i18n::Lang;
use transcode::FfmpegTranscoder;

use livmo_core::{
    ConvertMode, ConvertOptions, InspectReport, MediaKind, find_live_photo_video_pair,
    inspect_path, live_to_motion_with_transcoder, motion_to_live_with_transcoder,
    to_huawei_live_with_transcoder,
};

#[derive(Parser)]
#[command(
    name = "livmo",
    version,
    disable_version_flag = true,
    about = "Lossless bidirectional converter between Google Motion Photo and Apple Live Photo",
    args_conflicts_with_subcommands = true,
    arg_required_else_help = true,
    after_help = "\
Examples:
  livmo ./photos -o ./out -y            Auto-detect & convert directory (shorthand for `convert`)
  livmo ./photos -o ./out -c            Compatibility mode (transcode HEIC->JPG, LPCM->AAC; copy video)
  livmo to-live PXL_001.jpg -o ./out    Convert Motion Photo -> Live Photo (.jpg + .mov)
  livmo to-motion IMG_001.jpg -o ./out  Convert Live Photo pair -> Motion Photo (.jpg)
  livmo inspect ./photos --json         Inspect metadata as JSON"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Input files or directories (shorthand for `livmo convert <INPUTS>...`)
    inputs: Vec<PathBuf>,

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

    /// Auto-detect Motion Photos and Live Photo pairs and convert them in parallel
    #[command(aliases = ["conv", "c"])]
    Convert {
        /// Input files or directories
        #[arg(required = true)]
        inputs: Vec<PathBuf>,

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
            run_convert(cli.inputs, cli.output, cli.overwrite, cli.compat, quiet, lang)
        }
        Some(Commands::Inspect { paths, json }) => {
            let files = collect_files(&paths);
            if files.is_empty() {
                return Err(i18n::msg_no_input_files_found(lang).into());
            }
            let results: Vec<(PathBuf, Result<InspectReport, String>)> = files
                .par_iter()
                .map(|p| (p.clone(), inspect_path(p).map_err(|e| e.to_string())))
                .collect();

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
        }) => {
            let files = collect_files(&inputs);
            if files.is_empty() {
                return Err(i18n::msg_no_input_files_found(lang).into());
            }
            if asset_id.is_some() && files.len() > 1 {
                return Err(i18n::msg_asset_id_single_only(lang).into());
            }

            let opts = ConvertOptions {
                overwrite,
                asset_id,
                mode: if compat {
                    ConvertMode::Compat
                } else {
                    ConvertMode::Lossless
                },
            };
            let transcoder = FfmpegTranscoder { lang };

            let outcomes: Vec<(PathBuf, Result<String, String>)> = files
                .par_iter()
                .map(|input| {
                    let out_dir = resolve_output_dir(input, output.as_deref());
                    let res = motion_to_live_with_transcoder(
                        input,
                        &out_dir,
                        &opts,
                        if compat { Some(&transcoder) } else { None },
                    )
                    .map(|o| {
                        format!(
                            "{} -> {} + {} (asset_id={})",
                            input.display(),
                            o.image_path.display(),
                            o.video_path.display(),
                            o.asset_id
                        )
                    })
                    .map_err(|e| e.to_string());
                    (input.clone(), res)
                })
                .collect();

            Ok(report_batch("to-live", &outcomes, quiet, lang))
        }

        Some(Commands::ToMotion {
            inputs,
            video,
            output,
            overwrite,
            compat,
        }) => {
            let files = collect_files(&inputs);
            if files.is_empty() {
                return Err(i18n::msg_no_input_files_found(lang).into());
            }
            if video.is_some() && files.len() > 1 {
                return Err(i18n::msg_video_single_only(lang).into());
            }

            let opts = ConvertOptions {
                overwrite,
                asset_id: None,
                mode: if compat {
                    ConvertMode::Compat
                } else {
                    ConvertMode::Lossless
                },
            };
            let transcoder = FfmpegTranscoder { lang };

            let outcomes: Vec<(PathBuf, Result<String, String>)> = files
                .par_iter()
                .map(|input| {
                    let out_dir = resolve_output_dir(input, output.as_deref());
                    let res = live_to_motion_with_transcoder(
                        input,
                        video.as_deref(),
                        &out_dir,
                        &opts,
                        if compat { Some(&transcoder) } else { None },
                    )
                    .map(|o| {
                        format!(
                            "{} -> {} (video={} bytes)",
                            input.display(),
                            o.output_path.display(),
                            o.video_size
                        )
                    })
                    .map_err(|e| e.to_string());
                    (input.clone(), res)
                })
                .collect();

            Ok(report_batch("to-motion", &outcomes, quiet, lang))
        }

        Some(Commands::ToHuawei {
            inputs,
            video,
            output,
            overwrite,
            compat,
        }) => {
            let files = collect_files(&inputs);
            if files.is_empty() {
                return Err(i18n::msg_no_input_files_found(lang).into());
            }
            if video.is_some() && files.len() > 1 {
                return Err(i18n::msg_video_single_only(lang).into());
            }

            let opts = ConvertOptions {
                overwrite,
                asset_id: None,
                mode: if compat {
                    ConvertMode::Compat
                } else {
                    ConvertMode::Lossless
                },
            };
            let transcoder = FfmpegTranscoder { lang };

            let outcomes: Vec<(PathBuf, Result<String, String>)> = files
                .par_iter()
                .map(|input| {
                    let out_dir = resolve_output_dir(input, output.as_deref());
                    let res = to_huawei_live_with_transcoder(
                        input,
                        video.as_deref(),
                        &out_dir,
                        &opts,
                        if compat { Some(&transcoder) } else { None },
                    )
                    .map(|o| {
                        format!(
                            "{} -> {} (huawei_live, video={} bytes)",
                            input.display(),
                            o.output_path.display(),
                            o.video_size
                        )
                    })
                    .map_err(|e| e.to_string());
                    (input.clone(), res)
                })
                .collect();

            Ok(report_batch("to-huawei", &outcomes, quiet, lang))
        }

        Some(Commands::Convert {
            inputs,
            output,
            overwrite,
            compat,
        }) => run_convert(inputs, output, overwrite, compat, quiet, lang),

        Some(Commands::Version) => {
            println!("livmo {}", env!("CARGO_PKG_VERSION"));
            Ok(false)
        }
    }
}

fn run_convert(
    inputs: Vec<PathBuf>,
    output: Option<PathBuf>,
    overwrite: bool,
    compat: bool,
    quiet: bool,
    lang: Lang,
) -> Result<bool, String> {
    let files = collect_files(&inputs);
    if files.is_empty() {
        return Err(i18n::msg_no_input_files_found(lang).into());
    }

    // Inspect all inputs in parallel first so we can pair Live Photos cleanly
    // and avoid double-processing paired `.mov` files.
    let inspected: Vec<InspectReport> = files
        .par_iter()
        .filter_map(|p| inspect_path(p).ok())
        .collect();

    let mut paired_videos: HashSet<PathBuf> = HashSet::new();
    let mut jobs: Vec<ConvertJob> = Vec::new();

    for report in &inspected {
        match report.kind {
            MediaKind::MotionPhoto => {
                jobs.push(ConvertJob::MotionToLive(report.path.clone()));
            }
            MediaKind::LivePhotoImage | MediaKind::StillImage => {
                if let Some(mov) = find_live_photo_video_pair(&report.path) {
                    let canonical_mov = std::fs::canonicalize(&mov).unwrap_or(mov.clone());
                    paired_videos.insert(canonical_mov);
                    jobs.push(ConvertJob::LiveToMotion {
                        image: report.path.clone(),
                        video: mov,
                    });
                }
            }
            MediaKind::LivePhotoVideo | MediaKind::Video | MediaKind::Unknown => {}
        }
    }

    let _ = paired_videos;
    if jobs.is_empty() {
        if !quiet {
            println!("{}", i18n::msg_no_convertible(lang));
        }
        return Ok(false);
    }

    let opts = ConvertOptions {
        overwrite,
        asset_id: None,
        mode: if compat {
            ConvertMode::Compat
        } else {
            ConvertMode::Lossless
        },
    };
    let transcoder = FfmpegTranscoder { lang };

    let outcomes: Vec<(PathBuf, Result<String, String>)> = jobs
        .par_iter()
        .map(|job| match job {
            ConvertJob::MotionToLive(input) => {
                let out_dir = resolve_output_dir(input, output.as_deref());
                let res = motion_to_live_with_transcoder(
                    input,
                    &out_dir,
                    &opts,
                    if compat { Some(&transcoder) } else { None },
                )
                .map(|o| {
                    format!(
                        "[motion->live] {} -> {} + {}",
                        input.display(),
                        o.image_path.display(),
                        o.video_path.display()
                    )
                })
                .map_err(|e| e.to_string());
                (input.clone(), res)
            }
            ConvertJob::LiveToMotion { image, video } => {
                let out_dir = resolve_output_dir(image, output.as_deref());
                let res = live_to_motion_with_transcoder(
                    image,
                    Some(video),
                    &out_dir,
                    &opts,
                    if compat { Some(&transcoder) } else { None },
                )
                .map(|o| {
                    format!(
                        "[live->motion] {} + {} -> {}",
                        image.display(),
                        video.display(),
                        o.output_path.display()
                    )
                })
                .map_err(|e| e.to_string());
                (image.clone(), res)
            }
        })
        .collect();

    Ok(report_batch("convert", &outcomes, quiet, lang))
}

enum ConvertJob {
    MotionToLive(PathBuf),
    LiveToMotion { image: PathBuf, video: PathBuf },
}

fn collect_files(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut seen = HashSet::new();

    for path in inputs {
        if path.is_file() {
            let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            if seen.insert(key) {
                files.push(path.clone());
            }
        } else if path.is_dir() {
            for entry in WalkDir::new(path)
                .into_iter()
                .filter_entry(|e| e.depth() == 0 || !is_hidden_entry(e))
                .filter_map(Result::ok)
            {
                if entry.file_type().is_file() {
                    let p = entry.into_path();
                    let key = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
                    if seen.insert(key) {
                        files.push(p);
                    }
                }
            }
        }
    }
    files.sort();
    files
}

fn is_hidden_entry(entry: &walkdir::DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .is_some_and(|name| name.starts_with('.'))
}

fn resolve_output_dir(input: &Path, explicit: Option<&Path>) -> PathBuf {
    match explicit {
        Some(dir) => dir.to_path_buf(),
        None => input
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf(),
    }
}

fn report_batch(
    label: &str,
    outcomes: &[(PathBuf, Result<String, String>)],
    quiet: bool,
    lang: Lang,
) -> bool {
    let mut ok_count = 0usize;
    let mut err_count = 0usize;
    for (input, res) in outcomes {
        match res {
            Ok(msg) => {
                ok_count += 1;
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
        println!("{}", i18n::msg_batch_summary(lang, label, ok_count, err_count));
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
