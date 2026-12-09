//! PNG `iTXt` XMP 메타데이터 삽입기(CC-BY 저작자/라이선스/변형 내역 기록).

/// PNG 파일에 XMP `iTXt` 청크(`XML:com.adobe.xmp`)를 삽입한다.
/// 유효한 PNG가 아니거나 `IHDR` 직후 경계를 찾을 수 없으면 원본 바이트를 그대로 돌려준다.
pub fn inject_png_xmp(png_bytes: &[u8], attribution_summary: &str) -> Vec<u8> {
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if png_bytes.len() < 33 || !png_bytes.starts_with(PNG_SIG) {
        return png_bytes.to_vec();
    }
    let summary = attribution_summary.trim();
    if summary.is_empty() {
        return png_bytes.to_vec();
    }

    // IHDR 청크 길이(8..12) + "IHDR"(12..16) + data + CRC(4B) = 8 + 4 + 4 + ihdr_len + 4
    let ihdr_len = u32::from_be_bytes([png_bytes[8], png_bytes[9], png_bytes[10], png_bytes[11]]) as usize;
    if &png_bytes[12..16] != b"IHDR" {
        return png_bytes.to_vec();
    }
    let insert_at = 8 + 4 + 4 + ihdr_len + 4;
    if insert_at > png_bytes.len() {
        return png_bytes.to_vec();
    }

    let xmp_xml = build_xmp_xml(summary);
    let mut chunk_data = Vec::with_capacity(32 + xmp_xml.len());
    chunk_data.extend_from_slice(b"XML:com.adobe.xmp");
    chunk_data.push(0); // keyword NUL
    chunk_data.push(0); // compression_flag = 0 (uncompressed)
    chunk_data.push(0); // compression_method = 0
    chunk_data.push(0); // language_tag NUL
    chunk_data.push(0); // translated_keyword NUL
    chunk_data.extend_from_slice(xmp_xml.as_bytes());

    let mut out = Vec::with_capacity(png_bytes.len() + 12 + chunk_data.len());
    out.extend_from_slice(&png_bytes[..insert_at]);
    out.extend_from_slice(&(chunk_data.len() as u32).to_be_bytes());
    out.extend_from_slice(b"iTXt");
    out.extend_from_slice(&chunk_data);
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(b"iTXt");
    hasher.update(&chunk_data);
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
    out.extend_from_slice(&png_bytes[insert_at..]);
    out
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

fn build_xmp_xml(summary: &str) -> String {
    let safe = xml_escape(summary);
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xmpRights=\"http://ns.adobe.com/xap/1.0/rights/\">\
<dc:rights><rdf:Alt><rdf:li xml:lang=\"x-default\">{safe}</rdf:li></rdf:Alt></dc:rights>\
<xmpRights:UsageTerms><rdf:Alt><rdf:li xml:lang=\"x-default\">CC-BY Element Attribution: {safe}</rdf:li></rdf:Alt></xmpRights:UsageTerms>\
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_png() -> Vec<u8> {
        let mut buf = Vec::new();
        let mut encoder = png::Encoder::new(&mut buf, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        writer.write_image_data(&[255; 2 * 2 * 4]).expect("png data");
        drop(writer);
        buf
    }

    #[test]
    fn png_itxt_xmp_삽입_및_crc32_무결성과_이중_디코딩을_검증한다() {
        let base = minimal_png();
        let injected = inject_png_xmp(&base, "Creator <test> & CC-BY 4.0");
        assert!(injected.len() > base.len());

        // 1. iTXt 청크 CRC32 수동 검증
        let ihdr_len = u32::from_be_bytes([injected[8], injected[9], injected[10], injected[11]]) as usize;
        let itxt_pos = 8 + 4 + 4 + ihdr_len + 4;
        let itxt_len = u32::from_be_bytes([injected[itxt_pos], injected[itxt_pos + 1], injected[itxt_pos + 2], injected[itxt_pos + 3]]) as usize;
        assert_eq!(&injected[itxt_pos + 4..itxt_pos + 8], b"iTXt");
        let payload = &injected[itxt_pos + 8..itxt_pos + 8 + itxt_len];
        let stored_crc = u32::from_be_bytes([
            injected[itxt_pos + 8 + itxt_len],
            injected[itxt_pos + 9 + itxt_len],
            injected[itxt_pos + 10 + itxt_len],
            injected[itxt_pos + 11 + itxt_len],
        ]);
        let mut hasher = crc32fast::Hasher::new();
        hasher.update(b"iTXt");
        hasher.update(payload);
        assert_eq!(hasher.finalize(), stored_crc);

        let payload_str = String::from_utf8_lossy(payload);
        assert!(payload_str.contains("XML:com.adobe.xmp"));
        assert!(payload_str.contains("Creator &lt;test&gt; &amp; CC-BY 4.0"));

        // 2. png 크레이트 표준 디코더 라운드트립
        let decoder = png::Decoder::new(std::io::Cursor::new(&injected));
        let mut reader = decoder.read_info().expect("valid png after xmp inject");
        let mut px = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut px).expect("decode png frame");
        assert_eq!((info.width, info.height), (2, 2));
    }
}
