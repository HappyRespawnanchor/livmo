use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use livmo_core::isobmff::{make_box, make_full_box};
use livmo_core::xmp::build_motion_photo_xmp;
use livmo_core::{MediaKind, MotionPhotoVersion, inspect_path};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("livmo_cli_test_{name}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_motion_photo() -> Vec<u8> {
    let mut ftyp_p = b"isom".to_vec();
    ftyp_p.extend_from_slice(&512u32.to_be_bytes());
    ftyp_p.extend_from_slice(b"isommp41");
    let ftyp = make_box(*b"ftyp", &ftyp_p);
    let sample = b"CLI_TEST_VIDEO_PAYLOAD_123456789";
    let mdat = make_box(*b"mdat", sample);
    let offset = (ftyp.len() + 8) as u32;

    let mut mvhd_p = vec![0u8; 100];
    mvhd_p[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_p[16..20].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_p[96..100].copy_from_slice(&2u32.to_be_bytes());
    let mvhd = make_box(*b"mvhd", &mvhd_p);

    let mut tkhd_p = vec![0u8; 80];
    tkhd_p[8..12].copy_from_slice(&1u32.to_be_bytes());
    tkhd_p[16..20].copy_from_slice(&1000u32.to_be_bytes());
    let tkhd = make_full_box(*b"tkhd", 0, 0x0F, &tkhd_p);

    let mut mdhd_p = vec![0u8; 20];
    mdhd_p[8..12].copy_from_slice(&1000u32.to_be_bytes());
    mdhd_p[12..16].copy_from_slice(&1000u32.to_be_bytes());
    let mdhd = make_full_box(*b"mdhd", 0, 0, &mdhd_p);

    let mut hdlr_p = vec![0u8; 21];
    hdlr_p[4..8].copy_from_slice(b"vide");
    let hdlr = make_full_box(*b"hdlr", 0, 0, &hdlr_p);

    let mut stsd_p = vec![0u8; 4];
    stsd_p[0..4].copy_from_slice(&1u32.to_be_bytes());
    stsd_p.extend_from_slice(&make_box(*b"avc1", &[0u8; 78]));
    let stsd = make_full_box(*b"stsd", 0, 0, &stsd_p);

    let stts = make_full_box(*b"stts", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 3, 0xE8]);
    let stsc = make_full_box(*b"stsc", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
    let mut stsz_p = Vec::new();
    stsz_p.extend_from_slice(&(sample.len() as u32).to_be_bytes());
    stsz_p.extend_from_slice(&1u32.to_be_bytes());
    let stsz = make_full_box(*b"stsz", 0, 0, &stsz_p);
    let mut stco_p = vec![0, 0, 0, 1];
    stco_p.extend_from_slice(&offset.to_be_bytes());
    let stco = make_full_box(*b"stco", 0, 0, &stco_p);

    let stbl = make_box(*b"stbl", &[stsd, stts, stsc, stsz, stco].concat());
    let vmhd = make_full_box(*b"vmhd", 0, 1, &[0u8; 8]);
    let minf = make_box(*b"minf", &[vmhd, stbl].concat());
    let mdia = make_box(*b"mdia", &[mdhd, hdlr, minf].concat());
    let trak = make_box(*b"trak", &[tkhd, mdia].concat());
    let moov = make_box(*b"moov", &[mvhd, trak].concat());
    let mp4 = [ftyp, mdat, moov].concat();

    let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, 0);
    let mut xmp_seg = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    xmp_seg.extend_from_slice(xmp.as_bytes());

    let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE1];
    jpg.extend_from_slice(&((xmp_seg.len() + 2) as u16).to_be_bytes());
    jpg.extend_from_slice(&xmp_seg);
    jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x11, 0xFF, 0xD9]);
    jpg.extend_from_slice(&mp4);
    jpg
}

#[test]
fn cli_end_to_end_inspect_to_live_to_motion_convert_and_flags() {
    let bin = env!("CARGO_BIN_EXE_livmo");
    let dir = temp_dir("e2e");
    let input_dir = dir.join("inputs");
    fs::create_dir_all(input_dir.join(".git")).unwrap();
    fs::write(input_dir.join(".git/HEAD"), b"ref: refs/heads/main\n").unwrap();
    fs::write(input_dir.join("note.txt"), b"plain text").unwrap();

    let input = input_dir.join("clip.jpg");
    fs::write(&input, sample_motion_photo()).unwrap();

    // 1. inspect directory --json (skips hidden .git directory)
    let out = Command::new(bin)
        .args(["inspect", input_dir.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"kind\": \"motion_photo\""));
    assert!(!stdout.contains(".git/HEAD"));

    // 2. to-live with explicit --asset-id
    let live_dir = dir.join("live");
    let custom_uuid = "12345678-1234-4234-8234-1234567890AB";
    let out = Command::new(bin)
        .args([
            "to-live",
            input.to_str().unwrap(),
            "-o",
            live_dir.to_str().unwrap(),
            "--asset-id",
            custom_uuid,
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let live_jpg = live_dir.join("clip.jpg");
    let live_mov = live_dir.join("clip.mov");
    assert_eq!(
        inspect_path(&live_jpg).unwrap().asset_id.as_deref(),
        Some(custom_uuid)
    );
    assert_eq!(
        inspect_path(&live_mov).unwrap().asset_id.as_deref(),
        Some(custom_uuid)
    );

    // 3. --overwrite guard rejects without --overwrite, succeeds with --overwrite
    let fail_no_overwrite = Command::new(bin)
        .args(["to-live", input.to_str().unwrap(), "-o", live_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!fail_no_overwrite.status.success());

    let ok_overwrite = Command::new(bin)
        .args([
            "to-live",
            input.to_str().unwrap(),
            "-o",
            live_dir.to_str().unwrap(),
            "--overwrite",
            "--asset-id",
            custom_uuid,
        ])
        .output()
        .unwrap();
    assert!(ok_overwrite.status.success());

    // 4. to-motion with --video across different filenames
    let renamed_mov = live_dir.join("different_name.mov");
    fs::rename(&live_mov, &renamed_mov).unwrap();

    let motion_dir = dir.join("motion");
    let out = Command::new(bin)
        .args([
            "to-motion",
            live_jpg.to_str().unwrap(),
            "--video",
            renamed_mov.to_str().unwrap(),
            "-o",
            motion_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        inspect_path(&motion_dir.join("clip.jpg")).unwrap().kind,
        MediaKind::MotionPhoto
    );

    // 5. convert on directory containing mismatched-stem UUID pair + plain note.txt
    fs::write(live_dir.join("ignored.txt"), b"ignore me").unwrap();
    let auto_dir = dir.join("auto");
    let out = Command::new(bin)
        .args(["convert", live_dir.to_str().unwrap(), "-o", auto_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        inspect_path(&auto_dir.join("clip.jpg")).unwrap().kind,
        MediaKind::MotionPhoto
    );

    // 6. Shorthand default convert without subcommand + `-y` overwrite + `-q` quiet
    let out_short = Command::new(bin)
        .args([live_dir.to_str().unwrap(), "-o", auto_dir.to_str().unwrap(), "-y", "-q"])
        .output()
        .unwrap();
    assert!(out_short.status.success(), "stderr: {}", String::from_utf8_lossy(&out_short.stderr));
    assert!(out_short.stdout.is_empty());
    assert_eq!(
        inspect_path(&auto_dir.join("clip.jpg")).unwrap().kind,
        MediaKind::MotionPhoto
    );

    // 7. --help localization: English under LC_ALL=C, Chinese under LC_ALL=zh_CN.UTF-8
    let help_en = Command::new(bin)
        .env("LC_ALL", "C")
        .env_remove("LIVMO_LANG")
        .arg("--help")
        .output()
        .unwrap();
    assert!(help_en.status.success());
    let help_en_txt = String::from_utf8_lossy(&help_en.stdout);
    assert!(help_en_txt.contains("Usage:"));
    assert!(help_en_txt.contains("Commands:"));
    assert!(help_en_txt.contains("-y, --overwrite"));
    assert!(help_en_txt.contains("-c, --compat"));
    assert!(help_en_txt.contains("Examples:"));

    let help_zh = Command::new(bin)
        .env("LC_ALL", "zh_CN.UTF-8")
        .env_remove("LIVMO_LANG")
        .arg("--help")
        .output()
        .unwrap();
    assert!(help_zh.status.success());
    let help_zh_txt = String::from_utf8_lossy(&help_zh.stdout);
    assert!(help_zh_txt.contains("用法:"));
    assert!(help_zh_txt.contains("子命令:"));
    assert!(help_zh_txt.contains("示例:"));
    assert!(help_zh_txt.contains("覆盖已存在的输出文件"));
    assert!(help_zh_txt.contains("兼容模式"));

    let sub_help_zh = Command::new(bin)
        .env("LC_ALL", "zh_CN.UTF-8")
        .env_remove("LIVMO_LANG")
        .args(["to-live", "--help"])
        .output()
        .unwrap();
    assert!(sub_help_zh.status.success());
    let sub_help_zh_txt = String::from_utf8_lossy(&sub_help_zh.stdout);
    assert!(sub_help_zh_txt.contains("用法:"));
    assert!(sub_help_zh_txt.contains("覆盖已存在的输出文件"));

    // 8. Liberal version invocations (-v, -V, --ver, --version, version, ver) while --help stays clean
    for arg in ["-v", "-V", "--ver", "--version", "version", "ver"] {
        let v_out = Command::new(bin).arg(arg).output().unwrap();
        assert!(v_out.status.success(), "failed for arg {arg}");
        let v_txt = String::from_utf8_lossy(&v_out.stdout);
        assert!(
            v_txt.trim() == format!("livmo {}", env!("CARGO_PKG_VERSION")),
            "unexpected output for {arg}: {v_txt}"
        );
    }
    assert!(!help_en_txt.contains("--ver,"));
    assert!(!help_en_txt.contains("[aliases:"));
    assert!(!help_zh_txt.contains("--ver,"));
    assert!(!help_zh_txt.contains("[aliases:"));
    assert!(!help_zh_txt.contains("-v,"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_three_format_conversion_and_unix_locale() {
    let bin = env!("CARGO_BIN_EXE_livmo");
    let dir = temp_dir("3fmt");
    let src_motion = dir.join("sample.jpg");
    fs::write(&src_motion, sample_motion_photo()).unwrap();

    // 1. Motion -> Huawei via shorthand `-t huawei`
    let huawei_dir = dir.join("huawei");
    let out = Command::new(bin)
        .args([
            src_motion.to_str().unwrap(),
            "-t",
            "huawei",
            "-o",
            huawei_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let huawei_jpg = huawei_dir.join("sample.jpg");
    let hw_info = inspect_path(&huawei_jpg).unwrap();
    assert_eq!(hw_info.kind, MediaKind::MotionPhoto);
    assert_eq!(hw_info.motion_version, Some(MotionPhotoVersion::HuaweiLive));

    // 2. Huawei -> Live via `convert --to live`
    let live_dir = dir.join("live");
    let out = Command::new(bin)
        .args([
            "convert",
            huawei_jpg.to_str().unwrap(),
            "--to",
            "live",
            "-o",
            live_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let live_jpg = live_dir.join("sample.jpg");
    let live_mov = live_dir.join("sample.mov");
    assert_eq!(inspect_path(&live_jpg).unwrap().kind, MediaKind::LivePhotoImage);
    assert_eq!(inspect_path(&live_mov).unwrap().kind, MediaKind::LivePhotoVideo);

    // 3. Huawei -> Motion via `-t motion`
    let motion_dir = dir.join("motion");
    let out = Command::new(bin)
        .args([
            huawei_jpg.to_str().unwrap(),
            "-t",
            "motion",
            "-o",
            motion_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let motion_info = inspect_path(&motion_dir.join("sample.jpg")).unwrap();
    assert_eq!(motion_info.kind, MediaKind::MotionPhoto);
    assert_ne!(motion_info.motion_version, Some(MotionPhotoVersion::HuaweiLive));

    // 4. Live -> Huawei via shorthand `--video ... -t huawei`
    let live_to_hw_dir = dir.join("live_to_hw");
    let out = Command::new(bin)
        .args([
            live_jpg.to_str().unwrap(),
            "--video",
            live_mov.to_str().unwrap(),
            "-t",
            "huawei",
            "-o",
            live_to_hw_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        inspect_path(&live_to_hw_dir.join("sample.jpg")).unwrap().motion_version,
        Some(MotionPhotoVersion::HuaweiLive)
    );

    // 5. Mixed directory containing Huawei + Live pair -> `-t huawei` skips Huawei & converts Live cleanly
    let mixed_dir = dir.join("mixed");
    fs::create_dir_all(&mixed_dir).unwrap();
    fs::copy(&huawei_jpg, mixed_dir.join("already_hw.jpg")).unwrap();
    fs::copy(&live_jpg, mixed_dir.join("apple_item.jpg")).unwrap();
    fs::copy(&live_mov, mixed_dir.join("apple_item.mov")).unwrap();
    let mixed_out = dir.join("mixed_out");
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            mixed_dir.to_str().unwrap(),
            "-t",
            "huawei",
            "-o",
            mixed_out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("1 succeeded, 1 skipped, 0 failed"), "stdout: {stdout}");
    assert_eq!(
        inspect_path(&mixed_out.join("apple_item.jpg")).unwrap().motion_version,
        Some(MotionPhotoVersion::HuaweiLive)
    );

    // 5b. Live pair -> `-t vivo` -> `VivoLive`
    let vivo_dir = dir.join("to_vivo");
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            live_jpg.to_str().unwrap(),
            "--video",
            live_mov.to_str().unwrap(),
            "-t",
            "vivo",
            "-o",
            vivo_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        inspect_path(&vivo_dir.join("sample.jpg")).unwrap().motion_version,
        Some(MotionPhotoVersion::VivoLive)
    );

    // 6. Strict Unix locale precedence (POSIX/GNU): LC_ALL=C overrides LANGUAGE; LC_MESSAGES works; non-standard LIVMO_LANG is ignored
    #[cfg(unix)]
    {
        let c_overrides = Command::new(bin)
            .env("LC_ALL", "C")
            .env("LANGUAGE", "zh_CN")
            .env("LANG", "zh_CN.UTF-8")
            .env("LIVMO_LANG", "zh")
            .arg("--help")
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&c_overrides.stdout).contains("Usage:"));

        let lc_messages_zh = Command::new(bin)
            .env_remove("LC_ALL")
            .env_remove("LANGUAGE")
            .env("LC_MESSAGES", "zh_CN.UTF-8")
            .env("LANG", "C")
            .arg("--help")
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&lc_messages_zh.stdout).contains("用法:"));

        let lang_c_disables_language = Command::new(bin)
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env("LANGUAGE", "zh_CN")
            .env("LANG", "C")
            .arg("--help")
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&lang_c_disables_language.stdout).contains("Usage:"));
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_extract_subdir_preservation_cross_pairing_and_non_image_skip() {
    let bin = env!("CARGO_BIN_EXE_livmo");
    let dir = temp_dir("fixes");

    // 1. Nested subdirectories with identical filenames + non-image files
    let photos_dir = dir.join("photos");
    let sub_a = photos_dir.join("A");
    let sub_b = photos_dir.join("B");
    fs::create_dir_all(&sub_a).unwrap();
    fs::create_dir_all(&sub_b).unwrap();

    let motion_bytes = sample_motion_photo();
    let img_a = sub_a.join("IMG_001.jpg");
    let img_b = sub_b.join("IMG_001.jpg");
    fs::write(&img_a, &motion_bytes).unwrap();
    fs::write(&img_b, &motion_bytes).unwrap();
    // Non-image files should be ignored by directory scan
    fs::write(photos_dir.join("notes.txt"), b"ignore me").unwrap();
    fs::write(sub_a.join("archive.zip"), b"PK\x03\x04dummy").unwrap();

    // Extract to -o preserving relative subdirs A/ and B/
    let extract_out = dir.join("extracted");
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            "extract",
            photos_dir.to_str().unwrap(),
            "-o",
            extract_out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let mp4_a = extract_out.join("A").join("IMG_001.mp4");
    let mp4_b = extract_out.join("B").join("IMG_001.mp4");
    assert!(mp4_a.is_file(), "expected {}", mp4_a.display());
    assert!(mp4_b.is_file(), "expected {}", mp4_b.display());

    // Convert to Live Photo preserving relative subdirs A/ and B/
    let live_out = dir.join("live_out");
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            photos_dir.to_str().unwrap(),
            "-t",
            "live",
            "-o",
            live_out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let live_a_jpg = live_out.join("A").join("IMG_001.jpg");
    let live_a_mov = live_out.join("A").join("IMG_001.mov");
    let live_b_jpg = live_out.join("B").join("IMG_001.jpg");
    let live_b_mov = live_out.join("B").join("IMG_001.mov");
    assert_eq!(inspect_path(&live_a_jpg).unwrap().kind, MediaKind::LivePhotoImage);
    assert_eq!(inspect_path(&live_b_jpg).unwrap().kind, MediaKind::LivePhotoImage);
    assert!(live_a_mov.is_file() && live_b_mov.is_file());

    // 2. Cross-input pairing across separate directories and different stems
    let pair_out = dir.join("cross_pair");
    let renamed_mov = dir.join("sidecar_other_name.mov");
    fs::copy(&live_a_mov, &renamed_mov).unwrap();
    // Create a clean still JPEG without asset id by stripping/using a standalone JPEG?
    // Even with LivePhotoImage + different stem .mov, cross-input pairing matches single image + single explicit .mov.
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            live_a_jpg.to_str().unwrap(),
            renamed_mov.to_str().unwrap(),
            "-t",
            "motion",
            "-o",
            pair_out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        inspect_path(&pair_out.join("IMG_001.jpg")).unwrap().kind,
        MediaKind::MotionPhoto
    );

    // 2b. Manual pairing of image + .mp4 into Apple Live Photo via `--video` and positional cross-input
    let pair_live_flag = dir.join("pair_live_flag");
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            live_a_jpg.to_str().unwrap(),
            "--video",
            mp4_a.to_str().unwrap(),
            "-t",
            "live",
            "-o",
            pair_live_flag.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let out_jpg_rep = inspect_path(&pair_live_flag.join("IMG_001.jpg")).unwrap();
    let out_mov_rep = inspect_path(&pair_live_flag.join("IMG_001.mov")).unwrap();
    assert_eq!(out_jpg_rep.kind, MediaKind::LivePhotoImage);
    assert_eq!(out_mov_rep.kind, MediaKind::LivePhotoVideo);
    assert!(out_jpg_rep.asset_id.is_some() && out_jpg_rep.asset_id == out_mov_rep.asset_id);

    let pair_live_pos = dir.join("pair_live_pos");
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            live_a_jpg.to_str().unwrap(),
            mp4_a.to_str().unwrap(),
            "-t",
            "live",
            "-o",
            pair_live_pos.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        inspect_path(&pair_live_pos.join("IMG_001.jpg")).unwrap().kind,
        MediaKind::LivePhotoImage
    );
    assert_eq!(
        inspect_path(&pair_live_pos.join("IMG_001.mov")).unwrap().kind,
        MediaKind::LivePhotoVideo
    );

    // 3. Corrupted candidate .jpg in directory surfaces error instead of silent drop
    let bad_dir = dir.join("bad_dir");
    fs::create_dir_all(&bad_dir).unwrap();
    fs::write(bad_dir.join("broken.jpg"), b"\xff\xd8\xff\xe1\x00\x50").unwrap();
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([bad_dir.to_str().unwrap(), "-t", "live"])
        .output()
        .unwrap();
    assert!(!out.status.success(), "expected failure for broken.jpg");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("broken.jpg"), "stderr: {stderr}");

    // 4. Default output without -o writes to livmo_out/ without colliding with input;
    //    explicit -o <same_dir> -y refuses to overwrite source file in-place.
    let single_dir = dir.join("single_default");
    fs::create_dir_all(&single_dir).unwrap();
    let src_motion = single_dir.join("PXL_001.jpg");
    fs::write(&src_motion, &motion_bytes).unwrap();

    let out_default = Command::new(bin)
        .env("LC_ALL", "C")
        .args([src_motion.to_str().unwrap(), "-t", "live"])
        .output()
        .unwrap();
    assert!(
        out_default.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_default.stderr)
    );
    let default_live_jpg = single_dir.join("livmo_out").join("PXL_001.jpg");
    let default_live_mov = single_dir.join("livmo_out").join("PXL_001.mov");
    assert_eq!(
        inspect_path(&default_live_jpg).unwrap().kind,
        MediaKind::LivePhotoImage
    );
    assert_eq!(
        inspect_path(&default_live_mov).unwrap().kind,
        MediaKind::LivePhotoVideo
    );
    // Original Motion Photo remains intact
    assert_eq!(inspect_path(&src_motion).unwrap().kind, MediaKind::MotionPhoto);

    let out_clobber_guard = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            src_motion.to_str().unwrap(),
            "-t",
            "live",
            "-o",
            single_dir.to_str().unwrap(),
            "-y",
        ])
        .output()
        .unwrap();
    assert!(!out_clobber_guard.status.success());
    assert_eq!(inspect_path(&src_motion).unwrap().kind, MediaKind::MotionPhoto);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_reports_nonexistent_path_when_mixed_with_valid_input() {
    let bin = env!("CARGO_BIN_EXE_livmo");
    let dir = temp_dir("missing_mixed");
    let valid = dir.join("valid.jpg");
    let missing = dir.join("does_not_exist.jpg");
    let out_dir = dir.join("out");
    fs::write(&valid, sample_motion_photo()).unwrap();

    // Convert with one valid input and one nonexistent input:
    // valid file still converts, but CLI reports error and exits non-zero.
    let out = Command::new(bin)
        .env("LC_ALL", "C")
        .args([
            valid.to_str().unwrap(),
            missing.to_str().unwrap(),
            "-t",
            "live",
            "-o",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!out.status.success(), "expected non-zero exit when a path is missing");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("does_not_exist.jpg"),
        "expected missing path in stderr, got: {stderr}"
    );
    assert!(out_dir.join("valid.jpg").exists());
    assert!(out_dir.join("valid.mov").exists());

    // Inspect with mixed valid + missing path also reports error and exits non-zero.
    let inspect_out = Command::new(bin)
        .env("LC_ALL", "C")
        .args(["inspect", valid.to_str().unwrap(), missing.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!inspect_out.status.success());
    assert!(String::from_utf8_lossy(&inspect_out.stderr).contains("does_not_exist.jpg"));

    let _ = fs::remove_dir_all(&dir);
}
