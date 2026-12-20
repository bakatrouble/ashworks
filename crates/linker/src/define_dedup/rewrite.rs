//! `define_dedup::rewrite`: split from `define_dedup.rs`.
use std::collections::HashMap;

/// Re-emit one sprite template: placements rewritten through the
/// temp→final map (the encoder's id dictionary).
fn rewrite_sprite<'a>(
    sprite: &swf::Sprite<'a>,
    final_id: u16,
    final_of: &dyn Fn(u16) -> Result<u16, String>,
) -> Result<swf::Tag<'a>, String> {
    let mut inner = Vec::with_capacity(sprite.tags.len());
    for tag in &sprite.tags {
        match tag {
            swf::Tag::PlaceObject(place) => {
                let action = match place.action {
                    swf::PlaceObjectAction::Place(id) => {
                        swf::PlaceObjectAction::Place(final_of(id)?)
                    }
                    swf::PlaceObjectAction::Replace(id) => {
                        swf::PlaceObjectAction::Replace(final_of(id)?)
                    }
                    swf::PlaceObjectAction::Modify => swf::PlaceObjectAction::Modify,
                    swf::PlaceObjectAction::None => swf::PlaceObjectAction::None,
                };
                inner.push(swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
                    version: place.version,
                    action,
                    depth: place.depth,
                    matrix: place.matrix,
                    color_transform: place.color_transform,
                    ratio: place.ratio,
                    name: place.name,
                    clip_depth: place.clip_depth,
                    class_name: place.class_name,
                    filters: place.filters.clone(),
                    background_color: place.background_color,
                    blend_mode: place.blend_mode,
                    clip_actions: place.clip_actions.clone(),
                    has_image: place.has_image,
                    is_bitmap_cached: place.is_bitmap_cached,
                    is_visible: place.is_visible,
                    amf_data: place.amf_data,
                })));
            }
            // Structural tags copy through verbatim (the key ignores
            // them; emission keeps the sprite shape Java wrote).
            swf::Tag::ShowFrame => inner.push(swf::Tag::ShowFrame),
            swf::Tag::End => inner.push(swf::Tag::End),
            _ => return Err("non-place tag inside symbol sprite".to_string()),
        }
    }
    Ok(swf::Tag::DefineSprite(swf::Sprite {
        id: final_id,
        num_frames: sprite.num_frames,
        tags: inner,
    }))
}

/// Re-emit one template tag under its final id with all references
/// rewritten through the temp→final map (the encoder's id dictionary).
pub(super) fn rewrite_tag<'a>(
    tag: &swf::Tag<'a>,
    final_id: u16,
    map: &HashMap<u16, u16>,
) -> Result<swf::Tag<'a>, String> {
    let final_of = |temp: u16| {
        map.get(&temp)
            .copied()
            .ok_or_else(|| format!("reference to undefined tag {temp}"))
    };
    match tag {
        swf::Tag::DefineShape(shape) => {
            let mut out = shape.as_ref().clone();
            out.id = final_id;
            rewrite_shape_fills(&mut out.styles.fill_styles, &final_of)?;
            for rec in &mut out.shape {
                if let swf::ShapeRecord::StyleChange(s) = rec
                    && let Some(styles) = &mut s.new_styles
                {
                    rewrite_shape_fills(&mut styles.fill_styles, &final_of)?;
                }
            }
            Ok(swf::Tag::DefineShape(Box::new(out)))
        }
        swf::Tag::DefineSprite(sprite) => rewrite_sprite(sprite, final_id, &final_of),
        swf::Tag::DefineBitsJpeg2 { jpeg_data, .. } => {
            let payload: &[u8] = jpeg_data;
            Ok(swf::Tag::DefineBitsJpeg2 {
                id: final_id,
                jpeg_data: payload,
            })
        }
        swf::Tag::DefineBitsJpeg3(bits) => Ok(swf::Tag::DefineBitsJpeg3(swf::DefineBitsJpeg3 {
            id: final_id,
            version: bits.version,
            deblocking: bits.deblocking,
            data: bits.data,
            alpha_data: bits.alpha_data,
        })),
        swf::Tag::DefineBitsLossless(bits) => {
            Ok(swf::Tag::DefineBitsLossless(swf::DefineBitsLossless {
                id: final_id,
                version: bits.version,
                format: bits.format,
                width: bits.width,
                height: bits.height,
                data: bits.data,
            }))
        }
        swf::Tag::DefineBinaryData(data) => Ok(swf::Tag::DefineBinaryData(swf::DefineBinaryData {
            id: final_id,
            data: data.data,
        })),
        swf::Tag::DefineSound(sound) => Ok(swf::Tag::DefineSound(swf::Sound {
            id: final_id,
            format: sound.format.clone(),
            num_samples: sound.num_samples,
            data: sound.data,
        })),
        swf::Tag::DefineFont2(font) => Ok(swf::Tag::DefineFont2(Box::new(swf::Font {
            version: font.version,
            id: final_id,
            name: font.name,
            language: font.language,
            layout: font.layout.clone(),
            glyphs: font.glyphs.clone(),
            flags: font.flags,
        }))),
        swf::Tag::DefineFont4(font) => Ok(swf::Tag::DefineFont4(swf::Font4 {
            id: final_id,
            is_italic: font.is_italic,
            is_bold: font.is_bold,
            name: font.name,
            data: font.data,
        })),
        swf::Tag::DefineFontName {
            name,
            copyright_info,
            ..
        } => {
            let name: &swf::SwfStr = name;
            let copyright_info: &swf::SwfStr = copyright_info;
            Ok(swf::Tag::DefineFontName {
                id: final_id,
                name,
                copyright_info,
            })
        }
        other => {
            let name = format!("{other:?}");
            let name = name.split(['(', '{']).next().unwrap_or("?").trim();
            Err(format!("cannot rewrite tag {name}"))
        }
    }
}

fn rewrite_shape_fills(
    fills: &mut [swf::FillStyle],
    final_of: &dyn Fn(u16) -> Result<u16, String>,
) -> Result<(), String> {
    for fill in fills {
        if let swf::FillStyle::Bitmap { id, .. } = fill {
            *id = final_of(*id)?;
        }
    }
    Ok(())
}
