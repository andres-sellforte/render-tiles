// src/main.rs
use pmtiles::PMTilesReader;
use std::path::Path;
use tiny_skia::*;

const ZOOM_MIN: u8 = 0;
const ZOOM_MAX: u8 = 14;
const TILE_SIZE: u32 = 512;

struct BBox {
    min_lon: f64,
    max_lon: f64,
    min_lat: f64,
    max_lat: f64,
}

fn tile_range(z: u8, bbox: &BBox) -> (u32, u32, u32, u32) {
    let n = (2u32).pow(z as u32) as f64;
    let x_min = ((bbox.min_lon + 180.0) / 360.0 * n) as u32;
    let x_max = ((bbox.max_lon + 180.0) / 360.0 * n) as u32;
    let lat_to_y = |lat: f64| {
        let lat_r = lat.to_radians();
        ((1.0 - (lat_r.tan() + 1.0 / lat_r.cos()).ln() / std::f64::consts::PI) / 2.0 * n) as u32
    };
    (x_min, x_max, lat_to_y(bbox.max_lat), lat_to_y(bbox.min_lat))
}

async fn render_tile(reader: &PMTilesReader, z: u8, x: u32, y: u32) -> anyhow::Result<()> {
    let out_path = format!("./tiles/{}/{}/{}.png", z, x, y);
    if Path::new(&out_path).exists() {
        return Ok(());
    }
    std::fs::create_dir_all(format!("./tiles/{}/{}", z, x))?;

    // fetch raw MVT bytes from pmtiles
    let tile_data = reader.get_tile(z, x, y).await?;

    // decode MVT and rasterize with tiny-skia
    let mut pixmap = Pixmap::new(TILE_SIZE, TILE_SIZE).unwrap();
    pixmap.fill(Color::from_rgba8(26, 26, 46, 255)); // background

    if let Some(data) = tile_data {
        let tile = mvt::Tile::decode(data.as_slice())?;
        for layer in tile.layers {
            match layer.name.as_str() {
                "water" => draw_polygons(&mut pixmap, &layer, Color::from_rgba8(22, 33, 62, 255)),
                "roads" => draw_lines(&mut pixmap, &layer, Color::from_rgba8(233, 69, 96, 255)),
                "buildings" => {
                    draw_polygons(&mut pixmap, &layer, Color::from_rgba8(83, 52, 131, 255))
                }
                _ => {}
            }
        }
    }

    pixmap.save_png(&out_path)?;
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let reader = PMTilesReader::new_with_path("./helsinki.pmtiles").await?;
    let bbox = BBox {
        min_lon: 24.7,
        max_lon: 25.3,
        min_lat: 60.0,
        max_lat: 60.4,
    };

    for z in ZOOM_MIN..=ZOOM_MAX {
        let (x_min, x_max, y_min, y_max) = tile_range(z, &bbox);
        let total = (x_max - x_min + 1) * (y_max - y_min + 1);
        println!("Zoom {z}: rendering {total} tiles");
        for x in x_min..=x_max {
            for y in y_min..=y_max {
                render_tile(&reader, z, x, y).await?;
            }
        }
    }

    println!("Done. Run: pmtiles convert ./tiles helsinki_raster.pmtiles");
    Ok(())
}
