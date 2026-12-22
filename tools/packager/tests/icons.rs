use super::*;

const SOURCE: &str = include_str!("../../../.design/assets/logo/app-icon.svg");

fn artwork() -> Artwork {
    Artwork::parse(SOURCE).unwrap()
}

fn decode(data: &[u8]) -> (u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(data)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(info.width, info.height);
    (info.width, pixels)
}

#[test]
fn every_size_is_drawn_with_whole_pixels() {
    let artwork = artwork();
    for size in PNG_SIZES {
        let grid = artwork.grid_for(size);
        let scale = grid.scale(size);
        let margin = (size - scale * grid.side) / 2;
        let pixels = grid.render(size);
        let pixel = |x: u32, y: u32| &pixels[((y * size + x) * 4) as usize..][..4];
        for y in 0..grid.side * scale {
            for x in 0..grid.side * scale {
                let block_x = margin + x / scale * scale;
                let block_y = margin + y / scale * scale;
                assert_eq!(pixel(margin + x, margin + y), pixel(block_x, block_y));
            }
        }
    }
}

#[test]
fn small_sizes_use_the_face_and_large_sizes_the_tile() {
    let artwork = artwork();
    for size in [16, 32, 64] {
        assert_eq!(artwork.grid_for(size).side, FACE_SIDE, "{size}");
    }
    for size in [48, 128, 256, 512, 1024] {
        assert_eq!(artwork.grid_for(size).side, TILE_SIDE, "{size}");
    }
}

#[test]
fn the_png_keeps_the_colors_and_transparent_corners() {
    let (side, pixels) = decode(&artwork().png(48).unwrap());
    assert_eq!(side, 48);
    assert_eq!(pixels[3], 0);
    let top_edge = &pixels[24 * 4..][..4];
    assert_eq!(top_edge, [0x2e, 0xd3, 0xb7, 255]);
}

#[test]
fn the_ico_lists_every_image_at_its_offset() {
    let ico = artwork().ico().unwrap();
    assert_eq!(u16::from_le_bytes([ico[4], ico[5]]) as usize, ICO_SIZES.len());
    for (index, size) in ICO_SIZES.iter().enumerate() {
        let entry = &ico[6 + 16 * index..][..16];
        let length = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        assert_eq!(decode(&ico[offset..offset + length]).0, *size);
    }
}

#[test]
fn the_icns_declares_its_own_length_and_entries() {
    let icns = artwork().icns().unwrap();
    assert_eq!(&icns[..4], b"icns");
    assert_eq!(u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize, icns.len());
    let mut offset = 8;
    for (kind, size) in ICNS_ENTRIES {
        assert_eq!(&icns[offset..offset + 4], kind);
        let length = u32::from_be_bytes(icns[offset + 4..offset + 8].try_into().unwrap()) as usize;
        assert_eq!(decode(&icns[offset + 8..offset + length]).0, size);
        offset += length;
    }
    assert_eq!(offset, icns.len());
}

#[test]
fn refuses_shapes_it_cannot_draw() {
    assert!(Artwork::parse("<svg><circle/></svg>").is_err());
}
