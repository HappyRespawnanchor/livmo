use clap::{Arg, ArgAction, Command};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

/// Detect display language using POSIX locale environment precedence:
/// `LIVMO_LANG` -> `LC_ALL` -> `LC_MESSAGES` -> `LANGUAGE` -> `LANG`.
pub fn detect_lang() -> Lang {
    for var in ["LIVMO_LANG", "LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(raw) = std::env::var(var) {
            let candidate = if var == "LANGUAGE" {
                raw.split(':').next().unwrap_or("").trim()
            } else {
                raw.trim()
            };
            if candidate.is_empty() {
                continue;
            }
            if candidate.eq_ignore_ascii_case("c") || candidate.eq_ignore_ascii_case("posix") {
                return Lang::En;
            }
            if candidate.to_ascii_lowercase().starts_with("zh") {
                return Lang::Zh;
            }
            return Lang::En;
        }
    }
    Lang::En
}

const ROOT_HELP_TEMPLATE_ZH: &str = "\
{before-help}{about-with-newline}
用法: {usage}

子命令:
{subcommands}

参数:
{positionals}

选项:
{options}{after-help}";

const SUB_HELP_TEMPLATE_ZH: &str = "\
{before-help}{about-with-newline}
用法: {usage}

参数:
{positionals}

选项:
{options}{after-help}";

/// Localize the clap command tree for the detected language.
pub fn localize_command(cmd: Command, lang: Lang) -> Command {
    let version_arg = Arg::new("version")
        .short('V')
        .short_alias('v')
        .long("version")
        .alias("ver")
        .action(ArgAction::Version)
        .help(match lang {
            Lang::En => "Print version",
            Lang::Zh => "显示版本信息",
        });

    if lang == Lang::En {
        return cmd.arg(version_arg);
    }

    let help_arg = || {
        Arg::new("help")
            .short('h')
            .long("help")
            .action(ArgAction::Help)
            .help("显示帮助信息（使用 '--help' 查看更详细说明）")
    };

    cmd.about("Google Motion Photo 与 Apple Live Photo 无损双向转换工具")
        .override_usage("livmo [选项] [路径]...\n       livmo <子命令>")
        .help_template(ROOT_HELP_TEMPLATE_ZH)
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .arg(help_arg().global(true))
        .arg(version_arg)
        .mut_arg("inputs", |a| {
            a.value_name("路径")
                .help("输入文件或目录（省略子命令时默认等价于 `livmo convert`）")
        })
        .mut_arg("output", |a| {
            a.value_name("目录")
                .help("输出目录（默认输出到各输入文件所在目录）")
        })
        .mut_arg("overwrite", |a| a.help("覆盖已存在的输出文件"))
        .mut_arg("compat", |a| {
            a.help("兼容模式：仅在需要时将 HEIC 转码为 JPEG、LPCM 转码为 AAC（视频流无损直拷）")
        })
        .mut_arg("quiet", |a| a.help("静默模式，仅输出错误信息"))
        .after_help(
            "\
示例:
  livmo ./photos -o ./out -y            自动识别目录并并行双向转换（`convert` 简写）
  livmo ./photos -o ./out -c            兼容模式转换（iPhone HEIC + LPCM 自动转安卓通吃 JPG）
  livmo to-live PXL_001.jpg -o ./out    将 Motion Photo 转为 Live Photo（.jpg + .mov）
  livmo to-motion IMG_001.jpg -o ./out  将 Live Photo 配对转为 Motion Photo（.jpg）
  livmo inspect ./photos --json         以 JSON 格式查看文件元数据",
        )
        .mut_subcommand("inspect", |sub| {
            sub.about("查看一个或多个文件/目录的动态照片元数据")
                .override_usage("livmo inspect [选项] <路径>...")
                .help_template(SUB_HELP_TEMPLATE_ZH)
                .disable_help_flag(true)
                .arg(help_arg())
                .mut_arg("paths", |a| a.value_name("路径").help("输入文件或目录"))
                .mut_arg("json", |a| a.help("以机器可读的 JSON 格式输出"))
        })
        .mut_subcommand("to-live", |sub| {
            sub.about("将 Google Motion Photo 转换为 Apple Live Photo（.jpg + .mov）")
                .override_usage("livmo to-live [选项] <路径>...")
                .help_template(SUB_HELP_TEMPLATE_ZH)
                .disable_help_flag(true)
                .arg(help_arg())
                .mut_arg("inputs", |a| {
                    a.value_name("路径").help("输入 Motion Photo 文件或目录")
                })
                .mut_arg("output", |a| {
                    a.value_name("目录")
                        .help("输出目录（默认输出到各输入文件所在目录）")
                })
                .mut_arg("overwrite", |a| a.help("覆盖已存在的输出文件"))
                .mut_arg("compat", |a| a.help("启用兼容模式转码（需要时）"))
                .mut_arg("asset_id", |a| {
                    a.value_name("UUID").help("显式指定 UUID AssetIdentifier（仅单文件转换）")
                })
        })
        .mut_subcommand("to-motion", |sub| {
            sub.about("将 Apple Live Photo 或华为/鸿蒙动态照片转换为 Google Motion Photo（.jpg）")
                .override_usage("livmo to-motion [选项] <路径>...")
                .help_template(SUB_HELP_TEMPLATE_ZH)
                .disable_help_flag(true)
                .arg(help_arg())
                .mut_arg("inputs", |a| {
                    a.value_name("路径").help("输入 Live Photo 或动态照片文件/目录")
                })
                .mut_arg("video", |a| {
                    a.value_name("MOV")
                        .help("显式指定配对的 .mov 视频路径（仅单文件转换）")
                })
                .mut_arg("output", |a| {
                    a.value_name("目录")
                        .help("输出目录（默认输出到各输入文件所在目录）")
                })
                .mut_arg("overwrite", |a| a.help("覆盖已存在的输出文件"))
                .mut_arg("compat", |a| {
                    a.help("兼容模式：仅在需要时将 HEIC 转码为 JPEG、LPCM 转码为 AAC（视频流无损直拷）")
                })
        })
        .mut_subcommand("to-huawei", |sub| {
            sub.about("将 Apple Live Photo 或 Google Motion Photo 转换为华为/鸿蒙动态照片（.jpg）")
                .override_usage("livmo to-huawei [选项] <路径>...")
                .help_template(SUB_HELP_TEMPLATE_ZH)
                .disable_help_flag(true)
                .arg(help_arg())
                .mut_arg("inputs", |a| {
                    a.value_name("路径").help("输入 Live Photo 或 Motion Photo 文件/目录")
                })
                .mut_arg("video", |a| {
                    a.value_name("MOV")
                        .help("显式指定配对的 .mov 视频路径（仅单文件转换）")
                })
                .mut_arg("output", |a| {
                    a.value_name("目录")
                        .help("输出目录（默认输出到各输入文件所在目录）")
                })
                .mut_arg("overwrite", |a| a.help("覆盖已存在的输出文件"))
                .mut_arg("compat", |a| {
                    a.help("兼容模式：仅在需要时将 HEIC 转码为 JPEG、LPCM 转码为 AAC（视频流无损直拷）")
                })
        })
        .mut_subcommand("convert", |sub| {
            sub.about("自动识别 Motion Photo 与 Live Photo 配对并并行转换")
                .override_usage("livmo convert [选项] <路径>...")
                .help_template(SUB_HELP_TEMPLATE_ZH)
                .disable_help_flag(true)
                .arg(help_arg())
                .mut_arg("inputs", |a| a.value_name("路径").help("输入文件或目录"))
                .mut_arg("output", |a| {
                    a.value_name("目录")
                        .help("输出目录（默认输出到各输入文件所在目录）")
                })
                .mut_arg("overwrite", |a| a.help("覆盖已存在的输出文件"))
                .mut_arg("compat", |a| {
                    a.help("兼容模式：仅在需要时将 HEIC 转码为 JPEG、LPCM 转码为 AAC（视频流无损直拷）")
                })
        })
}

pub fn err_prefix(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "error",
        Lang::Zh => "错误",
    }
}

pub fn msg_no_inputs_specified(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "no input files or directories specified",
        Lang::Zh => "未指定输入文件或目录",
    }
}

pub fn msg_no_input_files_found(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "no input files found",
        Lang::Zh => "未找到任何输入文件",
    }
}

pub fn msg_asset_id_single_only(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "--asset-id can only be used with a single input file",
        Lang::Zh => "--asset-id 仅支持在转换单个文件时使用",
    }
}

pub fn msg_video_single_only(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "--video can only be used with a single input image",
        Lang::Zh => "--video 仅支持在转换单张图片时使用",
    }
}

pub fn msg_no_convertible(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No convertible Motion Photos or Live Photo pairs found.",
        Lang::Zh => "未发现可转换的 Motion Photo 或 Live Photo 配对文件。",
    }
}

pub fn msg_batch_summary(lang: Lang, label: &str, ok_count: usize, err_count: usize) -> String {
    match lang {
        Lang::En => format!("{label}: {ok_count} succeeded, {err_count} failed"),
        Lang::Zh => format!("{label}: 成功 {ok_count} 个，失败 {err_count} 个"),
    }
}

pub fn msg_ffmpeg_not_found(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "ffmpeg was not found in PATH (required for --compat HEIC/LPCM transcoding)",
        Lang::Zh => "未在 PATH 中找到 ffmpeg（--compat 兼容模式转码 HEIC/LPCM 时需要）",
    }
}

pub fn label_kind(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "kind",
        Lang::Zh => "类型",
    }
}

pub fn kind_display(lang: Lang, kind: livmo_core::MediaKind) -> &'static str {
    match lang {
        Lang::En => kind.as_str(),
        Lang::Zh => match kind {
            livmo_core::MediaKind::MotionPhoto => "motion_photo (动态照片)",
            livmo_core::MediaKind::LivePhotoImage => "live_photo_image (实况照片图像)",
            livmo_core::MediaKind::LivePhotoVideo => "live_photo_video (实况照片视频)",
            livmo_core::MediaKind::StillImage => "still_image (静态图片)",
            livmo_core::MediaKind::Video => "video (普通视频)",
            livmo_core::MediaKind::Unknown => "unknown (未知格式)",
        },
    }
}
