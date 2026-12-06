use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use livmo_core::exif::{read_apple_content_identifier, write_apple_content_identifier};
use livmo_core::isobmff::{iter_boxes, make_box, make_full_box};
use livmo_core::jpeg::parse_jpeg;
use livmo_core::mov::{inspect_mov, mov_to_motion_mp4, mp4_to_live_mov};
use livmo_core::xmp::{build_motion_photo_xmp, parse_motion_photo_xmp};
use livmo_core::{
    ConvertMode, ConvertOptions, ImageFormat, LivmoError, MediaKind, MediaTranscoder,
    MotionPhotoVersion, find_live_photo_video_pair, inspect_path, live_to_motion,
    live_to_motion_with_transcoder, motion_to_live,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("livmo_test_{name}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Build a minimal valid JPEG with optional APP1 EXIF & APP1 XMP segments and compressed scan + EOI.
fn build_minimal_jpeg(exif: Option<&[u8]>, xmp: Option<&str>) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    let jfif = b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00";
    out.extend_from_slice(&[0xFF, 0xE0]);
    out.extend_from_slice(&((jfif.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(jfif);

    if let Some(ex) = exif {
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((ex.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(ex);
    }
    if let Some(x) = xmp {
        let mut payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        payload.extend_from_slice(x.as_bytes());
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(&payload);
    }

    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00]);
    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
    out.extend_from_slice(&[0xAB, 0xFF, 0x00, 0xCD, 0xFF, 0xD9]);
    out
}

fn make_av_trak(track_id: u32, handler: &[u8; 4], sample_offset: u64, sample_len: u32, use_co64: bool) -> Vec<u8> {
    let mut tkhd_payload = vec![0u8; 80];
    tkhd_payload[8..12].copy_from_slice(&track_id.to_be_bytes());
    tkhd_payload[16..20].copy_from_slice(&3000u32.to_be_bytes());
    let tkhd = make_full_box(*b"tkhd", 0, 0x0F, &tkhd_payload);

    let mut mdhd_payload = vec![0u8; 20];
    mdhd_payload[8..12].copy_from_slice(&1000u32.to_be_bytes());
    mdhd_payload[12..16].copy_from_slice(&3000u32.to_be_bytes());
    let mdhd = make_full_box(*b"mdhd", 0, 0, &mdhd_payload);

    let mut hdlr_payload = vec![0u8; 21];
    hdlr_payload[4..8].copy_from_slice(handler);
    let hdlr = make_full_box(*b"hdlr", 0, 0, &hdlr_payload);

    let entry_tag = if handler == b"vide" { *b"avc1" } else if handler == b"soun" { *b"mp4a" } else { *b"mett" };
    let entry_box = make_box(entry_tag, &[0u8; 32]);
    let mut stsd_payload = vec![0u8; 4];
    stsd_payload[0..4].copy_from_slice(&1u32.to_be_bytes());
    stsd_payload.extend_from_slice(&entry_box);
    let stsd = make_full_box(*b"stsd", 0, 0, &stsd_payload);

    let mut stts_p = Vec::new();
    stts_p.extend_from_slice(&1u32.to_be_bytes());
    stts_p.extend_from_slice(&1u32.to_be_bytes());
    stts_p.extend_from_slice(&3000u32.to_be_bytes());
    let stts = make_full_box(*b"stts", 0, 0, &stts_p);

    let mut stsc_p = Vec::new();
    stsc_p.extend_from_slice(&1u32.to_be_bytes());
    stsc_p.extend_from_slice(&1u32.to_be_bytes());
    stsc_p.extend_from_slice(&1u32.to_be_bytes());
    stsc_p.extend_from_slice(&1u32.to_be_bytes());
    let stsc = make_full_box(*b"stsc", 0, 0, &stsc_p);

    let mut stsz_p = Vec::new();
    stsz_p.extend_from_slice(&sample_len.to_be_bytes());
    stsz_p.extend_from_slice(&1u32.to_be_bytes());
    let stsz = make_full_box(*b"stsz", 0, 0, &stsz_p);

    let chunk_box = if use_co64 {
        let mut p = vec![0, 0, 0, 1];
        p.extend_from_slice(&sample_offset.to_be_bytes());
        make_full_box(*b"co64", 0, 0, &p)
    } else {
        let mut p = vec![0, 0, 0, 1];
        p.extend_from_slice(&(sample_offset as u32).to_be_bytes());
        make_full_box(*b"stco", 0, 0, &p)
    };

    let stbl = make_box(*b"stbl", &[stsd, stts, stsc, stsz, chunk_box].concat());
    let minf_hdr = if handler == b"vide" {
        make_full_box(*b"vmhd", 0, 1, &[0u8; 8])
    } else if handler == b"soun" {
        make_full_box(*b"smhd", 0, 0, &[0u8; 4])
    } else {
        make_full_box(*b"nmhd", 0, 0, &[])
    };
    let minf = make_box(*b"minf", &[minf_hdr, stbl].concat());
    let mdia = make_box(*b"mdia", &[mdhd, hdlr, minf].concat());
    make_box(*b"trak", &[tkhd, mdia].concat())
}

/// Build a minimal valid MP4 (`ftyp` + `mdat` + `moov`) with 1 `vide` track whose `stco` points accurately into `mdat`.
fn build_minimal_mp4() -> Vec<u8> {
    let mut ftyp_payload = Vec::new();
    ftyp_payload.extend_from_slice(b"isom");
    ftyp_payload.extend_from_slice(&512u32.to_be_bytes());
    ftyp_payload.extend_from_slice(b"isom");
    ftyp_payload.extend_from_slice(b"mp41");
    let ftyp = make_box(*b"ftyp", &ftyp_payload);

    let sample_data = b"FAKE_H264_FRAME_BYTES_0123456789";
    let mdat = make_box(*b"mdat", sample_data);
    let sample_offset = (ftyp.len() + 8) as u64;

    let mut mvhd_payload = vec![0u8; 100];
    mvhd_payload[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_payload[16..20].copy_from_slice(&3000u32.to_be_bytes());
    mvhd_payload[96..100].copy_from_slice(&2u32.to_be_bytes());
    let mvhd = make_box(*b"mvhd", &mvhd_payload);

    let trak = make_av_trak(1, b"vide", sample_offset, sample_data.len() as u32, false);
    let moov = make_box(*b"moov", &[mvhd, trak].concat());

    [ftyp, mdat, moov].concat()
}

fn build_sample_exif_with_make_model() -> Vec<u8> {
    let make = b"Google\0";
    let model = b"Pixel 9\0";
    let dto = b"2026:11:29 01:00:00\0";

    let ifd0_off = 8usize;
    let exif_ifd_off = ifd0_off + 2 + 3 * 12 + 4;
    let data_start = exif_ifd_off + 2 + 12 + 4;

    let make_off = data_start as u32;
    let model_off = (data_start + make.len() + 1) as u32;
    let dto_off = model_off + model.len() as u32;

    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"MM");
    tiff.extend_from_slice(&42u16.to_be_bytes());
    tiff.extend_from_slice(&(ifd0_off as u32).to_be_bytes());

    tiff.extend_from_slice(&3u16.to_be_bytes());
    tiff.extend_from_slice(&0x010Fu16.to_be_bytes());
    tiff.extend_from_slice(&2u16.to_be_bytes());
    tiff.extend_from_slice(&(make.len() as u32).to_be_bytes());
    tiff.extend_from_slice(&make_off.to_be_bytes());
    tiff.extend_from_slice(&0x0110u16.to_be_bytes());
    tiff.extend_from_slice(&2u16.to_be_bytes());
    tiff.extend_from_slice(&(model.len() as u32).to_be_bytes());
    tiff.extend_from_slice(&model_off.to_be_bytes());
    tiff.extend_from_slice(&0x8769u16.to_be_bytes());
    tiff.extend_from_slice(&4u16.to_be_bytes());
    tiff.extend_from_slice(&1u32.to_be_bytes());
    tiff.extend_from_slice(&(exif_ifd_off as u32).to_be_bytes());
    tiff.extend_from_slice(&0u32.to_be_bytes());

    tiff.extend_from_slice(&1u16.to_be_bytes());
    tiff.extend_from_slice(&0x9003u16.to_be_bytes());
    tiff.extend_from_slice(&2u16.to_be_bytes());
    tiff.extend_from_slice(&(dto.len() as u32).to_be_bytes());
    tiff.extend_from_slice(&dto_off.to_be_bytes());
    tiff.extend_from_slice(&0u32.to_be_bytes());

    tiff.extend_from_slice(make);
    tiff.push(0);
    tiff.extend_from_slice(model);
    tiff.extend_from_slice(dto);

    let mut exif = b"Exif\0\0".to_vec();
    exif.extend_from_slice(&tiff);
    exif
}

fn read_first_video_chunk_offset(mov_bytes: &[u8]) -> u64 {
    let top = iter_boxes(mov_bytes).unwrap();
    let moov = top.iter().find(|b| &b.box_type == b"moov").unwrap();
    let mp = moov.payload(mov_bytes);
    let traks = iter_boxes(mp).unwrap();
    let vide_trak = traks.iter().find(|b| &b.box_type == b"trak").unwrap();
    let tp = vide_trak.payload(mp);
    let mdia = iter_boxes(tp).unwrap().into_iter().find(|b| &b.box_type == b"mdia").unwrap();
    let mdp = mdia.payload(tp);
    let minf = iter_boxes(mdp).unwrap().into_iter().find(|b| &b.box_type == b"minf").unwrap();
    let minfp = minf.payload(mdp);
    let stbl = iter_boxes(minfp).unwrap().into_iter().find(|b| &b.box_type == b"stbl").unwrap();
    let stblp = stbl.payload(minfp);
    let children = iter_boxes(stblp).unwrap();
    if let Some(stco) = children.iter().find(|b| &b.box_type == b"stco") {
        let p = stco.payload(stblp);
        u32::from_be_bytes(p[8..12].try_into().unwrap()) as u64
    } else {
        let co64 = children.iter().find(|b| &b.box_type == b"co64").unwrap();
        let p = co64.payload(stblp);
        u64::from_be_bytes(p[8..16].try_into().unwrap())
    }
}

fn collect_track_handlers(mp4_or_mov: &[u8]) -> Vec<[u8; 4]> {
    let top = iter_boxes(mp4_or_mov).unwrap();
    let moov = top.iter().find(|b| &b.box_type == b"moov").unwrap();
    let mp = moov.payload(mp4_or_mov);
    let mut handlers = Vec::new();
    for trak in iter_boxes(mp).unwrap().into_iter().filter(|b| &b.box_type == b"trak") {
        let tp = trak.payload(mp);
        let mdia = iter_boxes(tp).unwrap().into_iter().find(|b| &b.box_type == b"mdia").unwrap();
        let mdp = mdia.payload(tp);
        let hdlr = iter_boxes(mdp).unwrap().into_iter().find(|b| &b.box_type == b"hdlr").unwrap();
        let hp = hdlr.payload(mdp);
        handlers.push(hp[8..12].try_into().unwrap());
    }
    handlers
}

#[test]
fn motion_photo_v1_full_roundtrip_and_exif_and_pts_preservation() {
    let dir = temp_dir("roundtrip");
    let mp4 = build_minimal_mp4();
    let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, 750_000);
    let exif = build_sample_exif_with_make_model();
    let mut motion_jpg = build_minimal_jpeg(Some(&exif), Some(&xmp));
    motion_jpg.extend_from_slice(&mp4);

    let input_path = dir.join("PXL_001.jpg");
    fs::write(&input_path, &motion_jpg).unwrap();

    let r1 = inspect_path(&input_path).unwrap();
    assert_eq!(r1.kind, MediaKind::MotionPhoto);
    assert_eq!(r1.image_format, Some(ImageFormat::Jpeg));
    assert_eq!(r1.motion_version, Some(MotionPhotoVersion::V1));
    assert_eq!(r1.video_length, Some(mp4.len() as u64));
    assert_eq!(r1.presentation_timestamp_us, Some(750_000));

    let live_dir = dir.join("live");
    let live_out = motion_to_live(&input_path, &live_dir, &ConvertOptions::default()).unwrap();
    let r_jpg = inspect_path(&live_out.image_path).unwrap();
    assert_eq!(r_jpg.kind, MediaKind::LivePhotoImage);
    assert_eq!(r_jpg.asset_id.as_deref(), Some(live_out.asset_id.as_str()));

    let live_jpg_bytes = fs::read(&live_out.image_path).unwrap();
    let parsed_live_jpg = parse_jpeg(&live_jpg_bytes).unwrap();
    assert!(parsed_live_jpg.trailing_data.is_empty());
    assert!(parsed_live_jpg.find_xmp().is_none());
    let exif_out = parsed_live_jpg.find_exif().unwrap();
    assert_eq!(
        read_apple_content_identifier(exif_out).as_deref(),
        Some(live_out.asset_id.as_str())
    );
    assert!(exif_out.windows(b"Google\0".len()).any(|w| w == b"Google\0"));
    assert!(exif_out.windows(b"Pixel 9\0".len()).any(|w| w == b"Pixel 9\0"));

    let r_mov = inspect_path(&live_out.video_path).unwrap();
    assert_eq!(r_mov.kind, MediaKind::LivePhotoVideo);
    assert_eq!(r_mov.asset_id.as_deref(), Some(live_out.asset_id.as_str()));
    assert!(r_mov.has_still_image_time);

    let mov_bytes = fs::read(&live_out.video_path).unwrap();
    let mov_meta = inspect_mov(&mov_bytes).unwrap();
    assert!(mov_meta.is_quicktime);
    assert!(mov_meta.has_still_image_time);
    assert_eq!(mov_meta.still_image_time_us, Some(750_000));
    let stco_off = read_first_video_chunk_offset(&mov_bytes) as usize;
    assert_eq!(
        &mov_bytes[stco_off..stco_off + 32],
        b"FAKE_H264_FRAME_BYTES_0123456789"
    );

    let motion_dir = dir.join("motion");
    let motion_out = live_to_motion(
        &live_out.image_path,
        None,
        &motion_dir,
        &ConvertOptions::default(),
    )
    .unwrap();
    assert_eq!(motion_out.presentation_timestamp_us, 750_000);
    let r_back = inspect_path(&motion_out.output_path).unwrap();
    assert_eq!(r_back.kind, MediaKind::MotionPhoto);
    assert_eq!(r_back.motion_version, Some(MotionPhotoVersion::V1));
    assert_eq!(r_back.presentation_timestamp_us, Some(750_000));
    assert_eq!(r_back.video_length, Some(motion_out.video_size));

    let back_bytes = fs::read(&motion_out.output_path).unwrap();
    let parsed_back = parse_jpeg(&back_bytes).unwrap();
    let xmp_back = parse_motion_photo_xmp(parsed_back.find_xmp().unwrap()).unwrap();
    assert_eq!(xmp_back.video_length, parsed_back.trailing_data.len() as u64);
    assert_eq!(xmp_back.presentation_timestamp_us, 750_000);

    let back_stco = read_first_video_chunk_offset(&parsed_back.trailing_data) as usize;
    assert_eq!(
        &parsed_back.trailing_data[back_stco..back_stco + 32],
        b"FAKE_H264_FRAME_BYTES_0123456789"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn little_endian_exif_existing_makernote_gps_ifd1_and_corrupt_vendor_tag() {
    // Build a Little-Endian (`II`) TIFF containing:
    // - IFD0: Make (0x010F), ExifIFD (0x8769), GPSIFD (0x8825), corrupt out-of-bounds tag (0x9999)
    // - IFD1: Thumbnail bytes (`0x0201` / `0x0202`)
    // - ExifIFD: existing Apple iOS MakerNote (`II`) with tag 0x0001 = 42u32
    let make = b"Apple\0"; // 6 bytes
    let thumb = vec![0xFF, 0xD8, 0x11, 0x22, 0xFF, 0xD9];

    let mut mn = Vec::new();
    mn.extend_from_slice(b"Apple iOS\0");
    mn.extend_from_slice(&[0x00, 0x01]);
    mn.extend_from_slice(b"II");
    mn.extend_from_slice(&1u16.to_le_bytes());
    mn.extend_from_slice(&0x0001u16.to_le_bytes());
    mn.extend_from_slice(&4u16.to_le_bytes()); // LONG
    mn.extend_from_slice(&1u32.to_le_bytes());
    mn.extend_from_slice(&42u32.to_le_bytes());
    mn.extend_from_slice(&0u32.to_le_bytes());

    let ifd0_off = 8usize;
    let ifd0_sz = 2 + 4 * 12 + 4; // 54
    let exif_off = ifd0_off + ifd0_sz; // 62
    let exif_sz = 2 + 12 + 4; // 18
    let gps_off = exif_off + exif_sz; // 80
    let gps_sz = 2 + 12 + 4; // 18
    let ifd1_off = gps_off + gps_sz; // 98
    let ifd1_sz = 2 + 2 * 12 + 4; // 30
    let data_start = ifd1_off + ifd1_sz; // 128

    let make_off = data_start as u32;
    let mn_off = (data_start + make.len()) as u32;
    let thumb_off = mn_off + mn.len() as u32;

    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&(ifd0_off as u32).to_le_bytes());

    // IFD0 (4 entries)
    tiff.extend_from_slice(&4u16.to_le_bytes());
    // 0x010F Make
    tiff.extend_from_slice(&0x010Fu16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&(make.len() as u32).to_le_bytes());
    tiff.extend_from_slice(&make_off.to_le_bytes());
    // 0x8769 ExifIFD
    tiff.extend_from_slice(&0x8769u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&(exif_off as u32).to_le_bytes());
    // 0x8825 GPSIFD
    tiff.extend_from_slice(&0x8825u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&(gps_off as u32).to_le_bytes());
    // 0x9999 Corrupt out-of-bounds vendor tag (should be skipped gracefully)
    tiff.extend_from_slice(&0x9999u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&500u32.to_le_bytes());
    tiff.extend_from_slice(&99999u32.to_le_bytes());
    tiff.extend_from_slice(&(ifd1_off as u32).to_le_bytes());

    // ExifIFD
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x927Cu16.to_le_bytes());
    tiff.extend_from_slice(&7u16.to_le_bytes());
    tiff.extend_from_slice(&(mn.len() as u32).to_le_bytes());
    tiff.extend_from_slice(&mn_off.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());

    // GPSIFD (GPSVersionID 0x0000 = 2.3.0.0)
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x0000u16.to_le_bytes());
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&4u32.to_le_bytes());
    tiff.extend_from_slice(&[2, 3, 0, 0]);
    tiff.extend_from_slice(&0u32.to_le_bytes());

    // IFD1 (thumbnail pointer + len)
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&0x0201u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&thumb_off.to_le_bytes());
    tiff.extend_from_slice(&0x0202u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&(thumb.len() as u32).to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());

    tiff.extend_from_slice(make);
    tiff.extend_from_slice(&mn);
    tiff.extend_from_slice(&thumb);

    let mut exif = b"Exif\0\0".to_vec();
    exif.extend_from_slice(&tiff);

    let uuid = "AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE";
    let updated = write_apple_content_identifier(Some(&exif), uuid).unwrap();
    assert_eq!(read_apple_content_identifier(&updated).as_deref(), Some(uuid));
    assert!(updated.windows(make.len()).any(|w| w == make));
    assert!(updated.windows(thumb.len()).any(|w| w == thumb.as_slice()));
    // Existing MakerNote tag 0x0001 value 42u32 (LE) should still be present.
    assert!(updated.windows(4).any(|w| w == 42u32.to_le_bytes()));
}

#[test]
fn legacy_micro_video_attribute_and_element_styles() {
    let dir = temp_dir("microvideo");
    let mp4 = build_minimal_mp4();

    // Child-element XML style
    let elem_xmp = format!(
        r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:GCamera="http://ns.google.com/photos/1.0/camera/">
   <GCamera:MicroVideo>1</GCamera:MicroVideo>
   <GCamera:MicroVideoOffset>{}</GCamera:MicroVideoOffset>
   <GCamera:MicroVideoPresentationTimestampUs>500000</GCamera:MicroVideoPresentationTimestampUs>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#,
        mp4.len()
    );
    let mut jpg = build_minimal_jpeg(None, Some(&elem_xmp));
    jpg.extend_from_slice(&mp4);

    let input_path = dir.join("MVIMG_001.jpg");
    fs::write(&input_path, &jpg).unwrap();

    let r = inspect_path(&input_path).unwrap();
    assert_eq!(r.kind, MediaKind::MotionPhoto);
    assert_eq!(r.motion_version, Some(MotionPhotoVersion::LegacyMicroVideo));
    assert_eq!(r.presentation_timestamp_us, Some(500_000));

    let out_dir = dir.join("out");
    let live = motion_to_live(&input_path, &out_dir, &ConvertOptions::default()).unwrap();
    assert_eq!(inspect_path(&live.image_path).unwrap().kind, MediaKind::LivePhotoImage);
    assert_eq!(inspect_path(&live.video_path).unwrap().kind, MediaKind::LivePhotoVideo);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn samsung_sef_trailer_and_versionless_motion_photo_data_and_raw_fallback() {
    let dir = temp_dir("samsung_variants");
    let mp4 = build_minimal_mp4();

    // 1. Samsung SEFH trailer after moov inside XMP Item:Length
    let mut mp4_sef = mp4.clone();
    mp4_sef.extend_from_slice(b"SEFHk\x00\x00\x00\x05\x00\x00\x00\x00\x00\x01\nMotionPhoto_DataSEFT");
    let xmp = build_motion_photo_xmp("image/jpeg", mp4_sef.len() as u64, 1_500_000);
    let mut jpg_sef = build_minimal_jpeg(None, Some(&xmp));
    jpg_sef.extend_from_slice(&mp4_sef);
    let sef_path = dir.join("Galaxy_SEF.jpg");
    fs::write(&sef_path, &jpg_sef).unwrap();

    let live1 = motion_to_live(&sef_path, &dir.join("out1"), &ConvertOptions::default()).unwrap();
    let mov1 = fs::read(&live1.video_path).unwrap();
    let off1 = read_first_video_chunk_offset(&mov1) as usize;
    assert_eq!(&mov1[off1..off1 + 32], b"FAKE_H264_FRAME_BYTES_0123456789");

    // 2. Samsung versionless `MotionPhoto_Data` with NO XMP at all
    let mut jpg_verless = build_minimal_jpeg(None, None);
    jpg_verless.extend_from_slice(b"\x00\x00\x00\x10MotionPhoto_Data");
    jpg_verless.extend_from_slice(&mp4);
    let verless_path = dir.join("Galaxy_Versionless.jpg");
    fs::write(&verless_path, &jpg_verless).unwrap();

    let r2 = inspect_path(&verless_path).unwrap();
    assert_eq!(r2.kind, MediaKind::MotionPhoto);
    assert_eq!(r2.motion_version, Some(MotionPhotoVersion::SamsungMotionPhotoData));
    let live2 = motion_to_live(&verless_path, &dir.join("out2"), &ConvertOptions::default()).unwrap();
    assert_eq!(inspect_path(&live2.video_path).unwrap().kind, MediaKind::LivePhotoVideo);

    // 3. Stripped-XMP raw trailing MP4 fallback
    let mut jpg_raw = build_minimal_jpeg(None, None);
    jpg_raw.extend_from_slice(&mp4);
    let raw_path = dir.join("Stripped_XMP.jpg");
    fs::write(&raw_path, &jpg_raw).unwrap();

    let r3 = inspect_path(&raw_path).unwrap();
    assert_eq!(r3.kind, MediaKind::MotionPhoto);
    assert_eq!(r3.motion_version, Some(MotionPhotoVersion::TrailingMp4Fallback));
    let live3 = motion_to_live(&raw_path, &dir.join("out3"), &ConvertOptions::default()).unwrap();
    assert_eq!(inspect_path(&live3.video_path).unwrap().kind, MediaKind::LivePhotoVideo);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fast_start_mp4_mvhd_v1_co64_and_multitrack_filtering() {
    // Build fast-start MP4 (`ftyp` -> `moov` -> `mdat`) with mvhd v1, co64, vide + soun + Android mett tracks.
    let mut ftyp_payload = b"isom".to_vec();
    ftyp_payload.extend_from_slice(&512u32.to_be_bytes());
    ftyp_payload.extend_from_slice(b"isommp41");
    let ftyp = make_box(*b"ftyp", &ftyp_payload);

    let mut mvhd_v1 = vec![0u8; 112];
    mvhd_v1[0] = 1; // version 1
    mvhd_v1[20..24].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_v1[24..32].copy_from_slice(&2000u64.to_be_bytes());
    mvhd_v1[108..112].copy_from_slice(&4u32.to_be_bytes());
    let mvhd = make_box(*b"mvhd", &mvhd_v1);

    let vide_sample = b"VIDEO_FRAME_CO64_FAST_START_1234";
    let soun_sample = b"AUDIO_AAC_FRAME_";

    // Two-pass to compute exact `moov` size so fast-start `co64` offsets point right into `mdat`.
    let dummy_moov = make_box(
        *b"moov",
        &[
            mvhd.clone(),
            make_av_trak(1, b"vide", 0, vide_sample.len() as u32, true),
            make_av_trak(2, b"soun", 0, soun_sample.len() as u32, true),
            make_av_trak(3, b"meta", 0, 4, false),
        ]
        .concat(),
    );
    let mdat_payload_start = (ftyp.len() + dummy_moov.len() + 8) as u64;
    let moov = make_box(
        *b"moov",
        &[
            mvhd,
            make_av_trak(1, b"vide", mdat_payload_start, vide_sample.len() as u32, true),
            make_av_trak(
                2,
                b"soun",
                mdat_payload_start + vide_sample.len() as u64,
                soun_sample.len() as u32,
                true,
            ),
            make_av_trak(3, b"meta", mdat_payload_start, 4, false),
        ]
        .concat(),
    );
    assert_eq!(moov.len(), dummy_moov.len());

    let mdat = make_box(*b"mdat", &[vide_sample.as_slice(), soun_sample.as_slice()].concat());
    let fast_mp4 = [ftyp, moov, mdat].concat();

    // Convert fast-start MP4 -> Live MOV (negative delta!).
    let mov = mp4_to_live_mov(&fast_mp4, "11111111-2222-4333-8444-555555555555", 500_000).unwrap();
    let mov_handlers = collect_track_handlers(&mov);
    // Input `meta` (mett) track stripped; only vide + soun + synthesized still-image-time `meta` remain.
    assert_eq!(mov_handlers, vec![*b"vide", *b"soun", *b"meta"]);
    let vide_off = read_first_video_chunk_offset(&mov) as usize;
    assert_eq!(&mov[vide_off..vide_off + vide_sample.len()], vide_sample);

    // Convert Live MOV -> Motion MP4 (strips `meta`, keeps `vide` + `soun`).
    let back_mp4 = mov_to_motion_mp4(&mov).unwrap();
    let mp4_handlers = collect_track_handlers(&back_mp4);
    assert_eq!(mp4_handlers, vec![*b"vide", *b"soun"]);
    let back_off = read_first_video_chunk_offset(&back_mp4) as usize;
    assert_eq!(&back_mp4[back_off..back_off + vide_sample.len()], vide_sample);
}

#[test]
fn progressive_jpeg_with_app1_thumbnail_and_restart_markers() {
    let dir = temp_dir("progressive");
    // Build APP1 EXIF containing an embedded thumbnail `FF D8 ... FF D9` inside IFD1
    // plus a progressive JPEG with RST0 (`FF D0`), stuffed `FF 00`, and two `FF DA` SOS scans!
    let mut fake_exif = b"Exif\0\0MM\x00\x2A\x00\x00\x00\x08\x00\x00\x00\x00\x00\x00".to_vec();
    fake_exif.extend_from_slice(&[0xFF, 0xD8, 0x12, 0x34, 0xFF, 0xD9]); // fake embedded thumb EOI!

    let mp4 = build_minimal_mp4();
    let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, 250_000);
    let mut xmp_payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    xmp_payload.extend_from_slice(xmp.as_bytes());

    let mut prog_jpg = vec![0xFF, 0xD8];
    prog_jpg.extend_from_slice(&[0xFF, 0xE1]);
    prog_jpg.extend_from_slice(&((fake_exif.len() + 2) as u16).to_be_bytes());
    prog_jpg.extend_from_slice(&fake_exif);
    prog_jpg.extend_from_slice(&[0xFF, 0xE1]);
    prog_jpg.extend_from_slice(&((xmp_payload.len() + 2) as u16).to_be_bytes());
    prog_jpg.extend_from_slice(&xmp_payload);
    // SOF2 progressive
    prog_jpg.extend_from_slice(&[0xFF, 0xC2, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00]);
    // Scan 1 with stuffed FF 00 and RST0 (FF D0)
    prog_jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00]);
    prog_jpg.extend_from_slice(&[0xAA, 0xFF, 0x00, 0xFF, 0xD0, 0xBB]);
    // DHT + Scan 2 + final EOI
    prog_jpg.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x04, 0x00, 0x00]);
    prog_jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x01, 0x3F, 0x00]);
    prog_jpg.extend_from_slice(&[0xCC, 0xDD, 0xFF, 0xD9]);
    prog_jpg.extend_from_slice(&mp4);

    let p = dir.join("prog.jpg");
    fs::write(&p, &prog_jpg).unwrap();
    let r = inspect_path(&p).unwrap();
    assert_eq!(r.kind, MediaKind::MotionPhoto);
    assert_eq!(r.video_length, Some(mp4.len() as u64));

    let live = motion_to_live(&p, &dir.join("out"), &ConvertOptions::default()).unwrap();
    let live_jpg = parse_jpeg(&fs::read(&live.image_path).unwrap()).unwrap();
    assert!(live_jpg.trailing_data.is_empty());
    assert!(live_jpg.scan_data.ends_with(&[0xCC, 0xDD, 0xFF, 0xD9]));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn live_photo_pair_by_asset_id_with_different_stems() {
    let dir = temp_dir("uuid_pair");
    let mp4 = build_minimal_mp4();
    let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, 0);
    let mut jpg = build_minimal_jpeg(None, Some(&xmp));
    jpg.extend_from_slice(&mp4);

    let src = dir.join("src.jpg");
    fs::write(&src, &jpg).unwrap();
    let live = motion_to_live(
        &src,
        &dir.join("pair"),
        &ConvertOptions {
            overwrite: true,
            asset_id: Some("ABCDEF12-3456-4789-ABCD-0123456789EF".into()),
            ..ConvertOptions::default()
        },
    )
    .unwrap();

    let renamed_jpg = dir.join("pair").join("IMG_PHOTO.jpg");
    let renamed_mov = dir.join("pair").join("VID_CLIP.MOV");
    fs::rename(&live.image_path, &renamed_jpg).unwrap();
    fs::rename(&live.video_path, &renamed_mov).unwrap();

    let found = find_live_photo_video_pair(&renamed_jpg).unwrap();
    assert_eq!(found, renamed_mov);

    let motion_out = live_to_motion(&renamed_jpg, None, &dir.join("merged"), &ConvertOptions::default()).unwrap();
    assert_eq!(inspect_path(&motion_out.output_path).unwrap().kind, MediaKind::MotionPhoto);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn malformed_and_adversarial_inputs_never_panic() {
    let dir = temp_dir("adversarial");

    let empty = dir.join("empty.bin");
    fs::write(&empty, b"").unwrap();
    assert_eq!(inspect_path(&empty).unwrap().kind, MediaKind::Unknown);

    let text = dir.join("notes.txt");
    fs::write(&text, b"hello world").unwrap();
    assert_eq!(inspect_path(&text).unwrap().kind, MediaKind::Unknown);
    assert!(matches!(
        motion_to_live(&text, &dir, &ConvertOptions::default()),
        Err(LivmoError::UnsupportedFormat(_))
    ));

    let trunc_jpg = dir.join("trunc.jpg");
    fs::write(&trunc_jpg, [0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x20, b'E', b'x']).unwrap();
    assert!(matches!(inspect_path(&trunc_jpg), Err(LivmoError::InvalidJpeg(_))));

    let trunc_mp4 = dir.join("trunc.mov");
    fs::write(&trunc_mp4, b"\x00\x00\x00\x18ftypqt  \x00\x00").unwrap();
    assert!(matches!(inspect_path(&trunc_mp4), Err(LivmoError::InvalidIsobmff(_))));

    let still = dir.join("still.jpg");
    fs::write(&still, build_minimal_jpeg(None, None)).unwrap();
    assert!(matches!(
        live_to_motion(&still, None, &dir, &ConvertOptions::default()),
        Err(LivmoError::MissingPair(_))
    ));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn live_to_motion_rejects_mismatched_asset_ids() {
    let dir = temp_dir("mismatch");
    let mp4 = build_minimal_mp4();
    let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, 0);
    let mut jpg = build_minimal_jpeg(None, Some(&xmp));
    jpg.extend_from_slice(&mp4);

    let motion_path = dir.join("A.jpg");
    fs::write(&motion_path, &jpg).unwrap();
    let out_a = motion_to_live(
        &motion_path,
        &dir.join("a"),
        &ConvertOptions {
            overwrite: true,
            asset_id: Some("11111111-1111-4111-8111-111111111111".into()),
            ..ConvertOptions::default()
        },
    )
    .unwrap();

    let out_b = motion_to_live(
        &motion_path,
        &dir.join("b"),
        &ConvertOptions {
            overwrite: true,
            asset_id: Some("22222222-2222-4222-8222-222222222222".into()),
            ..ConvertOptions::default()
        },
    )
    .unwrap();

    let err = live_to_motion(
        &out_a.image_path,
        Some(&out_b.video_path),
        &dir.join("merged"),
        &ConvertOptions::default(),
    )
    .unwrap_err();
    assert!(matches!(err, LivmoError::AssetIdMismatch { .. }));

    let _ = fs::remove_dir_all(&dir);
}

struct MockTranscoder {
    heic_calls: AtomicUsize,
    aac_calls: AtomicUsize,
    fake_jpg: Vec<u8>,
    fake_aac_mp4: Vec<u8>,
}

impl MediaTranscoder for MockTranscoder {
    fn heic_to_jpeg(&self, _heic_path: &Path) -> Result<Vec<u8>, LivmoError> {
        self.heic_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.fake_jpg.clone())
    }

    fn transcode_audio_to_aac(&self, _mp4_bytes: &[u8]) -> Result<Vec<u8>, LivmoError> {
        self.aac_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.fake_aac_mp4.clone())
    }
}

fn make_lpcm_mov() -> Vec<u8> {
    let mut ftyp_p = b"qt  ".to_vec();
    ftyp_p.extend_from_slice(&0u32.to_be_bytes());
    ftyp_p.extend_from_slice(b"qt  ");
    let ftyp = make_box(*b"ftyp", &ftyp_p);

    let sample = b"LPCM_AUDIO_AND_VIDEO_SAMPLE";
    let mdat = make_box(*b"mdat", sample);
    let offset = (ftyp.len() + 8) as u64;

    let mut mvhd_p = vec![0u8; 100];
    mvhd_p[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_p[16..20].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_p[96..100].copy_from_slice(&3u32.to_be_bytes());
    let mvhd = make_box(*b"mvhd", &mvhd_p);

    let vide_trak = make_av_trak(1, b"vide", offset, sample.len() as u32, false);

    // Build `soun` track with `lpcm` sample entry
    let mut tkhd_p = vec![0u8; 80];
    tkhd_p[8..12].copy_from_slice(&2u32.to_be_bytes());
    tkhd_p[16..20].copy_from_slice(&1000u32.to_be_bytes());
    let tkhd = make_full_box(*b"tkhd", 0, 0x0F, &tkhd_p);
    let mut mdhd_p = vec![0u8; 20];
    mdhd_p[8..12].copy_from_slice(&1000u32.to_be_bytes());
    mdhd_p[12..16].copy_from_slice(&1000u32.to_be_bytes());
    let mdhd = make_full_box(*b"mdhd", 0, 0, &mdhd_p);
    let mut hdlr_p = vec![0u8; 21];
    hdlr_p[4..8].copy_from_slice(b"soun");
    let hdlr = make_full_box(*b"hdlr", 0, 0, &hdlr_p);
    let lpcm = make_box(*b"lpcm", &[0u8; 28]);
    let mut stsd_p = vec![0, 0, 0, 1];
    stsd_p.extend_from_slice(&lpcm);
    let stsd = make_full_box(*b"stsd", 0, 0, &stsd_p);
    let stts = make_full_box(*b"stts", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 3, 0xE8]);
    let stsc = make_full_box(*b"stsc", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
    let stsz = make_full_box(*b"stsz", 0, 0, &[0, 0, 0, 4, 0, 0, 0, 1]);
    let mut stco_p = vec![0, 0, 0, 1];
    stco_p.extend_from_slice(&(offset as u32).to_be_bytes());
    let stco = make_full_box(*b"stco", 0, 0, &stco_p);
    let stbl = make_box(*b"stbl", &[stsd, stts, stsc, stsz, stco].concat());
    let minf = make_box(*b"minf", &[make_full_box(*b"smhd", 0, 0, &[0u8; 4]), stbl].concat());
    let mdia = make_box(*b"mdia", &[mdhd, hdlr, minf].concat());
    let soun_trak = make_box(*b"trak", &[tkhd, mdia].concat());

    let moov = make_box(*b"moov", &[mvhd, vide_trak, soun_trak].concat());
    [ftyp, mdat, moov].concat()
}

#[test]
fn compat_mode_transcodes_only_incompatible_audio_and_skips_compatible_files() {
    let dir = temp_dir("compat");
    let transcoder = MockTranscoder {
        heic_calls: AtomicUsize::new(0),
        aac_calls: AtomicUsize::new(0),
        fake_jpg: build_minimal_jpeg(None, None),
        fake_aac_mp4: build_minimal_mp4(),
    };

    // 1. Compatible JPEG + AAC/video-only MOV under Compat mode -> 0 transcoder calls!
    let mp4 = build_minimal_mp4();
    let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, 0);
    let mut motion_jpg = build_minimal_jpeg(None, Some(&xmp));
    motion_jpg.extend_from_slice(&mp4);
    let src_motion = dir.join("compat_ok.jpg");
    fs::write(&src_motion, &motion_jpg).unwrap();

    let live = motion_to_live(&src_motion, &dir.join("live"), &ConvertOptions::default()).unwrap();
    let compat_opts = ConvertOptions {
        overwrite: true,
        asset_id: None,
        mode: ConvertMode::Compat,
    };
    let out1 = live_to_motion_with_transcoder(
        &live.image_path,
        Some(&live.video_path),
        &dir.join("m1"),
        &compat_opts,
        Some(&transcoder),
    )
    .unwrap();
    assert_eq!(transcoder.heic_calls.load(Ordering::SeqCst), 0);
    assert_eq!(transcoder.aac_calls.load(Ordering::SeqCst), 0);
    assert_eq!(inspect_path(&out1.output_path).unwrap().kind, MediaKind::MotionPhoto);

    // 2. JPEG + LPCM MOV under Compat mode -> transcode_audio_to_aac called once, heic_to_jpeg 0 times!
    let lpcm_mov_path = dir.join("lpcm.mov");
    fs::write(&lpcm_mov_path, make_lpcm_mov()).unwrap();
    assert!(inspect_mov(&fs::read(&lpcm_mov_path).unwrap()).unwrap().has_lpcm_audio);

    let out2 = live_to_motion_with_transcoder(
        &live.image_path,
        Some(&lpcm_mov_path),
        &dir.join("m2"),
        &compat_opts,
        Some(&transcoder),
    )
    .unwrap();
    assert_eq!(transcoder.heic_calls.load(Ordering::SeqCst), 0);
    assert_eq!(transcoder.aac_calls.load(Ordering::SeqCst), 1);
    assert_eq!(out2.video_size, transcoder.fake_aac_mp4.len() as u64);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn huawei_live_three_way_lossless_roundtrip() {
    let dir = temp_dir("huawei_3way");
    let mp4 = build_minimal_mp4();
    let orig_pts_us: i64 = 160_000;
    let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, orig_pts_us);
    let mut google_jpg = build_minimal_jpeg(None, Some(&xmp));
    google_jpg.extend_from_slice(&mp4);

    let google_path = dir.join("PXL_3way.jpg");
    fs::write(&google_path, &google_jpg).unwrap();

    // 1. Google Motion Photo -> HuaweiLive
    let hw_out = livmo_core::to_huawei_live(
        &google_path,
        None,
        &dir.join("hw1"),
        &ConvertOptions::default(),
    )
    .unwrap();
    let hw_report = inspect_path(&hw_out.output_path).unwrap();
    assert_eq!(hw_report.kind, MediaKind::MotionPhoto);
    assert_eq!(hw_report.motion_version, Some(MotionPhotoVersion::HuaweiLive));
    assert_eq!(hw_report.video_length, Some(hw_out.video_size));
    assert_eq!(hw_report.presentation_timestamp_us, Some(orig_pts_us));
    // Verify 60-byte HarmonyOS footer is appended after the MP4
    let hw_bytes = fs::read(&hw_out.output_path).unwrap();
    assert_eq!(&hw_bytes[hw_bytes.len() - 60..hw_bytes.len() - 55], b"v6_f2");
    assert!(hw_bytes[hw_bytes.len() - 20..].starts_with(b"LIVE_"));

    // 2. HuaweiLive -> Apple Live Photo
    let live_out = motion_to_live(&hw_out.output_path, &dir.join("live"), &ConvertOptions::default()).unwrap();
    let live_img = inspect_path(&live_out.image_path).unwrap();
    let live_mov = inspect_path(&live_out.video_path).unwrap();
    assert_eq!(live_img.kind, MediaKind::LivePhotoImage);
    assert_eq!(live_mov.kind, MediaKind::LivePhotoVideo);
    assert_eq!(live_img.asset_id, live_mov.asset_id);
    assert!(live_mov.has_still_image_time);

    // 3. Apple Live Photo -> HuaweiLive
    let hw_out2 = livmo_core::to_huawei_live(
        &live_out.image_path,
        Some(&live_out.video_path),
        &dir.join("hw2"),
        &ConvertOptions::default(),
    )
    .unwrap();
    let hw_report2 = inspect_path(&hw_out2.output_path).unwrap();
    assert_eq!(hw_report2.kind, MediaKind::MotionPhoto);
    assert_eq!(hw_report2.motion_version, Some(MotionPhotoVersion::HuaweiLive));
    assert_eq!(hw_report2.video_length, Some(hw_out2.video_size));

    // 4. HuaweiLive -> Google Motion Photo v1
    let google_out2 = live_to_motion(
        &hw_out.output_path,
        None,
        &dir.join("google2"),
        &ConvertOptions::default(),
    )
    .unwrap();
    let google_report2 = inspect_path(&google_out2.output_path).unwrap();
    assert_eq!(google_report2.kind, MediaKind::MotionPhoto);
    assert_eq!(google_report2.motion_version, Some(MotionPhotoVersion::V1));
    assert_eq!(google_report2.video_length, Some(google_out2.video_size));
    assert_eq!(google_report2.presentation_timestamp_us, Some(orig_pts_us));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn vivo_live_four_way_lossless_roundtrip() {
    let dir = temp_dir("vivo_4way");
    let mp4 = build_minimal_mp4();
    let orig_pts_us: i64 = 837_201;
    let xmp = build_motion_photo_xmp("image/jpeg", mp4.len() as u64, orig_pts_us);
    let mut google_jpg = build_minimal_jpeg(None, Some(&xmp));
    google_jpg.extend_from_slice(&mp4);

    let google_path = dir.join("PXL_vivo.jpg");
    fs::write(&google_path, &google_jpg).unwrap();

    // 1. Google Motion Photo -> VivoLive
    let vivo_out = livmo_core::to_vivo_live(
        &google_path,
        None,
        &dir.join("vivo1"),
        &ConvertOptions::default(),
    )
    .unwrap();
    let vivo_report = inspect_path(&vivo_out.output_path).unwrap();
    assert_eq!(vivo_report.kind, MediaKind::MotionPhoto);
    assert_eq!(vivo_report.motion_version, Some(MotionPhotoVersion::VivoLive));
    assert_eq!(vivo_report.video_length, Some(vivo_out.video_size));
    assert_eq!(vivo_report.presentation_timestamp_us, Some(orig_pts_us));

    let vivo_bytes = fs::read(&vivo_out.output_path).unwrap();
    let vivo_jpeg = livmo_core::jpeg::parse_jpeg(&vivo_bytes).unwrap();
    let vivo_xmp = vivo_jpeg.find_xmp().unwrap();
    assert!(vivo_xmp.contains("VCamera:VMotionPhotoVersion=\"1\""));
    assert!(vivo_xmp.contains("VCamera:VMediaKitVersion=\"1.0.0.7\""));
    assert!(vivo_xmp.contains("http://ns.vivo.com/photos/1.0/camera/"));
    let v_off = vivo_report.video_offset.unwrap() as usize;
    let v_len = vivo_report.video_length.unwrap() as usize;
    assert!(livmo_core::vivo::has_vivo_ext_info_box(&vivo_bytes[v_off..v_off + v_len]));

    // 2. VivoLive -> Apple Live Photo (strips VCamera XMP & vivoMediaExtInfo)
    let live_out = motion_to_live(&vivo_out.output_path, &dir.join("live"), &ConvertOptions::default()).unwrap();
    let live_img = inspect_path(&live_out.image_path).unwrap();
    let live_mov = inspect_path(&live_out.video_path).unwrap();
    assert_eq!(live_img.kind, MediaKind::LivePhotoImage);
    assert_eq!(live_mov.kind, MediaKind::LivePhotoVideo);
    let live_img_bytes = fs::read(&live_out.image_path).unwrap();
    let live_parsed = livmo_core::jpeg::parse_jpeg(&live_img_bytes).unwrap();
    assert!(live_parsed.find_xmp().is_none_or(|x| !x.contains("VCamera:")));

    // 3. Apple Live Photo -> VivoLive
    let vivo_out2 = livmo_core::to_vivo_live(
        &live_out.image_path,
        Some(&live_out.video_path),
        &dir.join("vivo2"),
        &ConvertOptions::default(),
    )
    .unwrap();
    let vivo_report2 = inspect_path(&vivo_out2.output_path).unwrap();
    assert_eq!(vivo_report2.kind, MediaKind::MotionPhoto);
    assert_eq!(vivo_report2.motion_version, Some(MotionPhotoVersion::VivoLive));
    assert_eq!(vivo_report2.video_length, Some(vivo_out2.video_size));

    // 4. VivoLive -> Google Motion Photo v1 (clean V1 without VCamera/vivoMediaExtInfo)
    let google_out2 = live_to_motion(
        &vivo_out.output_path,
        None,
        &dir.join("google2"),
        &ConvertOptions::default(),
    )
    .unwrap();
    let google_report2 = inspect_path(&google_out2.output_path).unwrap();
    assert_eq!(google_report2.kind, MediaKind::MotionPhoto);
    assert_eq!(google_report2.motion_version, Some(MotionPhotoVersion::V1));
    assert_eq!(google_report2.video_length, Some(google_out2.video_size));
    assert_eq!(google_report2.presentation_timestamp_us, Some(orig_pts_us));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ultra_hdr_gainmap_and_mpf_preserved_across_all_formats() {
    let dir = temp_dir("gainmap_roundtrip");
    let mp4 = build_minimal_mp4();
    let gainmap = build_minimal_jpeg(None, None);

    // Build an Ultra HDR + MPF + MotionPhoto JPEG
    let xmp = livmo_core::xmp::build_motion_photo_xmp_with_gainmap(
        "image/jpeg",
        mp4.len() as u64,
        123_456,
        Some(gainmap.len() as u64),
    );
    let mut primary = livmo_core::jpeg::parse_jpeg(&build_minimal_jpeg(None, Some(&xmp))).unwrap();
    // Inject minimal big-endian MPF APP2 segment with 2 entries (tag 0xB002)
    let mut mpf = Vec::new();
    mpf.extend_from_slice(b"MPF\0MM\x00*\x00\x00\x00\x08"); // TIFF header (8B)
    mpf.extend_from_slice(&1u16.to_be_bytes()); // IFD count = 1
    // Tag 0xB002, type 7 (UNDEFINED), count 32, offset = 8 + 2 + 12 + 4 = 26
    mpf.extend_from_slice(&0xB002u16.to_be_bytes());
    mpf.extend_from_slice(&7u16.to_be_bytes());
    mpf.extend_from_slice(&32u32.to_be_bytes());
    mpf.extend_from_slice(&26u32.to_be_bytes());
    mpf.extend_from_slice(&0u32.to_be_bytes()); // next IFD = 0
    mpf.extend_from_slice(&[0u8; 32]); // 2 x 16B entries
    primary.segments.push(livmo_core::jpeg::JpegSegment {
        marker: 0xE2,
        payload: mpf,
    });
    primary.patch_mpf_offsets(gainmap.len());
    let mut combined_trailing = gainmap.clone();
    combined_trailing.extend_from_slice(&mp4);
    let src_bytes = primary.serialize(&combined_trailing);
    let src_path = dir.join("HDR_SRC.jpg");
    fs::write(&src_path, &src_bytes).unwrap();

    // 1. Google Motion (with GainMap) -> VivoLive
    let vivo_out = livmo_core::to_vivo_live(&src_path, None, &dir.join("vivo"), &ConvertOptions::default()).unwrap();
    let vivo_bytes = fs::read(&vivo_out.output_path).unwrap();
    let vivo_parsed = livmo_core::jpeg::parse_jpeg(&vivo_bytes).unwrap();
    let vivo_xmp = vivo_parsed.find_xmp().unwrap();
    assert!(vivo_xmp.contains("hdrgm:Version=\"1.0\""));
    assert!(vivo_xmp.contains("Item:Semantic=\"GainMap\""));
    let vivo_rep = inspect_path(&vivo_out.output_path).unwrap();
    assert_eq!(vivo_rep.motion_version, Some(MotionPhotoVersion::VivoLive));
    let gm_extracted = livmo_core::jpeg::extract_gainmap_jpeg(
        &vivo_bytes,
        &vivo_parsed,
        Some(vivo_rep.video_offset.unwrap() as usize),
    )
    .unwrap();
    assert_eq!(gm_extracted, gainmap);

    // 2. VivoLive (with GainMap) -> Apple Live Photo -> Google Motion
    let live_out = motion_to_live(&vivo_out.output_path, &dir.join("live"), &ConvertOptions::default()).unwrap();
    let live_bytes = fs::read(&live_out.image_path).unwrap();
    let live_parsed = livmo_core::jpeg::parse_jpeg(&live_bytes).unwrap();
    assert!(live_parsed.find_xmp().unwrap().contains("Item:Semantic=\"GainMap\""));
    assert_eq!(
        livmo_core::jpeg::extract_gainmap_jpeg(&live_bytes, &live_parsed, None).unwrap(),
        gainmap
    );

    let google_out = live_to_motion(
        &live_out.image_path,
        Some(&live_out.video_path),
        &dir.join("google"),
        &ConvertOptions::default(),
    )
    .unwrap();
    let google_bytes = fs::read(&google_out.output_path).unwrap();
    let google_parsed = livmo_core::jpeg::parse_jpeg(&google_bytes).unwrap();
    let google_rep = inspect_path(&google_out.output_path).unwrap();
    assert_eq!(google_rep.motion_version, Some(MotionPhotoVersion::V1));
    assert_eq!(
        livmo_core::jpeg::extract_gainmap_jpeg(
            &google_bytes,
            &google_parsed,
            Some(google_rep.video_offset.unwrap() as usize),
        )
        .unwrap(),
        gainmap
    );

    let _ = fs::remove_dir_all(&dir);
}


#[test]
fn hev1_empty_audio_mp4a_wave_and_orientation_zero_normalized_for_ios() {
    let dir = temp_dir("ios_3302_and_huawei_hev1");

    // Build an HEVC sample containing in-band VPS (32), SPS (33), PPS (34) + IDR (19) NALUs
    let vps_nal = [0x40u8, 0x01, 0x0C, 0x01]; // (32 << 1) = 0x40
    let sps_nal = [0x42u8, 0x01, 0x01, 0x01, 0x60]; // (33 << 1) = 0x42
    let pps_nal = [0x44u8, 0x01, 0xC1]; // (34 << 1) = 0x44
    let idr_nal = [0x26u8, 0x01, 0xAA, 0xBB]; // (19 << 1) = 0x26
    let mut video_sample = Vec::new();
    for nal in [&vps_nal[..], &sps_nal[..], &pps_nal[..], &idr_nal[..]] {
        video_sample.extend_from_slice(&(nal.len() as u32).to_be_bytes());
        video_sample.extend_from_slice(nal);
    }
    let audio_sample = b"AAC_RAW_FRAME_DATA";

    let mut ftyp_p = b"isom".to_vec();
    ftyp_p.extend_from_slice(&512u32.to_be_bytes());
    ftyp_p.extend_from_slice(b"isommp42");
    let ftyp = make_box(*b"ftyp", &ftyp_p);

    let mut mdat_p = video_sample.clone();
    mdat_p.extend_from_slice(audio_sample);
    let mdat = make_box(*b"mdat", &mdat_p);
    let vid_off = (ftyp.len() + 8) as u32;
    let aud_off = vid_off + video_sample.len() as u32;

    let mut mvhd_p = vec![0u8; 100];
    mvhd_p[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_p[16..20].copy_from_slice(&1000u32.to_be_bytes());
    mvhd_p[96..100].copy_from_slice(&4u32.to_be_bytes());
    let mvhd = make_box(*b"mvhd", &mvhd_p);

    // Track 1: Huawei-style `hev1` video with `numOfArrays = 0` in `hvcC`
    let mut hvcc = vec![0u8; 23];
    hvcc[0] = 1;
    hvcc[21] = 0x03; // 4-byte NALU lengths
    hvcc[22] = 0x00; // numOfArrays = 0 (in-band parameter sets!)
    let mut hev1_payload = vec![0u8; 78];
    hev1_payload[6..8].copy_from_slice(&1u16.to_be_bytes());
    hev1_payload.extend_from_slice(&make_box(*b"hvcC", &hvcc));
    let hev1_entry = make_box(*b"hev1", &hev1_payload);
    let mut v_stsd_p = 1u32.to_be_bytes().to_vec();
    v_stsd_p.extend_from_slice(&hev1_entry);
    let v_stsd = make_full_box(*b"stsd", 0, 0, &v_stsd_p);
    let v_stts = make_full_box(*b"stts", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 3, 0xE8]);
    let v_stsc = make_full_box(*b"stsc", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
    let mut v_stsz_p = (video_sample.len() as u32).to_be_bytes().to_vec();
    v_stsz_p.extend_from_slice(&1u32.to_be_bytes());
    let v_stsz = make_full_box(*b"stsz", 0, 0, &v_stsz_p);
    let mut v_stco_p = 1u32.to_be_bytes().to_vec();
    v_stco_p.extend_from_slice(&vid_off.to_be_bytes());
    let v_stco = make_full_box(*b"stco", 0, 0, &v_stco_p);
    let mut tkhd1 = vec![0u8; 80];
    tkhd1[8..12].copy_from_slice(&1u32.to_be_bytes());
    tkhd1[16..20].copy_from_slice(&1000u32.to_be_bytes());
    let mut mdhd1 = vec![0u8; 20];
    mdhd1[8..12].copy_from_slice(&1000u32.to_be_bytes());
    mdhd1[12..16].copy_from_slice(&1000u32.to_be_bytes());
    let mut hdlr_v = vec![0u8; 21];
    hdlr_v[4..8].copy_from_slice(b"vide");
    let vide_trak = make_box(
        *b"trak",
        &[
            make_full_box(*b"tkhd", 0, 0x07, &tkhd1),
            make_box(
                *b"mdia",
                &[
                    make_full_box(*b"mdhd", 0, 0, &mdhd1),
                    make_full_box(*b"hdlr", 0, 0, &hdlr_v),
                    make_box(
                        *b"minf",
                        &[
                            make_full_box(*b"vmhd", 0, 1, &[0u8; 8]),
                            make_box(*b"stbl", &[v_stsd, v_stts, v_stsc, v_stsz, v_stco].concat()),
                        ]
                        .concat(),
                    ),
                ]
                .concat(),
            ),
        ]
        .concat(),
    );

    // Track 2: Xiaomi-style malformed 0-sample `soun` track with empty 8-byte `stbl`
    let mut tkhd2 = vec![0u8; 80];
    tkhd2[8..12].copy_from_slice(&2u32.to_be_bytes());
    let mut hdlr_s = vec![0u8; 21];
    hdlr_s[4..8].copy_from_slice(b"soun");
    let broken_soun_trak = make_box(
        *b"trak",
        &[
            make_full_box(*b"tkhd", 0, 0x07, &tkhd2),
            make_box(
                *b"mdia",
                &[
                    make_full_box(*b"mdhd", 0, 0, &mdhd1),
                    make_full_box(*b"hdlr", 0, 0, &hdlr_s),
                    make_box(
                        *b"minf",
                        &[
                            make_full_box(*b"smhd", 0, 0, &[0u8; 4]),
                            make_box(*b"stbl", &[]),
                        ]
                        .concat(),
                    ),
                ]
                .concat(),
            ),
        ]
        .concat(),
    );

    // Track 3: Valid ISO `mp4a` v0 audio track with `esds`
    let esds = make_full_box(*b"esds", 0, 0, &[0x03, 0x80, 0x80, 0x80, 0x04, 0x40, 0x15, 0x00, 0x00]);
    let mut mp4a_v0 = vec![0u8; 28];
    mp4a_v0[6..8].copy_from_slice(&1u16.to_be_bytes());
    mp4a_v0[16..18].copy_from_slice(&2u16.to_be_bytes()); // stereo
    mp4a_v0[18..20].copy_from_slice(&16u16.to_be_bytes());
    mp4a_v0[24..28].copy_from_slice(&(48000u32 << 16).to_be_bytes());
    mp4a_v0.extend_from_slice(&esds);
    let mut a_stsd_p = 1u32.to_be_bytes().to_vec();
    a_stsd_p.extend_from_slice(&make_box(*b"mp4a", &mp4a_v0));
    let a_stsd = make_full_box(*b"stsd", 0, 0, &a_stsd_p);
    let a_stts = make_full_box(*b"stts", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0x08, 0x00]); // 2048
    let a_stsc = make_full_box(*b"stsc", 0, 0, &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
    let mut a_stsz_p = (audio_sample.len() as u32).to_be_bytes().to_vec();
    a_stsz_p.extend_from_slice(&1u32.to_be_bytes());
    let a_stsz = make_full_box(*b"stsz", 0, 0, &a_stsz_p);
    let mut a_stco_p = 1u32.to_be_bytes().to_vec();
    a_stco_p.extend_from_slice(&aud_off.to_be_bytes());
    let a_stco = make_full_box(*b"stco", 0, 0, &a_stco_p);
    let mut tkhd3 = vec![0u8; 80];
    tkhd3[8..12].copy_from_slice(&3u32.to_be_bytes());
    tkhd3[16..20].copy_from_slice(&1000u32.to_be_bytes());
    let valid_soun_trak = make_box(
        *b"trak",
        &[
            make_full_box(*b"tkhd", 0, 0x07, &tkhd3),
            make_box(
                *b"mdia",
                &[
                    make_full_box(*b"mdhd", 0, 0, &mdhd1),
                    make_full_box(*b"hdlr", 0, 0, &hdlr_s),
                    make_box(
                        *b"minf",
                        &[
                            make_full_box(*b"smhd", 0, 0, &[0u8; 4]),
                            make_box(*b"stbl", &[a_stsd, a_stts, a_stsc, a_stsz, a_stco].concat()),
                        ]
                        .concat(),
                    ),
                ]
                .concat(),
            ),
        ]
        .concat(),
    );

    let moov = make_box(*b"moov", &[mvhd, vide_trak, broken_soun_trak, valid_soun_trak].concat());
    let raw_mp4 = [ftyp, mdat, moov].concat();

    // Build EXIF with malformed Orientation = 0 (LONG), as seen on Xiaomi 17
    let mut bad_exif = b"Exif\0\0MM\0*\x00\x00\x00\x08\x00\x01".to_vec();
    bad_exif.extend_from_slice(&0x0112u16.to_be_bytes()); // Orientation
    bad_exif.extend_from_slice(&4u16.to_be_bytes()); // LONG
    bad_exif.extend_from_slice(&1u32.to_be_bytes());
    bad_exif.extend_from_slice(&0u32.to_be_bytes()); // invalid value 0
    bad_exif.extend_from_slice(&0u32.to_be_bytes()); // next IFD

    let mut huawei_jpg = build_minimal_jpeg(Some(&bad_exif), None);
    let hw_trailer = livmo_core::huawei::build_huawei_live_trailer(raw_mp4.len(), 350_000);
    huawei_jpg.extend_from_slice(&raw_mp4);
    huawei_jpg.extend_from_slice(&hw_trailer);

    let hw_path = dir.join("HUAWEI_HEV1.jpg");
    fs::write(&hw_path, &huawei_jpg).unwrap();

    // 1. `extract_motion_video` normalizes Huawei `hev1` -> `hvc1` and strips broken audio track
    let preview_mp4 = dir.join("preview.mp4");
    livmo_core::extract_motion_video(&hw_path, &preview_mp4).unwrap();
    let preview_bytes = fs::read(&preview_mp4).unwrap();
    assert!(preview_bytes.windows(4).any(|w| w == b"hvc1"));
    assert!(!preview_bytes.windows(4).any(|w| w == b"hev1"));

    // 2. `motion_to_live` produces QuickTime `.mov` with `hvc1`, populated `hvcC`, `wave/esds`,
    //    only 3 tracks (vide + valid soun + mebx; broken soun dropped), and sanitized EXIF Orientation=1
    let live = motion_to_live(&hw_path, &dir.join("live"), &ConvertOptions::default()).unwrap();
    let mov_bytes = fs::read(&live.video_path).unwrap();
    assert!(mov_bytes.windows(4).any(|w| w == b"hvc1"));
    assert!(!mov_bytes.windows(4).any(|w| w == b"hev1"));
    assert!(mov_bytes.windows(4).any(|w| w == b"wave"));
    assert!(mov_bytes.windows(4).any(|w| w == b"frma"));

    let top = iter_boxes(&mov_bytes).unwrap();
    let moov_box = top.iter().find(|b| &b.box_type == b"moov").unwrap();
    let moov_kids = iter_boxes(moov_box.payload(&mov_bytes)).unwrap();
    let trak_count = moov_kids.iter().filter(|b| &b.box_type == b"trak").count();
    assert_eq!(trak_count, 3);

    // Check EXIF Orientation in output JPEG was repaired to SHORT = 1
    let live_jpg = fs::read(&live.image_path).unwrap();
    let parsed_live_jpg = parse_jpeg(&live_jpg).unwrap();
    let exif_out = parsed_live_jpg.find_exif().unwrap();
    assert_eq!(read_apple_content_identifier(exif_out).as_deref(), Some(live.asset_id.as_str()));
    assert_eq!(&exif_out[16..28], &[0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00]);

    // 3. Converting that QuickTime `.mov` back to ISO MP4 downgrades `mp4a` v1 `wave` back to clean ISO `mp4a` v0
    let back_mp4 = mov_to_motion_mp4(&mov_bytes).unwrap();
    assert!(!back_mp4.windows(4).any(|w| w == b"wave"));
    assert!(back_mp4.windows(4).any(|w| w == b"esds"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn normalize_exif_orientation_to_1_resets_rotated_exif_in_place() {
    // Big-endian EXIF with Orientation = 6 (Rotate 90 CW)
    let mut exif = b"Exif\0\0MM\x00\x2A\x00\x00\x00\x08\x00\x01".to_vec();
    exif.extend_from_slice(&[
        0x01, 0x12, // TAG_ORIENTATION
        0x00, 0x03, // SHORT
        0x00, 0x00, 0x00, 0x01, // count = 1
        0x00, 0x06, 0x00, 0x00, // value = 6
    ]);
    exif.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]); // next IFD = 0

    let normalized = livmo_core::exif::normalize_exif_orientation_to_1(&exif).unwrap();
    assert_eq!(normalized.len(), exif.len());
    assert_eq!(
        &normalized[16..28],
        &[0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00]
    );
}

#[test]
fn mvhd_next_track_id_max_does_not_overflow_and_picks_unused_id() {
    let mut mp4 = build_minimal_mp4();
    // Patch mvhd.next_track_ID to u32::MAX (0xFFFFFFFF)
    let mvhd_pos = mp4.windows(4).position(|w| w == b"mvhd").expect("mvhd box");
    // mvhd payload starts right after 4B "mvhd"; v0 next_track_ID is at payload[96..100]
    let next_id_off = mvhd_pos + 4 + 96;
    mp4[next_id_off..next_id_off + 4].copy_from_slice(&u32::MAX.to_be_bytes());

    let mov = mp4_to_live_mov(&mp4, "11111111-2222-3333-4444-555555555555", 500_000).unwrap();
    let meta = inspect_mov(&mov).unwrap();
    assert!(meta.has_still_image_time);

    let mvhd_out_pos = mov.windows(4).position(|w| w == b"mvhd").expect("output mvhd");
    let out_next_id = u32::from_be_bytes(mov[mvhd_out_pos + 4 + 96..mvhd_out_pos + 4 + 100].try_into().unwrap());
    assert_eq!(out_next_id, 3); // existing track_id=1 -> still-image-time=2 -> next_track_ID=3
}

#[test]
fn fragmented_mp4_is_rejected_with_clear_error() {
    let ftyp = make_box(*b"ftyp", b"isom\0\0\x02\0isommp41");
    let moov = make_box(*b"moov", &[]);
    let moof = make_box(*b"moof", &[]);
    let mdat = make_box(*b"mdat", &[1, 2, 3, 4]);
    let mut fmp4 = Vec::new();
    fmp4.extend_from_slice(&ftyp);
    fmp4.extend_from_slice(&moov);
    fmp4.extend_from_slice(&moof);
    fmp4.extend_from_slice(&mdat);

    let err = mov_to_motion_mp4(&fmp4).expect_err("fragmented MP4 must be rejected cleanly");
    assert!(matches!(err, LivmoError::UnsupportedFormat(_)));
    assert!(err.to_string().contains("fragmented MP4"));
}

#[test]
fn video_edts_leading_empty_edit_aligns_still_image_time() {
    let mp4 = build_minimal_mp4();
    // Inject a 200ms (200 ticks at timescale=1000) leading empty edit into the video trak.
    let top = iter_boxes(&mp4).unwrap();
    let moov_box = top.iter().find(|b| &b.box_type == b"moov").unwrap();
    let moov_p = moov_box.payload(&mp4);
    let moov_children = iter_boxes(moov_p).unwrap();

    let mut elst_p = Vec::new();
    elst_p.extend_from_slice(&2u32.to_be_bytes());
    elst_p.extend_from_slice(&200u32.to_be_bytes());
    elst_p.extend_from_slice(&(-1i32).to_be_bytes());
    elst_p.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    elst_p.extend_from_slice(&3000u32.to_be_bytes());
    elst_p.extend_from_slice(&0i32.to_be_bytes());
    elst_p.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    let edts = make_box(*b"edts", &make_full_box(*b"elst", 0, 0, &elst_p));

    let mut new_moov = Vec::new();
    for c in &moov_children {
        if &c.box_type == b"trak" {
            let mut tp = c.payload(moov_p).to_vec();
            tp.extend_from_slice(&edts);
            new_moov.extend_from_slice(&make_box(*b"trak", &tp));
        } else {
            new_moov.extend_from_slice(c.raw(moov_p));
        }
    }
    let mut edited_mp4 = Vec::new();
    for c in &top {
        if &c.box_type == b"moov" {
            edited_mp4.extend_from_slice(&make_box(*b"moov", &new_moov));
        } else {
            edited_mp4.extend_from_slice(c.raw(&mp4));
        }
    }

    // Input still_image_time_us = 300_000us (relative to video start); inspect_mov subtracts the 200ms video empty edit back out.
    let mov = mp4_to_live_mov(&edited_mp4, "AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE", 300_000).unwrap();
    let meta = inspect_mov(&mov).unwrap();
    assert_eq!(meta.still_image_time_us, Some(300_000));
}
