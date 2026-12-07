use clap::{Arg, ArgAction, Command};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

/// Detect display language using standard POSIX / GNU gettext locale conventions on Unix:
/// `LC_ALL` -> `LC_MESSAGES` -> `LANG` (with `LANGUAGE` honored when the active locale is not `C`/`POSIX`).
/// Non-Unix platforms always use English.
pub fn detect_lang() -> Lang {
    #[cfg(unix)]
    {
        detect_lang_unix()
    }
    #[cfg(not(unix))]
    {
        Lang::En
    }
}

#[cfg(unix)]
fn is_c_locale(val: &str) -> bool {
    val.eq_ignore_ascii_case("c")
        || val.eq_ignore_ascii_case("posix")
        || val.len() >= 2 && val[..2].eq_ignore_ascii_case("c.")
}

#[cfg(unix)]
fn parse_lang_tag(val: &str) -> Lang {
    let lower = val.trim().to_ascii_lowercase();
    if lower.starts_with("zh") {
        Lang::Zh
    } else {
        Lang::En
    }
}

#[cfg(unix)]
fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

#[cfg(unix)]
fn detect_lang_language_list() -> Option<Lang> {
    let raw = non_empty_env("LANGUAGE")?;
    for part in raw.split(':') {
        let candidate = part.trim();
        if candidate.is_empty() {
            continue;
        }
        if is_c_locale(candidate) {
            return Some(Lang::En);
        }
        return Some(parse_lang_tag(candidate));
    }
    None
}

#[cfg(unix)]
fn detect_lang_unix() -> Lang {
    if let Some(lc_all) = non_empty_env("LC_ALL") {
        if is_c_locale(&lc_all) {
            return Lang::En;
        }
        return parse_lang_tag(&lc_all);
    }

    for var in ["LC_MESSAGES", "LANG"] {
        if let Some(val) = non_empty_env(var) {
            if is_c_locale(&val) {
                return Lang::En;
            }
            if let Some(lang) = detect_lang_language_list() {
                return lang;
            }
            return parse_lang_tag(&val);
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

    cmd.about("Google Motion Photo、Apple Live Photo、华为动态照片与 vivo 动态照片无损四格式互转工具")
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
        .mut_arg("to", |a| {
            a.value_name("格式")
                .help("目标格式: auto（自动互转）、live（苹果实况）、motion（谷歌动态）、huawei（华为动态）、vivo（vivo 动态）")
        })
        .mut_arg("video", |a| {
            a.value_name("MOV")
                .help("显式指定配对的 .mov 视频路径（仅单文件转换）")
        })
        .mut_arg("asset_id", |a| {
            a.value_name("UUID")
                .help("显式指定 UUID AssetIdentifier（仅单文件转为 live 时有效）")
        })
        .mut_arg("output", |a| {
            a.value_name("目录")
                .help("输出目录（默认输出到各输入文件所在目录下的 livmo_out/）")
        })
        .mut_arg("overwrite", |a| a.help("覆盖已存在的输出文件"))
        .mut_arg("compat", |a| {
            a.help("兼容模式：仅在需要时将 HEIC 转码为 JPEG、LPCM 转码为 AAC（视频流无损直拷）")
        })
        .mut_arg("quiet", |a| a.help("静默模式，仅输出错误信息"))
        .after_help(
            "\
示例:
  livmo ./photos -t huawei -o ./out     将目录内所有实况/动态照片统一转为华为动态照片
  livmo ./photos -t motion -o ./out     统一转为 Google Motion Photo（.jpg）
  livmo ./photos -t live -o ./out       统一转为 Apple Live Photo（.jpg + .mov）
  livmo ./photos -o ./out -c            自动互转并启用兼容模式（HEIC/LPCM 自动转码）
  livmo IMG_001.jpg --video a.mov -t huawei  手动指定配对视频并转为华为动态照片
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
        .mut_subcommand("to-vivo", |sub| {
            sub.about("将 Apple Live Photo 或其他动态照片转换为 vivo / iQOO 动态照片（.jpg）")
                .override_usage("livmo to-vivo [选项] <路径>...")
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
            sub.about("自动识别或按目标格式（live / motion / huawei / vivo）并行转换")
                .override_usage("livmo convert [选项] <路径>...")
                .help_template(SUB_HELP_TEMPLATE_ZH)
                .disable_help_flag(true)
                .arg(help_arg())
                .mut_arg("inputs", |a| a.value_name("路径").help("输入文件或目录"))
                .mut_arg("to", |a| {
                    a.value_name("格式")
                        .help("目标格式: auto（自动互转）、live（苹果实况）、motion（谷歌动态）、huawei（华为动态）、vivo（vivo 动态）")
                })
                .mut_arg("video", |a| {
                    a.value_name("MOV")
                        .help("显式指定配对的 .mov 视频路径（仅单文件转换）")
                })
                .mut_arg("asset_id", |a| {
                    a.value_name("UUID")
                        .help("显式指定 UUID AssetIdentifier（仅单文件转为 live 时有效）")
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
        .mut_subcommand("extract", |sub| {
            sub.about("从 Motion Photo 或 Live Photo 中提取内置视频流（.mp4）")
                .override_usage("livmo extract [选项] <路径>...")
                .help_template(SUB_HELP_TEMPLATE_ZH)
                .disable_help_flag(true)
                .arg(help_arg())
                .mut_arg("inputs", |a| a.value_name("路径").help("输入 Motion Photo 或 Live Photo 文件/目录"))
                .mut_arg("output", |a| {
                    a.value_name("目录")
                        .help("输出目录（默认输出到各输入文件所在目录）")
                })
                .mut_arg("overwrite", |a| a.help("覆盖已存在的输出文件"))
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

pub fn msg_batch_summary(
    lang: Lang,
    label: &str,
    ok_count: usize,
    skip_count: usize,
    err_count: usize,
) -> String {
    if skip_count > 0 {
        match lang {
            Lang::En => format!("{label}: {ok_count} succeeded, {skip_count} skipped, {err_count} failed"),
            Lang::Zh => format!("{label}: 成功 {ok_count} 个，跳过 {skip_count} 个，失败 {err_count} 个"),
        }
    } else {
        match lang {
            Lang::En => format!("{label}: {ok_count} succeeded, {err_count} failed"),
            Lang::Zh => format!("{label}: 成功 {ok_count} 个，失败 {err_count} 个"),
        }
    }
}

pub fn msg_already_format(lang: Lang, fmt: &str) -> String {
    match lang {
        Lang::En => format!("already {fmt}"),
        Lang::Zh => format!("已是 {fmt} 格式"),
    }
}

pub fn msg_ffmpeg_not_found(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "ffmpeg was not found in PATH (required for --compat HEIC/LPCM transcoding)",
        Lang::Zh => "未在 PATH 中找到 ffmpeg（--compat 兼容模式转码 HEIC/LPCM 时需要）",
    }
}

pub fn msg_no_extractable(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No Motion Photos or Live Photos found to extract.",
        Lang::Zh => "未发现可提取视频的 Motion Photo 或 Live Photo。",
    }
}

pub fn format_core_error(lang: Lang, err: &livmo_core::LivmoError) -> String {
    let raw = err.to_string();
    if lang == Lang::Zh {
        if raw.contains("HEIC still images require HEIC->JPEG transcoding") {
            return "HEIC 静态图片需要转码为 JPEG；请传入 --compat (-c) 以启用兼容转码（需安装 ffmpeg）".to_string();
        }
        if raw.contains("no MediaTranscoder was provided") {
            return "已请求 --compat HEIC->JPEG 转码，但未提供转码器".to_string();
        }
    }
    raw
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
