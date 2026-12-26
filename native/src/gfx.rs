//! Drawing with Direct2D on the CPU rasteriser (WARP): about 25 MB, where a graphics-card device takes 70.
use std::{collections::HashMap, path::PathBuf};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectComposition::*, DirectWrite::*, Dxgi::{Common::*, *}, Imaging::*}, System::Com::*}};
use windows_numerics::{Matrix3x2, Vector2};

/// 0xRRGGBBAA
pub type Color = u32;
pub fn alpha(c: Color, a: f32) -> Color { (c & 0xffff_ff00) | ((c & 0xff) as f32 * a.clamp(0.0, 1.0)).round() as u32 }
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    [24, 16, 8, 0].iter().fold(0, |o, s| { let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32); o | ((x + (y - x) * t).round() as u32) << s })
}
fn cf(c: Color) -> D2D1_COLOR_F { let f = |s: u32| (c >> s & 255) as f32 / 255.0; D2D1_COLOR_F { r: f(24), g: f(16), b: f(8), a: f(0) } }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
impl Rect {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn cx(&self) -> f32 { self.x + self.w / 2.0 }
    pub fn cy(&self) -> f32 { self.y + self.h / 2.0 }
    pub fn has(&self, p: (f32, f32)) -> bool { p.0 >= self.x && p.0 < self.right() && p.1 >= self.y && p.1 < self.bottom() }
    pub fn inset(&self, d: f32) -> Rect { rect(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d) }
    pub fn shift(&self, x: f32, y: f32) -> Rect { rect(self.x + x, self.y + y, self.w, self.h) }
    pub fn scaled(&self, sx: f32, sy: f32) -> Rect { rect(self.cx() - self.w * sx / 2.0, self.cy() - self.h * sy / 2.0, self.w * sx, self.h * sy) }
    pub fn intersect(&self, o: Rect) -> Rect { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); rect(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0)) }
    /// Cut `w` off the right side.
    pub fn take_right(&mut self, w: f32) -> Rect { self.w -= w; rect(self.x + self.w, self.y, w, self.h) }
    fn d2d(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() } }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align { Left, Center, Right }
#[derive(Clone, Copy)]
pub struct Text { pub size: f32, pub weight: i32, pub color: Color, pub align: Align, pub wrap: bool, pub shadow: Color }
impl Text {
    pub const fn new(size: f32, color: Color) -> Text { Text { size, weight: 400, color, align: Align::Left, wrap: false, shadow: 0 } }
    pub const fn bold(mut self) -> Text { self.weight = 600; self }
    pub const fn align(mut self, a: Align) -> Text { self.align = a; self }
    pub const fn center(self) -> Text { self.align(Align::Center) }
    pub const fn right(self) -> Text { self.align(Align::Right) }
    pub const fn wrap(mut self) -> Text { self.wrap = true; self }
    pub const fn color(mut self, c: Color) -> Text { self.color = c; self }
    pub const fn shadow(mut self, c: Color) -> Text { self.shadow = c; self }
}
#[derive(PartialEq, Eq, Hash)]
struct TextKey { text: String, size: u32, weight: i32, width: u32, flags: u8 }
struct Cached { layout: IDWriteTextLayout, w: f32, h: f32, used: u32 }

pub struct Gfx {
    d3d: ID3D11Device,
    d2: ID2D1Factory1,
    pub dc: ID2D1DeviceContext,
    dw: IDWriteFactory5,
    wic: IWICImagingFactory,
    brush: ID2D1SolidColorBrush,
    texts: HashMap<TextKey, Cached>,
    images: HashMap<String, Option<ID2D1Bitmap1>>,
    paths: HashMap<&'static str, ID2D1PathGeometry1>,
    round_cap: ID2D1StrokeStyle1,
    mc_font: Option<IDWriteFontCollection1>,
    pub mc: bool, // Minecraft font and pixel snapping
    pub icons: PathBuf,
    frame: u32,
    clips: usize,
    walls: Vec<Wall>, // one per window size, newest last
    grab: Option<(ID2D1Bitmap1, (u32, u32))>,
    lens: Option<(ID2D1Bitmap1, (u32, u32))>,
}
struct Wall { size: (u32, u32), sharp: ID2D1Bitmap1, soft: ID2D1Bitmap1 }

/// One window's back buffer.
pub struct Surface { swap: IDXGISwapChain1, target: Option<ID2D1Bitmap1>, _comp: Option<(IDCompositionDevice, IDCompositionTarget, IDCompositionVisual)>, pub scale: f32, pub size: (u32, u32), clear: bool }

const PM: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
fn props(dpi: f32, opt: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 { D2D1_BITMAP_PROPERTIES1 { pixelFormat: PM, dpiX: dpi, dpiY: dpi, bitmapOptions: opt, ..Default::default() } }

impl Gfx {
    pub fn new(icons: PathBuf) -> Result<Gfx> {
        unsafe {
            let mut dev = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED, None, D3D11_SDK_VERSION, Some(&mut dev), None, None)?;
            let d3d: ID3D11Device = dev.unwrap();
            let d2: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dc = d2.CreateDevice(&d3d.cast::<IDXGIDevice>()?)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let round_cap = d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 4.0, ..Default::default() }, None)?;
            Ok(Gfx {
                brush: dc.CreateSolidColorBrush(&cf(0xffffffff), None)?, dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                d3d, d2, dc, round_cap, texts: HashMap::new(), images: HashMap::new(), paths: HashMap::new(), mc_font: None, mc: false, icons, frame: 0, clips: 0, walls: vec![], grab: None, lens: None,
            })
        }
    }

    // ---------- windows ----------
    /// `see_through`: the window shows what is behind it wherever the frame is transparent.
    pub fn surface(&self, hwnd: HWND, size: (u32, u32), scale: f32, see_through: bool) -> Result<Surface> {
        unsafe {
            let f: IDXGIFactory2 = self.d3d.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let d = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0.max(1), Height: size.1.max(1), Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: if see_through { DXGI_ALPHA_MODE_PREMULTIPLIED } else { DXGI_ALPHA_MODE_IGNORE }, ..Default::default()
            };
            let (swap, comp) = if see_through {
                let swap = f.CreateSwapChainForComposition(&self.d3d, &d, None)?;
                let dev: IDCompositionDevice = DCompositionCreateDevice(&self.d3d.cast::<IDXGIDevice>()?)?;
                let (target, visual) = (dev.CreateTargetForHwnd(hwnd, true)?, dev.CreateVisual()?);
                visual.SetContent(&swap)?;
                target.SetRoot(&visual)?;
                dev.Commit()?;
                (swap, Some((dev, target, visual)))
            } else { (f.CreateSwapChainForHwnd(&self.d3d, hwnd, &d, None, None)?, None) };
            Ok(Surface { swap, target: None, _comp: comp, scale, size, clear: see_through })
        }
    }
    pub fn resize(&self, s: &mut Surface, size: (u32, u32), scale: f32) -> Result<()> {
        if size.0 == 0 || size.1 == 0 || (s.size == size && s.scale == scale) { return Ok(()); }
        s.target = None;
        unsafe { self.dc.SetTarget(None); s.swap.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?; }
        (s.size, s.scale) = (size, scale);
        Ok(())
    }
    pub fn begin(&mut self, s: &mut Surface, bg: Color) -> Result<()> {
        unsafe {
            if s.target.is_none() {
                let back: IDXGISurface = s.swap.GetBuffer(0)?;
                let mut p = props(96.0 * s.scale, D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW);
                if !s.clear { p.pixelFormat.alphaMode = D2D1_ALPHA_MODE_IGNORE; }
                s.target = Some(self.dc.CreateBitmapFromDxgiSurface(&back, Some(&p))?);
            }
            self.dc.SetTarget(s.target.as_ref().unwrap());
            self.dc.SetDpi(96.0 * s.scale, 96.0 * s.scale);
            self.dc.BeginDraw();
            self.dc.SetTransform(&Matrix3x2::identity());
            self.dc.Clear(Some(&cf(bg)));
            // ClearType needs an opaque background
            self.dc.SetTextAntialiasMode(if self.mc { D2D1_TEXT_ANTIALIAS_MODE_ALIASED } else if s.clear { D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE } else { D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE });
        }
        self.frame += 1;
        Ok(())
    }
    /// Show the frame. Returns false while nobody can see the window.
    pub fn end(&mut self, s: &Surface, vsync: u32) -> Result<bool> {
        unsafe {
            while self.clips > 0 { self.unclip(); }
            self.dc.EndDraw(None, None)?;
            self.dc.SetTarget(None);
            let r = s.swap.Present(vsync, DXGI_PRESENT(0));
            r.ok()?;
            if self.frame % 240 == 0 { let f = self.frame; self.texts.retain(|_, t| f - t.used < 240); }
            Ok(r != DXGI_STATUS_OCCLUDED)
        }
    }
    /// Throw away everything that can be made again.
    pub fn forget(&mut self) { self.texts.clear(); self.images.clear(); self.walls.clear(); self.grab = None; self.lens = None; }

    // ---------- shapes ----------
    fn ink(&self, c: Color) -> &ID2D1SolidColorBrush { unsafe { self.brush.SetColor(&cf(c)); } &self.brush }
    pub fn fill(&self, r: Rect, c: Color) { if c & 255 != 0 { unsafe { self.dc.FillRectangle(&r.d2d(), self.ink(c)); } } }
    pub fn round(&self, r: Rect, rad: f32, c: Color) {
        if rad <= 0.0 || self.mc { return self.fill(r, c); }
        if c & 255 != 0 { unsafe { self.dc.FillRoundedRectangle(&rr(r, rad), self.ink(c)); } }
    }
    pub fn stroke(&self, r: Rect, rad: f32, width: f32, c: Color) {
        if c & 255 == 0 { return; }
        let r = r.inset(width / 2.0);
        unsafe { if rad <= 0.0 || self.mc { self.dc.DrawRectangle(&r.d2d(), self.ink(c), width, None) } else { self.dc.DrawRoundedRectangle(&rr(r, rad - width / 2.0), self.ink(c), width, None) } }
    }
    pub fn line(&self, a: (f32, f32), b: (f32, f32), width: f32, c: Color) { unsafe { self.dc.DrawLine(Vector2 { X: a.0, Y: a.1 }, Vector2 { X: b.0, Y: b.1 }, self.ink(c), width, &self.round_cap); } }
    pub fn circle(&self, x: f32, y: f32, r: f32, c: Color) { unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: r, radiusY: r }, self.ink(c)); } }
    pub fn gradient(&self, r: Rect, rad: f32, from: (f32, f32), to: (f32, f32), stops: &[(f32, Color)]) {
        unsafe {
            let Ok(st) = self.stops(stops) else { return };
            let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: from.0, Y: from.1 }, endPoint: Vector2 { X: to.0, Y: to.1 } };
            if let Ok(b) = self.dc.CreateLinearGradientBrush(&p, None, &st) { self.dc.FillRoundedRectangle(&rr(r, if self.mc { 0.0 } else { rad }), &b); }
        }
    }
    unsafe fn stops(&self, s: &[(f32, Color)]) -> Result<ID2D1GradientStopCollection> {
        let v: Vec<_> = s.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: cf(*c) }).collect();
        self.dc.cast::<ID2D1RenderTarget>()?.CreateGradientStopCollection(&v, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
    }
    /// Soft shadow under floating things: a few translucent outlines, cheaper than a blur.
    pub fn shadow(&self, r: Rect, rad: f32, strength: f32) {
        if self.mc { return; }
        for i in (1..=7).rev() { let d = i as f32 * 2.5; self.round(rect(r.x - d, r.y - d + 8.0, r.w + 2.0 * d, r.h + 2.0 * d), rad + d, alpha(0x000000ff, strength * 0.035)); }
    }
    pub fn clip(&mut self, r: Rect) { unsafe { self.dc.PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_ALIASED); } self.clips += 1; }
    pub fn unclip(&mut self) { if self.clips > 0 { unsafe { self.dc.PopAxisAlignedClip(); } self.clips -= 1; } }
    /// Run `f` with everything it draws faded and scaled around a point.
    pub fn layer(&mut self, opacity: f32, scale: (f32, f32), around: (f32, f32), f: impl FnOnce(&mut Gfx)) {
        unsafe {
            let mut old = Matrix3x2::identity();
            self.dc.GetTransform(&mut old);
            let m = Matrix3x2 { M11: scale.0, M12: 0.0, M21: 0.0, M22: scale.1, M31: around.0 * (1.0 - scale.0), M32: around.1 * (1.0 - scale.1) };
            self.dc.SetTransform(&(m * old));
            let fade = opacity < 0.995;
            if fade { self.dc.PushLayer(&D2D1_LAYER_PARAMETERS1 { contentBounds: INFINITE, opacity, maskTransform: Matrix3x2::identity(), ..Default::default() }, None); }
            f(self);
            if fade { self.dc.PopLayer(); }
            self.dc.SetTransform(&old);
        }
    }
    fn masked(&self, g: &ID2D1Geometry, f: impl FnOnce()) {
        unsafe {
            self.dc.PushLayer(&D2D1_LAYER_PARAMETERS1 { contentBounds: INFINITE, geometricMask: std::mem::ManuallyDrop::new(Some(g.clone())), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: 1.0, ..Default::default() }, None);
            f();
            self.dc.PopLayer();
        }
    }

    // ---------- line icons ----------
    /// `d` is an SVG path on a 24 × 24 grid.
    pub fn icon(&mut self, d: &'static str, r: Rect, c: Color, turn: f32) {
        if !self.paths.contains_key(d) { if let Ok(p) = unsafe { svg(&self.d2, d) } { self.paths.insert(d, p); } }
        let Some(p) = self.paths.get(d) else { return };
        unsafe {
            let mut old = Matrix3x2::identity();
            self.dc.GetTransform(&mut old);
            let (s, (sin, cos)) = (r.w / 24.0, turn.to_radians().sin_cos());
            let (a, b) = (cos * s, sin * s);
            let m = Matrix3x2 { M11: a, M12: b, M21: -b, M22: a, M31: r.cx() - 12.0 * a + 12.0 * b, M32: r.cy() - 12.0 * b - 12.0 * a };
            self.dc.SetTransform(&(m * old));
            self.dc.DrawGeometry(p, self.ink(c), 2.0, &self.round_cap);
            self.dc.SetTransform(&old);
        }
    }

    // ---------- pictures ----------
    fn bitmap(&mut self, name: &str) -> Option<ID2D1Bitmap1> {
        if let Some(b) = self.images.get(name) { return b.clone(); }
        let b = unsafe { self.load(name).ok() };
        self.images.insert(name.into(), b.clone());
        b
    }
    unsafe fn load(&self, name: &str) -> Result<ID2D1Bitmap1> {
        let d = if name == "logo" {
            let s = self.wic.CreateStream()?;
            s.InitializeFromMemory(LOGO)?;
            self.wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?
        } else { self.wic.CreateDecoderFromFilename(&HSTRING::from(self.icons.join(format!("{name}.png")).as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)? };
        let c = self.wic.CreateFormatConverter()?;
        c.Initialize(&d.GetFrame(0)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        self.dc.CreateBitmapFromWicBitmap(&c, None)
    }
    /// False when there is no such picture. `pixel`: keep hard pixel edges.
    pub fn image(&mut self, name: &str, r: Rect, opacity: f32, pixel: bool) -> bool {
        let Some(b) = self.bitmap(name) else { return false };
        unsafe { self.dc.DrawBitmap(&b, Some(&r.d2d()), opacity, if pixel { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC }, None, None); }
        true
    }
    /// Stretch a sprite but keep its border: `cut` source pixels drawn `edge` wide.
    pub fn nine(&mut self, name: &str, r: Rect, cut: f32, edge: f32) -> bool {
        let Some(b) = self.bitmap(name) else { return false };
        let s = unsafe { b.GetPixelSize() };
        let (sw, sh) = (s.width as f32, s.height as f32);
        let (xs, ys) = ([0.0, cut, sw - cut, sw], [0.0, cut, sh - cut, sh]);
        let (xd, yd) = ([r.x, r.x + edge, r.right() - edge, r.right()], [r.y, r.y + edge, r.bottom() - edge, r.bottom()]);
        // bitmaps are 96 dpi, so source units are pixels
        for i in 0..3 { for j in 0..3 {
            let (d, s) = (D2D_RECT_F { left: xd[i], top: yd[j], right: xd[i + 1], bottom: yd[j + 1] }, D2D_RECT_F { left: xs[i], top: ys[j], right: xs[i + 1], bottom: ys[j + 1] });
            unsafe { self.dc.DrawBitmap(&b, Some(&d), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&s), None); }
        } }
        true
    }
    pub fn tile(&mut self, name: &str, r: Rect, zoom: f32) {
        let Some(b) = self.bitmap(name) else { return };
        unsafe {
            let p = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            let t = D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: Matrix3x2 { M11: zoom, M12: 0.0, M21: 0.0, M22: zoom, M31: 0.0, M32: 0.0 } };
            if let Ok(br) = self.dc.CreateBitmapBrush(&b, Some(&p), Some(&t)) { self.dc.FillRectangle(&r.d2d(), &br); }
        }
    }

    // ---------- text ----------
    /// Minecraft's font is drawn on an 8-pixel grid.
    fn px(&self, size: f32) -> f32 { if !self.mc { size } else if size >= 26.0 { 32.0 } else if size >= 17.0 { 24.0 } else { 16.0 } }
    fn layout(&mut self, text: &str, s: &Text, width: f32) -> Option<&Cached> {
        let (size, weight) = (self.px(s.size), if self.mc { 400 } else { s.weight });
        let key = TextKey { text: text.into(), size: size.to_bits(), weight, width: width.max(0.0).round().to_bits(), flags: s.wrap as u8 | (s.align as u8) << 1 | (self.mc as u8) << 3 };
        let frame = self.frame;
        if !self.texts.contains_key(&key) {
            let l = unsafe { self.make_layout(text, size, weight, s, width.max(0.0).round()).ok()? };
            self.texts.insert(TextKey { text: key.text.clone(), ..key }, l);
        }
        let c = self.texts.get_mut(&key)?;
        c.used = frame;
        Some(c)
    }
    unsafe fn make_layout(&mut self, text: &str, size: f32, weight: i32, s: &Text, width: f32) -> Result<Cached> {
        if self.mc && self.mc_font.is_none() {
            let b = self.dw.CreateFontSetBuilder()?;
            let f = self.dw.CreateFontFileReference(&HSTRING::from(self.icons.join("ui/mc/minecraft.ttf").as_os_str()), None)?;
            if b.AddFontFile(&f).is_ok() { self.mc_font = Some(self.dw.CreateFontCollectionFromFontSet(&b.CreateFontSet()?)?); }
        }
        let (family, coll) = match (&self.mc_font, self.mc) { (Some(c), true) => (w!("Minecraft"), Some(c.cast::<IDWriteFontCollection>()?)), (None, true) => (w!("Consolas"), None), _ => (w!("Segoe UI"), None) };
        let f = self.dw.CreateTextFormat(family, coll.as_ref(), DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("vi"))?;
        f.SetTextAlignment(match s.align { Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING, Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER, Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING })?;
        if !s.wrap {
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = self.dw.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &dots)?;
        }
        let u: Vec<u16> = text.encode_utf16().collect();
        let layout = self.dw.CreateTextLayout(&u, &f, width, 10000.0)?;
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m)?;
        Ok(Cached { layout, w: m.widthIncludingTrailingWhitespace, h: m.height, used: 0 })
    }
    pub fn measure(&mut self, text: &str, s: Text) -> f32 { self.layout(text, &Text { align: Align::Left, wrap: false, ..s }, 9999.0).map_or(0.0, |c| c.w.ceil()) }
    pub fn height(&mut self, text: &str, s: Text, width: f32) -> f32 { self.layout(text, &s, width).map_or(0.0, |c| c.h.ceil()) }
    /// Vertically centred in `r`; one line with an ellipsis unless `wrap`.
    pub fn text(&mut self, text: &str, r: Rect, s: Text) {
        if text.is_empty() || r.w <= 0.0 { return; }
        let mc = self.mc;
        let Some((l, h)) = self.layout(text, &s, r.w).map(|c| (c.layout.clone(), c.h)) else { return };
        let mut y = r.y + (r.h - h) / 2.0;
        let mut x = r.x;
        if mc { x = x.round(); y = y.round(); }
        let opt = D2D1_DRAW_TEXT_OPTIONS_NONE;
        unsafe {
            if s.shadow != 0 { self.dc.DrawTextLayout(Vector2 { X: x + 2.0, Y: y + 2.0 }, &l, self.ink(s.shadow), opt); }
            self.dc.DrawTextLayout(Vector2 { X: x, Y: y }, &l, self.ink(s.color), opt);
        }
    }
    /// Caret position (x offset) before UTF-16 unit `at`, and the unit nearest to `x`.
    pub fn caret_x(&mut self, text: &str, s: Text, at: usize) -> f32 {
        let Some(c) = self.layout(text, &s, 9999.0) else { return 0.0 };
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        unsafe { let _ = c.layout.HitTestTextPosition(at as u32, false, &mut x, &mut y, &mut m); }
        x
    }
    pub fn caret_at(&mut self, text: &str, s: Text, x: f32) -> usize {
        let Some(c) = self.layout(text, &s, 9999.0) else { return 0 };
        let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        unsafe { let _ = c.layout.HitTestPoint(x, 1.0, &mut trail, &mut inside, &mut m); }
        (m.textPosition + if trail.as_bool() { m.length } else { 0 }) as usize
    }

    // ---------- glass ----------
    /// Wallpaper of the Liquid Glass theme, kept sharp and blurred at half size.
    fn wallpaper(&mut self, w: f32, h: f32) -> Option<()> {
        let size = (((w / 2.0) as u32).max(1), ((h / 2.0) as u32).max(1));
        if let Some(i) = self.walls.iter().position(|x| x.size == size) { let w = self.walls.remove(i); self.walls.push(w); return Some(()); }
        unsafe {
            let mk = || self.dc.CreateBitmap(D2D_SIZE_U { width: size.0, height: size.1 }, None, 0, &props(48.0, D2D1_BITMAP_OPTIONS_TARGET)).ok();
            let (sharp, soft) = (mk()?, mk()?);
            let old = self.dc.GetTarget().ok()?;
            let (mut dx, mut dy) = (0.0, 0.0);
            self.dc.GetDpi(&mut dx, &mut dy);
            self.dc.SetTarget(&sharp);
            self.dc.SetDpi(48.0, 48.0);
            let full = rect(0.0, 0.0, w, h);
            self.gradient(full, 0.0, (w * 0.2, 0.0), (w * 0.8, h), &[(0.0, 0x060a14ff), (0.6, 0x0a1226ff), (1.0, 0x060b16ff)]);
            let far = (w * w + h * h).sqrt();
            for (x, y, solid, end, c) in [(0.48, 0.46, 0.08, 0.30, 0x10295eff), (0.24, 0.90, 0.03, 0.20, 0x2f69a8ff), (0.74, 0.80, 0.08, 0.28, 0x14397fff), (0.86, 0.10, 0.04, 0.21, 0x2d619eff), (0.10, 0.16, 0.08, 0.27, 0x17408fff)] {
                let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { X: x * w, Y: y * h }, gradientOriginOffset: Vector2::default(), radiusX: far * end * 0.86, radiusY: far * end * 0.86 };
                let st = self.stops(&[(0.0, c), (solid / end, c), (1.0, alpha(c, 0.0))]).ok()?;
                if let Ok(b) = self.dc.CreateRadialGradientBrush(&p, None, &st) { self.dc.FillRectangle(&full.d2d(), &b); }
            }
            self.dc.SetTarget(&soft);
            let blur = self.blur(&sharp, 26.0)?;
            self.dc.DrawImage(&blur, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            self.dc.SetTarget(&old);
            self.dc.SetDpi(dx, dy);
            if self.walls.len() > 1 { self.walls.remove(0); }
            self.walls.push(Wall { size, sharp, soft });
        }
        Some(())
    }
    unsafe fn blur(&self, img: &ID2D1Bitmap1, dev: f32) -> Option<ID2D1Image> {
        let e = self.dc.CreateEffect(&CLSID_D2D1GaussianBlur).ok()?;
        e.SetInput(0, img, true);
        e.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &dev.to_ne_bytes()).ok()?;
        e.SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &D2D1_BORDER_MODE_HARD.0.to_ne_bytes()).ok()?;
        e.GetOutput().ok()
    }
    pub fn draw_wallpaper(&mut self, w: f32, h: f32) {
        if self.wallpaper(w, h).is_none() { return; }
        let b = self.walls.last().unwrap().sharp.clone();
        unsafe { self.dc.DrawBitmap(&b, Some(&rect(0.0, 0.0, w, h).d2d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None); }
    }
    /// A pane of frosted glass over the wallpaper. The wallpaper is already blurred, so this is one brush fill.
    pub fn frost(&mut self, r: Rect, rad: f32, w: f32, h: f32) {
        if self.wallpaper(w, h).is_none() { return; }
        let soft = self.walls.last().unwrap().soft.clone();
        let p = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
        unsafe { if let Ok(b) = self.dc.CreateBitmapBrush(&soft, Some(&p), None) { self.dc.FillRoundedRectangle(&rr(r, rad), &b); } }
    }
    /// Blur and bend whatever has been drawn under `r` so far.
    pub fn liquid(&mut self, r: Rect, rad: f32, s: &Surface) -> Option<()> {
        unsafe {
            let k = s.scale;
            let px = (((r.w * k) as u32).max(1), ((r.h * k) as u32).max(1));
            let src = D2D_RECT_U { left: (r.x * k) as u32, top: (r.y * k) as u32, right: ((r.x * k) as u32 + px.0).min(s.size.0), bottom: ((r.y * k) as u32 + px.1).min(s.size.1) };
            let size = D2D_SIZE_U { width: px.0, height: px.1 };
            if self.grab.as_ref().is_none_or(|g| g.1 != px) {
                let mut p = props(96.0 * k, D2D1_BITMAP_OPTIONS_NONE);
                p.pixelFormat.alphaMode = D2D1_ALPHA_MODE_IGNORE;
                self.grab = Some((self.dc.CreateBitmap(size, None, 0, &p).ok()?, px));
                self.lens = Some((self.dc.CreateBitmap(size, Some(lens_map(px.0, px.1, rad * k).as_ptr() as _), px.0 * 4, &props(96.0 * k, D2D1_BITMAP_OPTIONS_NONE)).ok()?, px));
            }
            let (grab, lens) = (self.grab.as_ref()?.0.clone(), self.lens.as_ref()?.0.clone());
            grab.CopyFromRenderTarget(None, &self.dc.cast::<ID2D1RenderTarget>().ok()?, Some(&src)).ok()?;
            let e = self.dc.CreateEffect(&CLSID_D2D1DisplacementMap).ok()?;
            e.SetInput(0, &grab, true);
            e.SetInput(1, &lens, true);
            e.SetValue(D2D1_DISPLACEMENTMAP_PROP_SCALE.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &70f32.to_ne_bytes()).ok()?;
            e.SetValue(D2D1_DISPLACEMENTMAP_PROP_X_CHANNEL_SELECT.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &D2D1_CHANNEL_SELECTOR_R.0.to_ne_bytes()).ok()?;
            e.SetValue(D2D1_DISPLACEMENTMAP_PROP_Y_CHANNEL_SELECT.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &D2D1_CHANNEL_SELECTOR_G.0.to_ne_bytes()).ok()?;
            let b = self.dc.CreateEffect(&CLSID_D2D1GaussianBlur).ok()?;
            b.SetInput(0, &e.GetOutput().ok()?, true);
            b.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &5f32.to_ne_bytes()).ok()?;
            b.SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &D2D1_BORDER_MODE_HARD.0.to_ne_bytes()).ok()?;
            let img = b.GetOutput().ok()?;
            let g = self.d2.cast::<ID2D1Factory>().ok()?.CreateRoundedRectangleGeometry(&rr(r, rad)).ok()?;
            self.masked(&g.cast().ok()?, || self.dc.DrawImage(&img, Some(&Vector2 { X: r.x, Y: r.y }), None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER));
        }
        Some(())
    }
    /// Copy of the finished frame, for the theme change.
    pub fn snapshot(&self, s: &Surface) -> Option<ID2D1Bitmap1> {
        unsafe {
            let mut p = props(96.0 * s.scale, D2D1_BITMAP_OPTIONS_NONE);
            p.pixelFormat.alphaMode = D2D1_ALPHA_MODE_IGNORE;
            let b = self.dc.CreateBitmap(D2D_SIZE_U { width: s.size.0, height: s.size.1 }, None, 0, &p).ok()?;
            b.CopyFromBitmap(None, s.target.as_ref()?, None).ok()?;
            Some(b)
        }
    }
    /// The old frame, except inside a circle where the new one shows.
    pub fn reveal(&self, old: &ID2D1Bitmap1, at: (f32, f32), radius: f32, w: f32, h: f32) -> Option<()> {
        unsafe {
            let f = self.d2.cast::<ID2D1Factory>().ok()?;
            let ring: [Option<ID2D1Geometry>; 2] = [Some(f.CreateRectangleGeometry(&rect(0.0, 0.0, w, h).d2d()).ok()?.cast().ok()?), Some(f.CreateEllipseGeometry(&D2D1_ELLIPSE { point: Vector2 { X: at.0, Y: at.1 }, radiusX: radius, radiusY: radius }).ok()?.cast().ok()?)];
            let g = f.CreateGeometryGroup(D2D1_FILL_MODE_ALTERNATE, &ring).ok()?;
            self.masked(&g.cast().ok()?, || self.dc.DrawBitmap(old, Some(&rect(0.0, 0.0, w, h).d2d()), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None));
        }
        Some(())
    }
}
const LOGO: &[u8] = include_bytes!("../../public/logo.png");
const INFINITE: D2D_RECT_F = D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 };
fn rr(r: Rect, rad: f32) -> D2D1_ROUNDED_RECT { let k = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0); D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: k, radiusY: k } }

/// Displacement map of a rounded glass slab: flat in the middle, bending the picture inwards near the rim.
fn lens_map(w: u32, h: u32, rad: f32) -> Vec<u8> {
    let bezel = rad * 1.25;
    let mut v = vec![0u8; (w * h * 4) as usize];
    for y in 0..h { for x in 0..w {
        let (px, py) = (x as f32 + 0.5 - w as f32 / 2.0, y as f32 + 0.5 - h as f32 / 2.0);
        let (qx, qy) = (px.abs() - (w as f32 / 2.0 - rad), py.abs() - (h as f32 / 2.0 - rad));
        let (ox, oy) = (qx.max(0.0), qy.max(0.0));
        let len = ox.hypot(oy);
        let depth = rad - len - qx.max(qy).min(0.0);
        let bend = if depth < bezel { (1.0 - depth.max(0.0) / bezel).powi(2) } else { 0.0 };
        let (nx, ny) = if len > 0.0 { (ox / len, oy / len) } else if qx > qy { (1.0, 0.0) } else { (0.0, 1.0) };
        let i = ((y * w + x) * 4) as usize;
        v[i + 1] = (128.0 - 127.0 * bend * ny * py.signum()) as u8; // B G R A
        v[i + 2] = (128.0 - 127.0 * bend * nx * px.signum()) as u8;
        v[i] = 128;
        v[i + 3] = 255;
    } }
    v
}

/// SVG path → geometry. Handles the commands our icons use: M L H V C A Z, absolute and relative.
unsafe fn svg(f: &ID2D1Factory1, d: &str) -> Result<ID2D1PathGeometry1> {
    let g = f.CreatePathGeometry()?;
    let s = g.Open()?;
    let b = d.as_bytes();
    let (mut i, mut p, mut start, mut cmd, mut open) = (0, (0f32, 0f32), (0f32, 0f32), b'M', false);
    let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
    let num = |i: &mut usize| -> f32 {
        while *i < b.len() && matches!(b[*i], b' ' | b',') { *i += 1; }
        let a = *i;
        if *i < b.len() && b[*i] == b'-' { *i += 1; }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) { dot |= b[*i] == b'.'; *i += 1; }
        d[a..*i].parse().unwrap_or(0.0)
    };
    loop {
        while i < b.len() && matches!(b[i], b' ' | b',') { i += 1; }
        if i >= b.len() { break; }
        if b[i].is_ascii_alphabetic() { cmd = b[i]; i += 1; }
        let o = if cmd.is_ascii_lowercase() { p } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                p = (o.0 + num(&mut i), o.1 + num(&mut i));
                if open { s.EndFigure(D2D1_FIGURE_END_OPEN); }
                s.BeginFigure(v(p.0, p.1), D2D1_FIGURE_BEGIN_HOLLOW);
                (open, start) = (true, p);
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' => { p = (o.0 + num(&mut i), o.1 + num(&mut i)); s.AddLine(v(p.0, p.1)); }
            b'H' => { p.0 = o.0 + num(&mut i); s.AddLine(v(p.0, p.1)); }
            b'V' => { p.1 = o.1 + num(&mut i); s.AddLine(v(p.0, p.1)); }
            b'C' => {
                let mut n = [0f32; 6];
                for x in &mut n { *x = num(&mut i); }
                p = (o.0 + n[4], o.1 + n[5]);
                s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(o.0 + n[0], o.1 + n[1]), point2: v(o.0 + n[2], o.1 + n[3]), point3: v(p.0, p.1) });
            }
            b'A' => {
                let (rx, ry, rot, large, sweep) = (num(&mut i), num(&mut i), num(&mut i), num(&mut i), num(&mut i));
                p = (o.0 + num(&mut i), o.1 + num(&mut i));
                s.AddArc(&D2D1_ARC_SEGMENT { point: v(p.0, p.1), size: D2D_SIZE_F { width: rx, height: ry }, rotationAngle: rot, sweepDirection: if sweep > 0.0 { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: if large > 0.0 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } });
            }
            b'Z' => { s.EndFigure(D2D1_FIGURE_END_CLOSED); open = false; p = start; if i < b.len() && !b[i].is_ascii_alphabetic() { break; } }
            _ => break,
        }
    }
    if open { s.EndFigure(D2D1_FIGURE_END_OPEN); }
    s.Close()?;
    Ok(g)
}
