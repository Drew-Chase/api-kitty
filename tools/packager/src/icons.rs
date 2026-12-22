use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use roxmltree::Node;

use crate::files;
use crate::project::APP_ID;

pub const PNG_SIZES: [u32; 8] = [16, 32, 48, 64, 128, 256, 512, 1024];
const ICO_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];
const ICNS_ENTRIES: [(&[u8; 4], u32); 10] = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic13", 256),
    (b"ic14", 512),
];
const TILE_SIDE: u32 = 24;
const FACE_SIDE: u32 = 16;

type Color = [u8; 4];

pub struct Grid {
    side: u32,
    pixels: Vec<Color>,
}

impl Grid {
    fn new(side: u32) -> Self {
        Self {
            side,
            pixels: vec![[0; 4]; (side * side) as usize],
        }
    }

    fn fill(&mut self, x: u32, y: u32, width: u32, height: u32, color: Color) {
        for row in y..(y + height).min(self.side) {
            for column in x..(x + width).min(self.side) {
                self.pixels[(row * self.side + column) as usize] = color;
            }
        }
    }

    fn scale(&self, size: u32) -> u32 {
        size / self.side
    }

    pub fn render(&self, size: u32) -> Vec<u8> {
        let scale = self.scale(size);
        let margin = (size - scale * self.side) / 2;
        let inside = margin..margin + scale * self.side;
        (0..size)
            .flat_map(|y| (0..size).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                if inside.contains(&x) && inside.contains(&y) {
                    let column = (x - margin) / scale;
                    let row = (y - margin) / scale;
                    self.pixels[(row * self.side + column) as usize]
                } else {
                    [0; 4]
                }
            })
            .collect()
    }
}

pub struct Artwork {
    tile: Grid,
    face: Grid,
}

impl Artwork {
    pub fn parse(svg: &str) -> Result<Self> {
        let document = roxmltree::Document::parse(svg).context("the icon is not valid SVG")?;
        let mut artwork = Self {
            tile: Grid::new(TILE_SIDE),
            face: Grid::new(FACE_SIDE),
        };
        for node in document.root_element().children().filter(Node::is_element) {
            match node.tag_name().name() {
                "rect" => artwork.tile.paint(node, (0, 0))?,
                "g" => {
                    let offset = translation(node)?;
                    for child in node.children().filter(Node::is_element) {
                        artwork.tile.paint(child, offset)?;
                        artwork.face.paint(child, (0, 0))?;
                    }
                }
                other => bail!("the icon renderer only draws rectangles, not <{other}>"),
            }
        }
        Ok(artwork)
    }

    pub fn grid_for(&self, size: u32) -> &Grid {
        let filled = |grid: &Grid| grid.scale(size) * grid.side;
        let tile_fills_most = filled(&self.tile) * 8 >= size * 7;
        if tile_fills_most || (filled(&self.tile) >= filled(&self.face)) {
            &self.tile
        } else {
            &self.face
        }
    }

    pub fn png(&self, size: u32) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.grid_for(size).render(size))?;
        writer.finish()?;
        Ok(bytes)
    }

    pub fn ico(&self) -> Result<Vec<u8>> {
        let images = ICO_SIZES
            .iter()
            .map(|&size| Ok((size, self.png(size)?)))
            .collect::<Result<Vec<_>>>()?;
        let mut bytes = vec![0, 0, 1, 0];
        bytes.extend((images.len() as u16).to_le_bytes());
        let mut offset = 6 + 16 * images.len() as u32;
        for (size, image) in &images {
            let side = u8::try_from(*size).unwrap_or(0);
            bytes.extend([side, side, 0, 0]);
            bytes.extend(1u16.to_le_bytes());
            bytes.extend(32u16.to_le_bytes());
            bytes.extend((image.len() as u32).to_le_bytes());
            bytes.extend(offset.to_le_bytes());
            offset += image.len() as u32;
        }
        bytes.extend(images.into_iter().flat_map(|(_, image)| image));
        Ok(bytes)
    }

    pub fn icns(&self) -> Result<Vec<u8>> {
        let mut entries = Vec::new();
        for (kind, size) in ICNS_ENTRIES {
            let image = self.png(size)?;
            entries.extend(kind);
            entries.extend((image.len() as u32 + 8).to_be_bytes());
            entries.extend(image);
        }
        let mut bytes = b"icns".to_vec();
        bytes.extend((entries.len() as u32 + 8).to_be_bytes());
        bytes.extend(entries);
        Ok(bytes)
    }
}

impl Grid {
    fn paint(&mut self, node: Node, (left, top): (u32, u32)) -> Result<()> {
        let attribute = |name: &str| {
            node.attribute(name)
                .with_context(|| format!("an icon rectangle has no {name}"))
        };
        let number = |name: &str| -> Result<u32> { Ok(attribute(name)?.parse()?) };
        let color = parse_color(attribute("fill")?)?;
        self.fill(
            left + number("x")?,
            top + number("y")?,
            number("width")?,
            number("height")?,
            color,
        );
        Ok(())
    }
}

fn translation(group: Node) -> Result<(u32, u32)> {
    let transform = group.attribute("transform").unwrap_or("translate(0 0)");
    let numbers = transform
        .strip_prefix("translate(")
        .and_then(|rest| rest.strip_suffix(')'))
        .with_context(|| format!("unsupported transform {transform}"))?;
    let mut parts = numbers.split([' ', ',']).filter(|part| !part.is_empty());
    let x = parts.next().context("translate has no x")?.parse()?;
    let y = parts.next().context("translate has no y")?.parse()?;
    Ok((x, y))
}

fn parse_color(text: &str) -> Result<Color> {
    let hex = text
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6)
        .with_context(|| format!("unsupported color {text}"))?;
    let [_, red, green, blue] = u32::from_str_radix(hex, 16)?.to_be_bytes();
    Ok([red, green, blue, 255])
}

fn load(source: &Path) -> Result<Artwork> {
    let svg = fs::read_to_string(source).with_context(|| format!("could not read {}", source.display()))?;
    Artwork::parse(&svg)
}

fn write(path: &Path, bytes: Vec<u8>) -> Result<()> {
    fs::write(path, bytes).with_context(|| format!("could not write {}", path.display()))
}

pub fn write_ico(source: &Path, ico: &Path) -> Result<()> {
    write(ico, load(source)?.ico()?)
}

pub fn write_icns(source: &Path, icns: &Path) -> Result<()> {
    write(icns, load(source)?.icns()?)
}

pub fn write_hicolor(source: &Path, share: &Path) -> Result<()> {
    let artwork = load(source)?;
    for size in PNG_SIZES.into_iter().filter(|&size| size <= 512) {
        let directory = share.join(format!("icons/hicolor/{size}x{size}/apps"));
        files::create_directory(&directory)?;
        write(&directory.join(format!("{APP_ID}.png")), artwork.png(size)?)?;
    }
    Ok(())
}

pub fn write_all(source: &Path, directory: &Path) -> Result<()> {
    let artwork = load(source)?;
    files::create_directory(directory)?;
    for size in PNG_SIZES {
        write(&directory.join(format!("{size}.png")), artwork.png(size)?)?;
    }
    write(&directory.join("api-kitten.ico"), artwork.ico()?)?;
    write(&directory.join("api-kitten.icns"), artwork.icns()?)
}

#[cfg(test)]
#[path = "../tests/icons.rs"]
mod tests;
