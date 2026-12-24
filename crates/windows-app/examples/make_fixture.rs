//! Генератор синтетического древа `.at5` с настоящими картинками для проверки GUI.
//!
//! Запуск из корня репозитория:
//!   cargo run -p family-tree-windows --example make_fixture -- <папка>

use image::{Rgb, RgbImage};
use std::path::PathBuf;

fn main() {
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .expect("укажите папку для фикстуры");
    let db_path = at5::fixture::build(&dir);
    let files = dir.join("TestTree.files");

    let colors: [(&str, [u8; 3]); 9] = [
        ("ivan.jpg", [70, 90, 130]),
        ("anna.jpg", [150, 70, 100]),
        ("pyotr.jpg", [90, 120, 80]),
        ("maria.jpg", [160, 120, 60]),
        ("olga.jpg", [120, 80, 150]),
        ("sergey.jpg", [60, 130, 140]),
        ("elena.jpg", [170, 90, 120]),
        ("dmitry.jpg", [80, 110, 70]),
        ("anna2.jpg", [130, 100, 170]),
    ];
    for (i, (name, base)) in colors.iter().enumerate() {
        let mut img = RgbImage::new(480, 600);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let dx = x as i32 - 240;
            let dy = y as i32 - 300;
            let r2 = dx * dx + dy * dy;
            let mut c = Rgb([base[0], base[1], base[2]]);
            if r2 < 4900 {
                c = Rgb([230, 200, 175]); // лицо
            } else if y > 380 && (x as i32 - 240).abs() < 140 {
                c = Rgb([
                    (base[0] as u16 * 3 / 4) as u8,
                    (base[1] as u16 * 3 / 4) as u8,
                    (base[2] as u16 * 3 / 4) as u8,
                ]); // плечи
            }
            if y < 40 + i as u32 * 4 {
                c = Rgb([255, 255, 255]); // полоса-метка, различает версии
            } else if r2 >= 4900 && r2 < 8100 {
                c = Rgb([((c[0] as f32 * 1.25) as u8).min(255), ((c[1] as f32 * 1.25) as u8).min(255), ((c[2] as f32 * 1.25) as u8).min(255)]);
            }
            *px = c;
        }
        img.save(files.join(name)).unwrap();
    }
    println!("fixture: {}
  db: {}
  files: {}", dir.display(), db_path.display(), files.display());
}
