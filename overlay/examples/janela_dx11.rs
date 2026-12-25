//! Testa o overlay numa janela DirectX 11 própria, fora da tela e sem foco: `janela_dx11 <overlay.dll> <dados/overlay-x.json> <saida.png>`.
use hudhook::windows::core::{w, Interface, HSTRING};
use hudhook::windows::Win32::Foundation::*;
use hudhook::windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}};
use hudhook::windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use hudhook::windows::Win32::UI::WindowsAndMessaging::*;
use std::time::{Duration, Instant};
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
fn main() { unsafe {
    let a: Vec<String> = std::env::args().collect();
    std::env::set_var("TRACKER_OVERLAY", &a[2]); std::env::set_var("TRACKER_API", "dx11");
    let inst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("teste_dx11"), ..Default::default() });
    let h = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("teste_dx11"), w!("teste"), WS_POPUP, -9000, -9000, 1920, 1080, None, None, Some(inst), None).unwrap();
    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    let (mut sc, mut dev, mut ctx) = (None, None, None);
    let desc = DXGI_SWAP_CHAIN_DESC { BufferDesc: DXGI_MODE_DESC { Width: 1920, Height: 1080, Format: DXGI_FORMAT_R8G8B8A8_UNORM, ..Default::default() }, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 1, OutputWindow: h, Windowed: true.into(), SwapEffect: DXGI_SWAP_EFFECT_SEQUENTIAL, Flags: 0 };
    D3D11CreateDeviceAndSwapChain(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), None, D3D11_SDK_VERSION, Some(&desc), Some(&mut sc), Some(&mut dev), None, Some(&mut ctx)).unwrap();
    let (sc, dev, ctx) = (sc.unwrap(), dev.unwrap(), ctx.unwrap());
    let quadro = |c: [f32; 4]| { let t: ID3D11Texture2D = sc.GetBuffer(0).unwrap(); let mut v = None; dev.CreateRenderTargetView(&t, None, Some(&mut v)).unwrap(); ctx.OMSetRenderTargets(Some(&[v.clone()]), None); ctx.ClearRenderTargetView(v.as_ref().unwrap(), &c);
        let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } sc.Present(0, DXGI_PRESENT(0)).ok().unwrap(); };
    let (t0, mut n0) = (Instant::now(), 0); while t0.elapsed() < Duration::from_secs(1) { quadro([0.1, 0.25, 0.15, 1.]); n0 += 1; }
    LoadLibraryW(&HSTRING::from(a[1].as_str())).unwrap();
    let (t, mut n, mut pior) = (Instant::now(), 0, Duration::ZERO);
    let mut mudou = false;
    while t.elapsed() < Duration::from_secs(7) {
        let q = Instant::now(); quadro([0.1, 0.25, 0.15, 1.]); n += 1; if t.elapsed() > Duration::from_secs(3) { pior = pior.max(q.elapsed()); }
        // O jogo troca o tamanho da imagem ao mudar a resolução.
        if !mudou && t.elapsed() > Duration::from_secs(4) { mudou = true; ctx.OMSetRenderTargets(None, None); ctx.Flush(); for (l, a) in [(1600, 900), (1920, 1080)] { sc.ResizeBuffers(1, l, a, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).unwrap(); quadro([0.1, 0.25, 0.15, 1.]); ctx.OMSetRenderTargets(None, None); ctx.Flush(); } }
    }
    let tx: ID3D11Texture2D = sc.GetBuffer(0).unwrap();
    let mut d = D3D11_TEXTURE2D_DESC::default(); tx.GetDesc(&mut d);
    d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32; d.MiscFlags = 0;
    let mut c = None; dev.CreateTexture2D(&d, None, Some(&mut c)).unwrap(); let c = c.unwrap();
    let r: ID3D11Resource = c.cast().unwrap(); ctx.CopyResource(&r, &tx.cast::<ID3D11Resource>().unwrap());
    let mut m = D3D11_MAPPED_SUBRESOURCE::default(); ctx.Map(&r, 0, D3D11_MAP_READ, 0, Some(&mut m)).unwrap();
    let mut b = vec![]; for y in 0..d.Height as usize { b.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), d.Width as usize * 4)); } b.chunks_mut(4).for_each(|p| p[3] = 255);
    let mut e = png::Encoder::new(std::fs::File::create(&a[3]).unwrap(), d.Width, d.Height); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); e.write_header().unwrap().write_image_data(&b).unwrap();
    println!("sem overlay: {n0} por segundo; com: {} por segundo; pior quadro depois de pronto: {pior:?}", n / 7);
    std::process::exit(0);
} }
