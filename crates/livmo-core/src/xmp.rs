use crate::types::MotionPhotoVersion;

/// Parsed Google Motion Photo XMP metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotionPhotoXmp {
    pub version: MotionPhotoVersion,
    pub video_length: u64,
    pub presentation_timestamp_us: i64,
    pub video_mime: String,
}

/// Parse Motion Photo v1 or Legacy MicroVideo fields from an XMP XML string.
pub fn parse_motion_photo_xmp(xml: &str) -> Option<MotionPhotoXmp> {
    // Check Motion Photo v1 first.
    let is_v1 = read_attr_or_elem(xml, "GCamera:MotionPhoto")
        .or_else(|| read_attr_or_elem(xml, "MotionPhoto"))
        .is_some_and(|v| v.trim() == "1");

    if is_v1 {
        let pts = read_attr_or_elem(xml, "GCamera:MotionPhotoPresentationTimestampUs")
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0);

        if let Some((len, mime)) = parse_container_directory_video(xml) {
            let has_vivo = read_attr_or_elem(xml, "VCamera:VMotionPhotoVersion").is_some()
                || xml.contains("http://ns.vivo.com/photos/1.0/camera/");
            let version = if has_vivo {
                MotionPhotoVersion::VivoLive
            } else {
                MotionPhotoVersion::V1
            };
            return Some(MotionPhotoXmp {
                version,
                video_length: len,
                presentation_timestamp_us: pts,
                video_mime: mime,
            });
        }
    }

    // Fall back to Legacy MicroVideo.
    let is_micro = read_attr_or_elem(xml, "GCamera:MicroVideo")
        .or_else(|| read_attr_or_elem(xml, "MicroVideo"))
        .is_some_and(|v| v.trim() == "1");

    if is_micro {
        let offset = read_attr_or_elem(xml, "GCamera:MicroVideoOffset")
            .or_else(|| read_attr_or_elem(xml, "MicroVideoOffset"))
            .and_then(|v| v.trim().parse::<u64>().ok())?;
        let pts = read_attr_or_elem(xml, "GCamera:MicroVideoPresentationTimestampUs")
            .or_else(|| read_attr_or_elem(xml, "MicroVideoPresentationTimestampUs"))
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0);

        return Some(MotionPhotoXmp {
            version: MotionPhotoVersion::LegacyMicroVideo,
            video_length: offset,
            presentation_timestamp_us: pts,
            video_mime: "video/mp4".to_string(),
        });
    }

    None
}

/// Build a valid Google Motion Photo v1 XMP packet.
pub fn build_motion_photo_xmp(
    image_mime: &str,
    video_len: u64,
    presentation_timestamp_us: i64,
) -> String {
    build_motion_photo_xmp_inner(image_mime, video_len, presentation_timestamp_us, false, None)
}

/// Build a Google Motion Photo v1 XMP packet, optionally preserving an Ultra HDR GainMap item.
pub fn build_motion_photo_xmp_with_gainmap(
    image_mime: &str,
    video_len: u64,
    presentation_timestamp_us: i64,
    gainmap_len: Option<u64>,
) -> String {
    build_motion_photo_xmp_inner(
        image_mime,
        video_len,
        presentation_timestamp_us,
        false,
        gainmap_len.filter(|&n| n > 0),
    )
}

/// Build a vivo-compatible Motion Photo v1 XMP packet including `VCamera` attributes.
pub fn build_vivo_motion_photo_xmp(
    image_mime: &str,
    video_len: u64,
    presentation_timestamp_us: i64,
) -> String {
    build_motion_photo_xmp_inner(image_mime, video_len, presentation_timestamp_us, true, None)
}

/// Build a vivo-compatible Motion Photo v1 XMP packet, optionally preserving an Ultra HDR GainMap item.
pub fn build_vivo_motion_photo_xmp_with_gainmap(
    image_mime: &str,
    video_len: u64,
    presentation_timestamp_us: i64,
    gainmap_len: Option<u64>,
) -> String {
    build_motion_photo_xmp_inner(
        image_mime,
        video_len,
        presentation_timestamp_us,
        true,
        gainmap_len.filter(|&n| n > 0),
    )
}

fn build_motion_photo_xmp_inner(
    image_mime: &str,
    video_len: u64,
    presentation_timestamp_us: i64,
    include_vivo: bool,
    gainmap_len: Option<u64>,
) -> String {
    let hdrgm_ns = if gainmap_len.is_some() {
        "\n    xmlns:hdrgm=\"http://ns.adobe.com/hdr-gain-map/1.0/\""
    } else {
        ""
    };
    let hdrgm_attr = if gainmap_len.is_some() {
        "\n    hdrgm:Version=\"1.0\""
    } else {
        ""
    };
    let vivo_ns = if include_vivo {
        "\n    xmlns:VCamera=\"http://ns.vivo.com/photos/1.0/camera/\""
    } else {
        ""
    };
    let vivo_attrs = if include_vivo {
        "\n    VCamera:VMotionPhotoVersion=\"1\"\n    VCamera:VMotionPhotoSource=\"1\"\n    VCamera:VMediaKitVersion=\"1.0.0.7\""
    } else {
        ""
    };
    let gainmap_item = match gainmap_len {
        Some(len) => format!(
            "\n     <rdf:li rdf:parseType=\"Resource\">\n      <Container:Item\n        Item:Mime=\"image/jpeg\"\n        Item:Semantic=\"GainMap\"\n        Item:Length=\"{len}\"\n        Item:Padding=\"0\"/>\n     </rdf:li>"
        ),
        None => String::new(),
    };
    format!(
        r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="livmo">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""{hdrgm_ns}
    xmlns:GCamera="http://ns.google.com/photos/1.0/camera/"
    xmlns:Container="http://ns.google.com/photos/1.0/container/"
    xmlns:Item="http://ns.google.com/photos/1.0/container/item/"{vivo_ns}{hdrgm_attr}
    GCamera:MotionPhoto="1"
    GCamera:MotionPhotoVersion="1"
    GCamera:MotionPhotoPresentationTimestampUs="{presentation_timestamp_us}"{vivo_attrs}>
   <Container:Directory>
    <rdf:Seq>
     <rdf:li rdf:parseType="Resource">
      <Container:Item
        Item:Mime="{image_mime}"
        Item:Semantic="Primary"
        Item:Length="0"
        Item:Padding="0"/>
     </rdf:li>{gainmap_item}
     <rdf:li rdf:parseType="Resource">
      <Container:Item
        Item:Mime="video/mp4"
        Item:Semantic="MotionPhoto"
        Item:Length="{video_len}"
        Item:Padding="0"/>
     </rdf:li>
    </rdf:Seq>
   </Container:Directory>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#
    )
}

/// Build an Ultra HDR GainMap-only XMP packet (used when converting a Motion Photo with GainMap to Apple Live Photo or Huawei).
pub fn build_gainmap_only_xmp(gainmap_len: u64) -> String {
    format!(
        r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="livmo">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/"
    xmlns:Container="http://ns.google.com/photos/1.0/container/"
    xmlns:Item="http://ns.google.com/photos/1.0/container/item/"
    hdrgm:Version="1.0">
   <Container:Directory>
    <rdf:Seq>
     <rdf:li rdf:parseType="Resource">
      <Container:Item
        Item:Mime="image/jpeg"
        Item:Semantic="Primary"
        Item:Length="0"
        Item:Padding="0"/>
     </rdf:li>
     <rdf:li rdf:parseType="Resource">
      <Container:Item
        Item:Mime="image/jpeg"
        Item:Semantic="GainMap"
        Item:Length="{gainmap_len}"
        Item:Padding="0"/>
     </rdf:li>
    </rdf:Seq>
   </Container:Directory>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#
    )
}

/// Strip Motion Photo and MicroVideo tags from an XMP packet.
///
/// Returns `None` if no meaningful metadata remains after stripping.
pub fn strip_motion_photo_xmp(xml: &str) -> Option<String> {
    let mut cleaned = xml.to_string();

    // Remove <Container:Directory>...</Container:Directory> block.
    cleaned = remove_element_block(&cleaned, "Container:Directory");

    // Remove GCamera / VCamera MotionPhoto / MicroVideo child elements if present.
    for tag in [
        "GCamera:MotionPhoto",
        "GCamera:MotionPhotoVersion",
        "GCamera:MotionPhotoPresentationTimestampUs",
        "GCamera:MicroVideo",
        "GCamera:MicroVideoVersion",
        "GCamera:MicroVideoOffset",
        "GCamera:MicroVideoPresentationTimestampUs",
        "VCamera:VMotionPhotoVersion",
        "VCamera:VMotionPhotoSource",
        "VCamera:VMediaKitVersion",
    ] {
        cleaned = remove_element_block(&cleaned, tag);
        cleaned = remove_attribute(&cleaned, tag);
    }

    // Remove namespace declarations only used for Container / Item / GCamera / VCamera if empty.
    for ns in ["xmlns:Container", "xmlns:Item", "xmlns:GCamera", "xmlns:VCamera"] {
        if !cleaned.contains(&format!("{}:", ns.trim_start_matches("xmlns:"))) {
            cleaned = remove_attribute(&cleaned, ns);
        }
    }

    if !has_remaining_xmp_content(&cleaned) {
        return None;
    }

    Some(cleaned)
}

fn parse_container_directory_video(xml: &str) -> Option<(u64, String)> {
    let dir_block = extract_element_block(xml, "Container:Directory")
        .or_else(|| extract_element_block(xml, "GContainer:Directory"))
        .unwrap_or(xml);

    // Inspect each <rdf:li ...>...</rdf:li> or <Container:Item .../> block.
    let mut chunks: Vec<&str> = Vec::new();
    let mut pos = 0;
    while let Some(idx) = dir_block[pos..].find("<rdf:li") {
        let start = pos + idx;
        if let Some(end_rel) = dir_block[start..].find("</rdf:li>") {
            let end = start + end_rel + "</rdf:li>".len();
            chunks.push(&dir_block[start..end]);
            pos = end;
        } else {
            break;
        }
    }

    if chunks.is_empty() {
        chunks.push(dir_block);
    }

    for chunk in chunks {
        let semantic = read_attr_or_elem(chunk, "Item:Semantic")
            .or_else(|| read_attr_or_elem(chunk, "GContainer:ItemSemantic"));
        let mime = read_attr_or_elem(chunk, "Item:Mime")
            .or_else(|| read_attr_or_elem(chunk, "GContainer:ItemMime"));

        let is_motion_item = semantic
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("MotionPhoto"))
            || (semantic.as_deref().is_none_or(|s| !s.eq_ignore_ascii_case("Primary"))
                && mime
                    .as_deref()
                    .is_some_and(|m| m.to_ascii_lowercase().starts_with("video/")));

        if is_motion_item
            && let Some(len) = read_attr_or_elem(chunk, "Item:Length")
                .or_else(|| read_attr_or_elem(chunk, "GContainer:ItemLength"))
                .and_then(|v| v.trim().parse::<u64>().ok())
                .filter(|&n| n > 0)
        {
            return Some((len, mime.unwrap_or_else(|| "video/mp4".to_string())));
        }
    }

    None
}

fn read_attr_or_elem(xml: &str, name: &str) -> Option<String> {
    read_xml_attr(xml, name).or_else(|| read_xml_elem(xml, name))
}

fn read_xml_attr(xml: &str, name: &str) -> Option<String> {
    let bytes = xml.as_bytes();
    let mut search_from = 0;
    while let Some(rel) = xml[search_from..].find(name) {
        let idx = search_from + rel;
        let before_ok = idx == 0
            || matches!(
                bytes[idx - 1],
                b' ' | b'\t' | b'\r' | b'\n' | b'<'
            );
        let after_idx = idx + name.len();
        if before_ok && after_idx < bytes.len() {
            let mut cursor = after_idx;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b'=' {
                cursor += 1;
                while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                if cursor < bytes.len() && (bytes[cursor] == b'"' || bytes[cursor] == b'\'') {
                    let quote = bytes[cursor];
                    let val_start = cursor + 1;
                    if let Some(val_end_rel) = xml[val_start..].find(quote as char) {
                        return Some(xml[val_start..val_start + val_end_rel].to_string());
                    }
                }
            }
        }
        search_from = idx + name.len();
    }
    None
}

fn read_xml_elem(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let start = xml.find(&open)?;
    let after_open = &xml[start + open.len()..];
    // Ensure tag boundary.
    let first = after_open.as_bytes().first().copied()?;
    if first != b'>' && !first.is_ascii_whitespace() {
        return None;
    }
    let gt = after_open.find('>')?;
    if gt > 0 && after_open.as_bytes()[gt - 1] == b'/' {
        return None;
    }
    let body_start = start + open.len() + gt + 1;
    let body_end_rel = xml[body_start..].find(&close)?;
    Some(xml[body_start..body_start + body_end_rel].trim().to_string())
}

fn extract_element_block<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = xml.find(&open)?;
    let end_rel = xml[start..].find(&close)?;
    Some(&xml[start..start + end_rel + close.len()])
}

fn remove_element_block(xml: &str, tag: &str) -> String {
    let mut out = xml.to_string();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    while let Some(start) = out.find(&open) {
        let after = start + open.len();
        let next_byte = out.as_bytes().get(after).copied();
        if !matches!(next_byte, Some(b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n')) {
            break;
        }
        if let Some(end_rel) = out[start..].find(&close) {
            let end = start + end_rel + close.len();
            out.replace_range(start..end, "");
        } else if let Some(self_close_rel) = out[start..].find("/>") {
            let end = start + self_close_rel + 2;
            out.replace_range(start..end, "");
        } else {
            break;
        }
    }
    out
}

fn remove_attribute(xml: &str, attr: &str) -> String {
    let mut out = xml.to_string();
    loop {
        let mut found = None;
        let bytes = out.as_bytes();
        let mut pos = 0;
        while let Some(rel) = out[pos..].find(attr) {
            let idx = pos + rel;
            let before_ok = idx > 0 && bytes[idx - 1].is_ascii_whitespace();
            let after_idx = idx + attr.len();
            if before_ok && after_idx < bytes.len() {
                let mut c = after_idx;
                while c < bytes.len() && bytes[c].is_ascii_whitespace() {
                    c += 1;
                }
                if c < bytes.len() && bytes[c] == b'=' {
                    c += 1;
                    while c < bytes.len() && bytes[c].is_ascii_whitespace() {
                        c += 1;
                    }
                    if c < bytes.len() && (bytes[c] == b'"' || bytes[c] == b'\'') {
                        let q = bytes[c] as char;
                        if let Some(q_end) = out[c + 1..].find(q) {
                            // Also eat leading whitespace before attr.
                            let mut lead = idx;
                            while lead > 0 && bytes[lead - 1].is_ascii_whitespace() {
                                lead -= 1;
                            }
                            found = Some((lead, c + 1 + q_end + 1));
                            break;
                        }
                    }
                }
            }
            pos = idx + attr.len();
        }
        if let Some((start, end)) = found {
            out.replace_range(start..end, "");
        } else {
            break;
        }
    }
    out
}

fn has_remaining_xmp_content(xml: &str) -> bool {
    // Check if any rdf:Description still has attributes other than rdf:about/xmlns:rdf,
    // or non-whitespace element content outside empty wrappers.
    let mut s = xml.to_string();
    // Strip xpacket processing instructions and comments.
    while let Some(start) = s.find("<?") {
        if let Some(end_rel) = s[start..].find("?>") {
            s.replace_range(start..start + end_rel + 2, "");
        } else {
            break;
        }
    }
    s = remove_attribute(&s, "rdf:about");
    s = remove_attribute(&s, "xmlns:rdf");
    s = remove_attribute(&s, "xmlns:x");
    s = remove_attribute(&s, "x:xmptk");

    // Remove wrapper tags.
    for tag in [
        "<x:xmpmeta",
        "</x:xmpmeta>",
        "<rdf:RDF",
        "</rdf:RDF>",
        "<rdf:Description",
        "</rdf:Description>",
        ">",
        "/>",
    ] {
        s = s.replace(tag, "");
    }
    !s.trim().is_empty()
}
