use larian::{*, vt::Vt};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = Pak::abrir(a[1].as_ref()).unwrap();
    let v = Vt::abrir(&p, &format!("Generated/Public/VirtualTextures/Albedo_Normal_Physical_{}.gts", &a[2][..1])).expect("gts");
    println!("{}", v.resumo());
    let mut t: Vec<_> = v.texturas().collect(); t.sort(); for x in t.iter().take(3) { println!("{x:?}"); }
    println!("{:?}", t.iter().find(|x| x.0 == a[2]));
    if let Some(d) = a.get(3) { for c in 0..3 { let Some(b) = v.tirar(&p, &a[2], a[4].parse().unwrap(), c) else { println!("camada {c}: nada"); continue };
        println!("camada {c}: {}x{} {:?} tipo {}", b.largura, b.altura, String::from_utf8_lossy(&b.fourcc), b.tipo);
        let (w, h) = (b.largura.next_multiple_of(4), b.altura.next_multiple_of(4)); let mut o = vec![0u8; w * h * 4];
        for (k, q) in b.dados.chunks_exact(16).enumerate() { let (x, y) = (k % (w / 4) * 4, k / (w / 4) * 4); let i = (y * w + x) * 4;
            if b.fourcc == *b"BC7 " || b.fourcc[..2] == *b"BC" && b.fourcc[2] == b'7' { bcdec_rs::bc7(q, &mut o[i..], w * 4) } else { bcdec_rs::bc3(q, &mut o[i..], w * 4) } }
        image::RgbaImage::from_raw(w as u32, h as u32, o).unwrap().save(format!("{d}-{c}.png")).unwrap(); } }
}
