use crate::error::LivmoError;

const APP1_MARKER: u8 = 0xE1;
const EXIF_PREFIX: &[u8; 6] = b"Exif\0\0";
const XMP_PREFIX: &[u8; 29] = b"http://ns.adobe.com/xap/1.0/\0";

/// A JPEG marker segment appearing before Start Of Scan (`0xFF 0xDA`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JpegSegment {
    pub marker: u8,
    pub payload: Vec<u8>,
}

/// Parsed JPEG image split into pre-SOS segments, entropy-coded image stream, and trailing bytes.
#[derive(Debug, Clone)]
pub struct ParsedJpeg {
    pub segments: Vec<JpegSegment>,
    /// Bytes starting at the first SOS (`0xFF 0xDA`) through EOI (`0xFF 0xD9`).
    pub scan_data: Vec<u8>,
    /// Any bytes appended after the JPEG EOI (`0xFF 0xD9`), e.g. Motion Photo MP4.
    pub trailing_data: Vec<u8>,
}

/// Zero-copy view of a JPEG's EXIF/XMP metadata and trailing bytes after EOI (`0xFF 0xD9`).
#[derive(Debug, Clone, Copy)]
pub struct JpegLayout<'a> {
    pub exif: Option<&'a [u8]>,
    pub xmp: Option<&'a str>,
    pub trailing_data: &'a [u8],
}

/// Scan a JPEG byte slice without copying `scan_data` or `trailing_data`.
pub fn scan_jpeg_layout(data: &[u8]) -> Result<JpegLayout<'_>, LivmoError> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(LivmoError::InvalidJpeg("missing SOI marker (FF D8)".into()));
    }

    let mut pos = 2;
    let mut exif: Option<&[u8]> = None;
    let mut xmp: Option<&str> = None;

    while pos < data.len() {
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            return Err(LivmoError::InvalidJpeg("unexpected EOF before SOS".into()));
        }
        let marker = data[pos];
        pos += 1;

        if marker == 0xDA {
            let sos_start = pos - 2;
            let eoi_end = find_eoi_after_sos(data, sos_start)?;
            return Ok(JpegLayout {
                exif,
                xmp,
                trailing_data: &data[eoi_end..],
            });
        }

        if marker == 0xD9 {
            return Ok(JpegLayout {
                exif,
                xmp,
                trailing_data: &data[pos..],
            });
        }

        if marker == 0x00 || marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            continue;
        }

        if pos + 2 > data.len() {
            return Err(LivmoError::InvalidJpeg("truncated marker length".into()));
        }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > data.len() {
            return Err(LivmoError::InvalidJpeg(format!(
                "invalid length {seg_len} for marker 0xFF{marker:02X}"
            )));
        }
        let payload = &data[pos + 2..pos + seg_len];
        if marker == APP1_MARKER {
            if exif.is_none() && payload.starts_with(EXIF_PREFIX) {
                exif = Some(payload);
            } else if xmp.is_none() && payload.starts_with(XMP_PREFIX) {
                xmp = std::str::from_utf8(&payload[XMP_PREFIX.len()..]).ok();
            }
        }
        pos += seg_len;
    }

    Err(LivmoError::InvalidJpeg("missing SOS/EOI markers".into()))
}

/// Parse a JPEG byte slice, cleanly separating header segments, compressed scan data, and trailing data.
pub fn parse_jpeg(data: &[u8]) -> Result<ParsedJpeg, LivmoError> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(LivmoError::InvalidJpeg("missing SOI marker (FF D8)".into()));
    }

    let mut pos = 2;
    let mut segments = Vec::new();

    while pos < data.len() {
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            return Err(LivmoError::InvalidJpeg("unexpected EOF before SOS".into()));
        }
        let marker = data[pos];
        pos += 1;

        if marker == 0xDA {
            // Rewind to `0xFF 0xDA` and scan through EOI (`0xFF 0xD9`), supporting progressive scans.
            let sos_start = pos - 2;
            let eoi_end = find_eoi_after_sos(data, sos_start)?;
            return Ok(ParsedJpeg {
                segments,
                scan_data: data[sos_start..eoi_end].to_vec(),
                trailing_data: data[eoi_end..].to_vec(),
            });
        }

        if marker == 0xD9 {
            // Degenerate JPEG with EOI right after segments.
            return Ok(ParsedJpeg {
                segments,
                scan_data: data[pos - 2..pos].to_vec(),
                trailing_data: data[pos..].to_vec(),
            });
        }

        // Standalone markers without length field (RST0..7, TEM, SOI).
        if marker == 0x00 || marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            continue;
        }

        if pos + 2 > data.len() {
            return Err(LivmoError::InvalidJpeg("truncated marker length".into()));
        }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > data.len() {
            return Err(LivmoError::InvalidJpeg(format!(
                "invalid length {seg_len} for marker 0xFF{marker:02X}"
            )));
        }
        let payload = data[pos + 2..pos + seg_len].to_vec();
        segments.push(JpegSegment { marker, payload });
        pos += seg_len;
    }

    Err(LivmoError::InvalidJpeg("missing SOS/EOI markers".into()))
}

fn find_eoi_after_sos(data: &[u8], sos_start: usize) -> Result<usize, LivmoError> {
    let mut pos = sos_start;
    while pos + 1 < data.len() {
        if data[pos] != 0xFF || data[pos + 1] != 0xDA {
            return Err(LivmoError::InvalidJpeg("expected SOS marker".into()));
        }
        if pos + 4 > data.len() {
            return Err(LivmoError::InvalidJpeg("truncated SOS header".into()));
        }
        let sos_len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        if sos_len < 2 || pos + 2 + sos_len > data.len() {
            return Err(LivmoError::InvalidJpeg("invalid SOS header length".into()));
        }
        pos += 2 + sos_len;

        // Entropy-coded scan until unstuffed marker.
        loop {
            if pos >= data.len() {
                return Err(LivmoError::InvalidJpeg("unterminated JPEG scan before EOI".into()));
            }
            if data[pos] != 0xFF {
                pos += 1;
                continue;
            }
            while pos < data.len() && data[pos] == 0xFF {
                pos += 1;
            }
            if pos >= data.len() {
                return Err(LivmoError::InvalidJpeg("truncated marker inside scan".into()));
            }
            let m = data[pos];
            pos += 1;
            if m == 0x00 || (0xD0..=0xD7).contains(&m) {
                continue;
            }
            if m == 0xD9 {
                return Ok(pos);
            }
            // Progressive JPEG can have additional markers (DHT/DQT/DRI/SOS) between scans.
            if m == 0xDA {
                pos -= 2;
                break;
            }
            // Variable-length segment between progressive scans.
            if pos + 2 > data.len() {
                return Err(LivmoError::InvalidJpeg("truncated inter-scan marker".into()));
            }
            let len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
            if len < 2 || pos + len > data.len() {
                return Err(LivmoError::InvalidJpeg("invalid inter-scan marker length".into()));
            }
            pos += len;
        }
    }
    Err(LivmoError::InvalidJpeg("missing JPEG EOI marker".into()))
}

impl ParsedJpeg {
    pub fn find_exif(&self) -> Option<&[u8]> {
        self.segments
            .iter()
            .find(|s| s.marker == APP1_MARKER && s.payload.starts_with(EXIF_PREFIX))
            .map(|s| s.payload.as_slice())
    }

    pub fn find_xmp(&self) -> Option<&str> {
        self.segments
            .iter()
            .find(|s| s.marker == APP1_MARKER && s.payload.starts_with(XMP_PREFIX))
            .and_then(|s| std::str::from_utf8(&s.payload[XMP_PREFIX.len()..]).ok())
    }

    pub fn set_exif(&mut self, exif_payload: Vec<u8>) -> Result<(), LivmoError> {
        let payload = if exif_payload.starts_with(EXIF_PREFIX) {
            exif_payload
        } else {
            let mut full = Vec::with_capacity(EXIF_PREFIX.len() + exif_payload.len());
            full.extend_from_slice(EXIF_PREFIX);
            full.extend_from_slice(&exif_payload);
            full
        };
        if payload.len() + 2 > u16::MAX as usize {
            return Err(LivmoError::InvalidExif("EXIF segment exceeds 64KB JPEG limit".into()));
        }
        if let Some(seg) = self
            .segments
            .iter_mut()
            .find(|s| s.marker == APP1_MARKER && s.payload.starts_with(EXIF_PREFIX))
        {
            seg.payload = payload;
        } else {
            let insert_idx = usize::from(
                self.segments
                    .first()
                    .is_some_and(|s| s.marker == 0xE0),
            );
            self.segments.insert(
                insert_idx,
                JpegSegment {
                    marker: APP1_MARKER,
                    payload,
                },
            );
        }
        Ok(())
    }

    pub fn set_xmp(&mut self, xmp_xml: Option<&str>) -> Result<(), LivmoError> {
        self.segments
            .retain(|s| !(s.marker == APP1_MARKER && s.payload.starts_with(XMP_PREFIX)));

        if let Some(xml) = xmp_xml {
            let mut payload = Vec::with_capacity(XMP_PREFIX.len() + xml.len());
            payload.extend_from_slice(XMP_PREFIX);
            payload.extend_from_slice(xml.as_bytes());
            if payload.len() + 2 > u16::MAX as usize {
                return Err(LivmoError::InvalidXmp("XMP segment exceeds 64KB JPEG limit".into()));
            }
            let insert_idx = self
                .segments
                .iter()
                .position(|s| s.marker == APP1_MARKER && s.payload.starts_with(EXIF_PREFIX))
                .map(|i| i + 1)
                .unwrap_or_else(|| {
                    usize::from(self.segments.first().is_some_and(|s| s.marker == 0xE0))
                });
            self.segments.insert(
                insert_idx,
                JpegSegment {
                    marker: APP1_MARKER,
                    payload,
                },
            );
        }
        Ok(())
    }

    pub fn serialize(&self, trailing: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.scan_data.len() + trailing.len() + 4096);
        out.extend_from_slice(&[0xFF, 0xD8]);
        for seg in &self.segments {
            out.push(0xFF);
            out.push(seg.marker);
            let len = (seg.payload.len() + 2) as u16;
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(&seg.payload);
        }
        out.extend_from_slice(&self.scan_data);
        out.extend_from_slice(trailing);
        out
    }

    /// Stream SOI + segments + scan_data + optional trailing slices directly to a writer
    /// without allocating an intermediate full-file buffer.
    pub fn write_to<W: std::io::Write>(
        &self,
        writer: &mut W,
        extra_slices: &[&[u8]],
    ) -> std::io::Result<()> {
        writer.write_all(&[0xFF, 0xD8])?;
        for seg in &self.segments {
            let len = (seg.payload.len() + 2) as u16;
            let len_bytes = len.to_be_bytes();
            writer.write_all(&[0xFF, seg.marker, len_bytes[0], len_bytes[1]])?;
            writer.write_all(&seg.payload)?;
        }
        writer.write_all(&self.scan_data)?;
        for slice in extra_slices {
            if !slice.is_empty() {
                writer.write_all(slice)?;
            }
        }
        Ok(())
    }

    /// Total byte length of the primary JPEG (`SOI + segments + scan_data`) before any trailing GainMap/MP4.
    pub fn primary_len(&self) -> usize {
        let segs_len: usize = self.segments.iter().map(|s| 4 + s.payload.len()).sum();
        2 + segs_len + self.scan_data.len()
    }

    /// Patch `MPF` (`APP2` `MPF\0`) entry sizes and GainMap offset so Ultra HDR readers locate the GainMap accurately
    /// after EXIF/XMP segments have been updated.
    pub fn patch_mpf_offsets(&mut self, gainmap_len: usize) {
        if gainmap_len == 0 {
            return;
        }
        let primary_len = self.primary_len();
        let mut offset_from_soi = 2usize;
        for seg in &mut self.segments {
            let seg_total = 4 + seg.payload.len();
            if seg.marker == 0xE2 && seg.payload.starts_with(b"MPF\0") && seg.payload.len() >= 12 {
                let mpf_tiff_base = offset_from_soi + 4 + 4; // FF E2 + len(2) + "MPF\0"(4)
                let tiff = &mut seg.payload[4..];
                let big_endian = match &tiff[..2] {
                    b"MM" => true,
                    b"II" => false,
                    _ => return,
                };
                let read_u16 = |b: &[u8], off: usize| -> Option<u16> {
                    let end = off.checked_add(2)?;
                    let s = b.get(off..end)?;
                    Some(if big_endian {
                        u16::from_be_bytes([s[0], s[1]])
                    } else {
                        u16::from_le_bytes([s[0], s[1]])
                    })
                };
                let read_u32 = |b: &[u8], off: usize| -> Option<u32> {
                    let end = off.checked_add(4)?;
                    let s = b.get(off..end)?;
                    Some(if big_endian {
                        u32::from_be_bytes([s[0], s[1], s[2], s[3]])
                    } else {
                        u32::from_le_bytes([s[0], s[1], s[2], s[3]])
                    })
                };
                let write_u32 = |b: &mut [u8], off: usize, v: u32| {
                    if let Some(end) = off.checked_add(4)
                        && let Some(s) = b.get_mut(off..end)
                    {
                        let bytes = if big_endian {
                            v.to_be_bytes()
                        } else {
                            v.to_le_bytes()
                        };
                        s.copy_from_slice(&bytes);
                    }
                };

                let Some(ifd_off) = read_u32(tiff, 4).map(|v| v as usize) else {
                    return;
                };
                let Some(count) = read_u16(tiff, ifd_off).map(|v| v as usize) else {
                    return;
                };
                for i in 0..count {
                    let Some(entry_off) = ifd_off
                        .checked_add(2)
                        .and_then(|v| i.checked_mul(12).and_then(|d| v.checked_add(d)))
                    else {
                        break;
                    };
                    let Some(tag) = read_u16(tiff, entry_off) else {
                        break;
                    };
                    if tag == 0xB002 {
                        let Some(byte_count_off) = entry_off.checked_add(4) else {
                            break;
                        };
                        let Some(byte_count) = read_u32(tiff, byte_count_off).map(|v| v as usize) else {
                            break;
                        };
                        let Some(arr_off_field) = entry_off.checked_add(8) else {
                            break;
                        };
                        let Some(arr_off) = read_u32(tiff, arr_off_field).map(|v| v as usize) else {
                            break;
                        };
                        if byte_count >= 32
                            && arr_off.checked_add(32).is_some_and(|end| end <= tiff.len())
                        {
                            // Entry 0: Primary image
                            write_u32(tiff, arr_off + 4, primary_len as u32);
                            write_u32(tiff, arr_off + 8, 0);
                            // Entry 1: GainMap image (offset is relative to `mpf_tiff_base`)
                            write_u32(tiff, arr_off + 16 + 4, gainmap_len as u32);
                            let rel_off = primary_len.saturating_sub(mpf_tiff_base) as u32;
                            write_u32(tiff, arr_off + 16 + 8, rel_off);
                        }
                        break;
                    }
                }
                return;
            }
            offset_from_soi += seg_total;
        }
    }
}

/// Extract an embedded Ultra HDR GainMap JPEG located between the primary JPEG EOI and `video_start` (or EOF).
pub fn extract_gainmap_jpeg(
    data: &[u8],
    parsed: &ParsedJpeg,
    video_start: Option<usize>,
) -> Option<Vec<u8>> {
    let primary_eoi_end = data.len().checked_sub(parsed.trailing_data.len())?;
    let region_end = video_start.unwrap_or(data.len()).min(data.len());
    if region_end <= primary_eoi_end + 4 {
        return None;
    }
    let candidate = &data[primary_eoi_end..region_end];
    if !candidate.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    // Parse the GainMap JPEG cleanly so any zero-padding between GainMap EOI and MP4 `ftyp` is stripped.
    let gm_parsed = parse_jpeg(candidate).ok()?;
    Some(gm_parsed.serialize(&[]))
}
