use crate::error::LivmoError;

/// A parsed ISOBMFF/QuickTime box slice within a byte buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxSlice {
    pub box_type: [u8; 4],
    pub start: usize,
    pub header_size: usize,
    pub size: usize,
}

impl BoxSlice {
    pub fn payload<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        &data[self.start + self.header_size..self.start + self.size]
    }

    pub fn raw<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        &data[self.start..self.start + self.size]
    }
}

/// Iterate immediate child boxes in `data` (supporting 32-bit, 64-bit largesize, and size==0).
pub fn iter_boxes(data: &[u8]) -> Result<Vec<BoxSlice>, LivmoError> {
    iter_boxes_inner(data, false)
}

/// Iterate top-level MP4/QuickTime boxes, stopping cleanly if a vendor trailer (such as Samsung
/// SEF `SEFH` / `mpv3` data) follows `ftyp` + `moov` + `mdat`.
pub fn iter_top_level_boxes_allowing_trailer(data: &[u8]) -> Result<Vec<BoxSlice>, LivmoError> {
    iter_boxes_inner(data, true)
}

fn iter_boxes_inner(data: &[u8], allow_trailer: bool) -> Result<Vec<BoxSlice>, LivmoError> {
    let mut boxes = Vec::new();
    let mut offset = 0;
    let mut seen_ftyp = false;
    let mut seen_moov = false;
    let mut seen_mdat = false;

    while offset < data.len() {
        let can_stop_on_trailer = allow_trailer && seen_ftyp && seen_moov && seen_mdat;
        if offset + 8 > data.len() {
            if can_stop_on_trailer {
                break;
            }
            return Err(LivmoError::InvalidIsobmff(
                "truncated ISOBMFF box header".into(),
            ));
        }
        let size32 = u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap()) as usize;
        let box_type: [u8; 4] = data[offset + 4..offset + 8].try_into().unwrap();

        if can_stop_on_trailer
            && (&box_type == b"SEFH" || !box_type.iter().all(|b| (0x20..=0x7E).contains(b)))
        {
            break;
        }

        let (header_size, size) = if size32 == 1 {
            if offset + 16 > data.len() {
                if can_stop_on_trailer {
                    break;
                }
                return Err(LivmoError::InvalidIsobmff(
                    "truncated 64-bit ISOBMFF box header".into(),
                ));
            }
            let size64_u64 =
                u64::from_be_bytes(data[offset + 8..offset + 16].try_into().unwrap());
            let Ok(size64) = usize::try_from(size64_u64) else {
                if can_stop_on_trailer {
                    break;
                }
                return Err(LivmoError::InvalidIsobmff("64-bit box size exceeds addressable memory".into()));
            };
            if size64 < 16 {
                if can_stop_on_trailer {
                    break;
                }
                return Err(LivmoError::InvalidIsobmff("invalid 64-bit box size".into()));
            }
            (16, size64)
        } else if size32 == 0 {
            (8, data.len() - offset)
        } else {
            if size32 < 8 {
                if can_stop_on_trailer {
                    break;
                }
                return Err(LivmoError::InvalidIsobmff("invalid 32-bit box size".into()));
            }
            (8, size32)
        };

        let Some(end) = offset.checked_add(size) else {
            if can_stop_on_trailer {
                break;
            }
            return Err(LivmoError::InvalidIsobmff(format!(
                "box '{}' size overflows offset",
                String::from_utf8_lossy(&box_type)
            )));
        };
        if end > data.len() {
            if can_stop_on_trailer {
                break;
            }
            return Err(LivmoError::InvalidIsobmff(format!(
                "box '{}' extends past buffer end",
                String::from_utf8_lossy(&box_type)
            )));
        }

        match &box_type {
            b"ftyp" => seen_ftyp = true,
            b"moov" => seen_moov = true,
            b"mdat" => seen_mdat = true,
            _ => {}
        }

        boxes.push(BoxSlice {
            box_type,
            start: offset,
            header_size,
            size,
        });
        offset = end;
    }

    Ok(boxes)
}

/// Build an ISOBMFF box with automatic 32-bit or 64-bit header.
pub fn make_box(box_type: [u8; 4], payload: &[u8]) -> Vec<u8> {
    let total32 = payload.len().checked_add(8);
    if let Some(len) = total32
        && let Ok(len32) = u32::try_from(len)
    {
        let mut out = Vec::with_capacity(len);
        out.extend_from_slice(&len32.to_be_bytes());
        out.extend_from_slice(&box_type);
        out.extend_from_slice(payload);
        return out;
    }

    let total64 = (payload.len() as u64) + 16;
    let mut out = Vec::with_capacity(16 + payload.len());
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&box_type);
    out.extend_from_slice(&total64.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// Build an ISOBMFF FullBox (`version` + 24-bit `flags` + `payload`).
pub fn make_full_box(box_type: [u8; 4], version: u8, flags: u32, payload: &[u8]) -> Vec<u8> {
    let mut full_payload = Vec::with_capacity(4 + payload.len());
    full_payload.push(version);
    full_payload.extend_from_slice(&flags.to_be_bytes()[1..4]);
    full_payload.extend_from_slice(payload);
    make_box(box_type, &full_payload)
}

/// Adjust all `stco` / `co64` chunk offsets inside a `moov` payload by `delta`.
pub fn patch_moov_chunk_offsets(moov_payload: &[u8], delta: i64) -> Result<Vec<u8>, LivmoError> {
    patch_container_offsets(moov_payload, delta)
}

fn patch_container_offsets(payload: &[u8], delta: i64) -> Result<Vec<u8>, LivmoError> {
    let children = iter_boxes(payload)?;
    let mut out = Vec::with_capacity(payload.len());

    for child in children {
        let child_payload = child.payload(payload);
        match &child.box_type {
            b"trak" | b"mdia" | b"minf" | b"stbl" => {
                let patched = patch_container_offsets(child_payload, delta)?;
                out.extend_from_slice(&make_box(child.box_type, &patched));
            }
            b"stco" => {
                out.extend_from_slice(&patch_stco(child_payload, delta)?);
            }
            b"co64" => {
                out.extend_from_slice(&patch_co64(child_payload, delta)?);
            }
            _ => {
                out.extend_from_slice(child.raw(payload));
            }
        }
    }

    Ok(out)
}

fn patch_stco(payload: &[u8], delta: i64) -> Result<Vec<u8>, LivmoError> {
    if payload.len() < 8 {
        return Err(LivmoError::InvalidIsobmff("truncated stco box".into()));
    }
    let version = payload[0];
    let flags = u32::from_be_bytes([0, payload[1], payload[2], payload[3]]);
    let count = u32::from_be_bytes(payload[4..8].try_into().unwrap()) as usize;
    let needed = count
        .checked_mul(4)
        .and_then(|n| n.checked_add(8))
        .ok_or_else(|| LivmoError::InvalidIsobmff("stco entry count overflow".into()))?;
    if payload.len() < needed {
        return Err(LivmoError::InvalidIsobmff("truncated stco entries".into()));
    }

    let mut offsets64 = Vec::with_capacity(count);
    let mut needs_co64 = false;
    for i in 0..count {
        let off = u32::from_be_bytes(payload[8 + i * 4..12 + i * 4].try_into().unwrap()) as u64;
        let shifted = off
            .checked_add_signed(delta)
            .ok_or_else(|| LivmoError::InvalidIsobmff("stco offset underflow/overflow".into()))?;
        if shifted > u32::MAX as u64 {
            needs_co64 = true;
        }
        offsets64.push(shifted);
    }

    if needs_co64 {
        let mut new_payload = Vec::with_capacity(4 + count * 8);
        new_payload.extend_from_slice(&(count as u32).to_be_bytes());
        for off in offsets64 {
            new_payload.extend_from_slice(&off.to_be_bytes());
        }
        Ok(make_full_box(*b"co64", version, flags, &new_payload))
    } else {
        let mut new_payload = Vec::with_capacity(4 + count * 4);
        new_payload.extend_from_slice(&(count as u32).to_be_bytes());
        for off in offsets64 {
            new_payload.extend_from_slice(&(off as u32).to_be_bytes());
        }
        Ok(make_full_box(*b"stco", version, flags, &new_payload))
    }
}

fn patch_co64(payload: &[u8], delta: i64) -> Result<Vec<u8>, LivmoError> {
    if payload.len() < 8 {
        return Err(LivmoError::InvalidIsobmff("truncated co64 box".into()));
    }
    let version = payload[0];
    let flags = u32::from_be_bytes([0, payload[1], payload[2], payload[3]]);
    let count = u32::from_be_bytes(payload[4..8].try_into().unwrap()) as usize;
    let needed = count
        .checked_mul(8)
        .and_then(|n| n.checked_add(8))
        .ok_or_else(|| LivmoError::InvalidIsobmff("co64 entry count overflow".into()))?;
    if payload.len() < needed {
        return Err(LivmoError::InvalidIsobmff("truncated co64 entries".into()));
    }

    let mut new_payload = Vec::with_capacity(4 + count * 8);
    new_payload.extend_from_slice(&(count as u32).to_be_bytes());
    for i in 0..count {
        let off = u64::from_be_bytes(payload[8 + i * 8..16 + i * 8].try_into().unwrap());
        let shifted = off
            .checked_add_signed(delta)
            .ok_or_else(|| LivmoError::InvalidIsobmff("co64 offset underflow/overflow".into()))?;
        new_payload.extend_from_slice(&shifted.to_be_bytes());
    }

    Ok(make_full_box(*b"co64", version, flags, &new_payload))
}
