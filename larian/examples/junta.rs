//! `junta <saida.jpg> <altura> <imagem>…`: põe imagens lado a lado.
fn main() { let a: Vec<String> = std::env::args().collect(); let h: u32 = a[2].parse().unwrap(); let v: Vec<_> = a[3..].iter().map(|f| { let i = image::open(f).unwrap().to_rgb8(); let w = i.width() * h / i.height(); image::imageops::thumbnail(&i, w, h) }).collect();
    let mut o = image::RgbImage::new(v.iter().map(|i| i.width() + 6).sum(), h); let mut x = 0; for i in &v { image::imageops::replace(&mut o, i, x, 0); x += i.width() as i64 + 6; } o.save(&a[1]).unwrap(); }
