// SPDX-License-Identifier: LGPL-3.0-or-later
//! Header-field + tag-stub list parsing
//! (see `super` module doc for the split).

use std::sync::Arc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_header::{SwfHeader, decode_header};
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::swf_open_exception::SwfOpenException;
use crate::flash::tags::tag_stub::{TagStub, read_tag_stub};
use crate::flash::types::rect::Rect;

/// Parsed SWF header fields + unresolved tags
/// (Java `SWF` constructor sequence, stub form).
#[derive(Debug, Clone)]
pub struct SwfTagList {
    /// Decoded 8-byte header (Java `decodeHeader`).
    pub header: SwfHeader,
    /// Display rect (Java `displayRect`).
    pub display_rect: Rect,
    /// Frame rate (Java `frameRate`, UFIXED8).
    pub frame_rate: f32,
    /// Frame count (Java `frameCount`).
    pub frame_count: i32,
    /// Tags with any trailing End tag removed
    /// (Java constructor drops it into `hasEndTag`).
    pub tags: Vec<TagStub>,
    /// Whether a trailing End tag was present
    /// (Java `hasEndTag`).
    pub has_end_tag: bool,
}

/// Parses header fields and raw tag stubs from
/// decompressed SWF bytes (Java `SWF` constructor +
/// `readTagList(resolve=false)`): RECT, UFIXED8
/// frame rate, UI16 frame count, then stubs until
/// the stream ends or a read fails at EOF (Java
/// breaks the loop on EOF). End-of-stream during
/// the fixed header fields surfaces as
/// `SwfOpenException` carrying the end-of-stream
/// message (Java `IOException`).
pub fn parse_tag_list(data: &Arc<[u8]>) -> Result<SwfTagList, SwfOpenException> {
    let header = decode_header(data)?;
    let mut stream = SwfInputStream::new(data);
    stream.seek(8);
    let map_end = |end: EndOfStreamException| SwfOpenException::new(&end.message);
    let display_rect = stream.read_rect().map_err(map_end)?;
    let frame_rate = stream.read_ufixed8().map_err(map_end)?;
    let frame_count = stream.read_ui16().map_err(map_end)?;

    let mut tags: Vec<TagStub> = Vec::new();
    while stream.available() > 0 {
        match read_tag_stub(data, &mut stream) {
            Ok(stub) => tags.push(stub),
            Err(_) => break,
        }
    }
    let has_end_tag = tags.last().is_some_and(|stub| stub.tag.id == 0);
    if has_end_tag {
        tags.pop();
    }
    Ok(SwfTagList {
        header,
        display_rect,
        frame_rate,
        frame_count,
        tags,
        has_end_tag,
    })
}
