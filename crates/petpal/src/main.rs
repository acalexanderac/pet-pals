#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use petpal_core::{PetBundle, default_dawg_bundle, premul_to_straight_rgba};

fn dump_sheet_png(bundle: &PetBundle, out_path: &PathBuf) -> Result<(), String> {
    let file = std::fs::File::create(out_path).map_err(|e| e.to_string())?;
    let w = std::io::BufWriter::new(file);
    let mut enc = png::Encoder::new(w, bundle.atlas.width, bundle.atlas.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    let rgba = premul_to_straight_rgba(&bundle.atlas.pixels);
    writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Utility flag: `--dump-sheet <out.png>` writes the embedded 1x sprite sheet for visual inspection.
    if args.len() == 2 && args[0] == "--dump-sheet" {
        let dawg = default_dawg_bundle();
        if let Err(e) = dump_sheet_png(&dawg, &PathBuf::from(&args[1])) {
            eprintln!("Failed to dump sheet: {e}");
            std::process::exit(1);
        }
        return;
    }

    let cli_path = args.first().map(PathBuf::from);
    let initial_pet = cli_path
        .as_ref()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| PetBundle::load_bytes(&bytes).ok())
        .unwrap_or_else(default_dawg_bundle);

    #[cfg(windows)]
    {
        if let Err(e) = petpal_win::run(initial_pet, cli_path.as_deref()) {
            eprintln!("Pet Pals error: {e}");
            std::process::exit(1);
        }
    }
}
