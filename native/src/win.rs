//! Windows, messages, file dialogs, clipboard and sound. No browser anywhere.
use crate::{gfx::*, model::{Bounds, Theme as ThemeId}, screens::{self, Cmd, Screen}, store::Store, theme::theme, ui::*};
use std::{cell::RefCell, path::PathBuf, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct2D::ID2D1Bitmap1, Dwm::*, Gdi::{ScreenToClient, ValidateRect, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, HBRUSH}}, Media::Audio::*, System::{Com::*, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Threading::{GetCurrentProcess, SetProcessWorkingSetSize}}, UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::{Ime::*, KeyboardAndMouse::*}, Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*}}};

struct Win { hwnd: HWND, surf: Surface, ui: UiState, input: Input, last: Instant, dirty: bool, moving: bool, wake: Option<Instant>, hidden: bool }
struct Reveal { old: ID2D1Bitmap1, at: (f32, f32), start: Instant }
pub struct App { store: Store, gfx: Gfx, main: Win, mini: Option<Win>, screen: Screen, cmds: Vec<Cmd>, reveal: Option<Reveal>, sound: Option<Vec<u8>>, vsync: u32, dark: Option<bool> }

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
/// Runs `f` unless the app is already busy (a message sent while drawing).
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }

const MAIN: PCWSTR = w!("MtrCheckList");
const MIN_MAIN: (f32, f32) = (1024.0, 640.0);
const MIN_MINI: (f32, f32) = (260.0, 200.0);

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let store = match Store::load(crate::platform::app_dir()) {
            Ok(s) => s,
            Err(e) => { message(None, &format!("Không mở được dữ liệu game. Thư mục database\\ phải nằm cạnh file exe.\n\n{e}")); return Ok(()); }
        };
        let inst = GetModuleHandleW(None)?;
        let icon = LoadIconW(Some(inst.into()), PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst.into(), hIcon: icon, hIconSm: icon, lpszClassName: MAIN, hbrBackground: HBRUSH::default(), ..Default::default() });
        let gfx = Gfx::new(store.dir.join("icons"))?;
        let scale = GetDpiForSystem() as f32 / 96.0;
        let hwnd = create(w!("MTR Check list by NguyenFinn"), None, (1440.0, 900.0), scale, false)?;
        let main = window(&gfx, hwnd, false)?;
        let mut hz = DEVMODE_HZ();
        if hz < 30 { hz = 60; }
        let first = store.set.theme;
        APP.with(|a| *a.borrow_mut() = Some(App { store, gfx, main, mini: None, screen: Screen::default(), cmds: vec![], reveal: None, sound: None, vsync: (hz + 20).div_ceil(90).max(1), dark: None }));
        with(|a| { a.title_bar(first); a.frame(false); });
        let _ = ShowWindow(hwnd, SW_SHOW);
        pump()?;
        // everything is saved: leave without unloading the renderer piece by piece
        let _ = windows::Win32::System::Threading::TerminateProcess(GetCurrentProcess(), 0);
        Ok(())
    }
}
#[allow(non_snake_case)]
fn DEVMODE_HZ() -> u32 {
    use windows::Win32::Graphics::Gdi::*;
    let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { let _ = EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut m); }
    m.dmDisplayFrequency
}

unsafe fn create(title: PCWSTR, at: Option<(i32, i32)>, size: (f32, f32), scale: f32, mini: bool) -> Result<HWND> {
    let (style, ex) = (WS_OVERLAPPEDWINDOW, if mini { WS_EX_NOREDIRECTIONBITMAP } else { WINDOW_EX_STYLE(0) });
    let mut r = RECT { left: 0, top: 0, right: (size.0 * scale) as i32, bottom: (size.1 * scale) as i32 };
    AdjustWindowRectExForDpi(&mut r, style, false, ex, (scale * 96.0) as u32)?;
    let (mut w, mut h) = (r.right - r.left, r.bottom - r.top);
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST), &mut info);
    let work = info.rcWork;
    if work.right > work.left { w = w.min(work.right - work.left); h = h.min(work.bottom - work.top); }
    let (x, y) = at.unwrap_or((work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2));
    CreateWindowExW(ex, MAIN, title, style, x, y, w, h, None, None, Some(GetModuleHandleW(None)?.into()), None)
}
unsafe fn window(gfx: &Gfx, hwnd: HWND, see_through: bool) -> Result<Win> {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r)?;
    let surf = gfx.surface(hwnd, (r.right as u32, r.bottom as u32), GetDpiForWindow(hwnd) as f32 / 96.0, see_through)?;
    Ok(Win { hwnd, surf, ui: UiState::default(), input: Input { mouse: (-1.0, -1.0), ..Default::default() }, last: Instant::now(), dirty: true, moving: false, wake: None, hidden: false })
}

fn pump() -> Result<()> {
    let mut m = MSG::default();
    loop {
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT { return Ok(()); }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        for c in with(|a| std::mem::take(&mut a.cmds)).unwrap_or_default() { command(c); }
        let wait = with(App::turn).unwrap_or(Some(Duration::from_millis(10)));
        if wait != Some(Duration::ZERO) { unsafe { MsgWaitForMultipleObjects(None, false, wait.map_or(u32::MAX, |d| d.as_millis().min(3_600_000) as u32 + 1), QS_ALLINPUT); } }
    }
}

impl App {
    fn win(&mut self, h: HWND) -> Option<(&mut Win, bool)> { if self.main.hwnd == h { Some((&mut self.main, false)) } else { self.mini.as_mut().filter(|m| m.hwnd == h).map(|m| (m, true)) } }
    /// Draw what needs drawing, save when due; returns how long nothing will happen (None: until a message).
    fn turn(&mut self) -> Option<Duration> {
        let now = Instant::now();
        if self.store.save_in() == Some(Duration::ZERO) { self.store.flush(); self.main.dirty = true; }
        for mini in [false, true] {
            let w = if mini { self.mini.as_ref() } else { Some(&self.main) };
            if w.is_some_and(|w| !w.hidden && (w.dirty || w.moving || w.wake.is_some_and(|t| t <= now))) { self.frame(mini); }
        }
        if !self.cmds.is_empty() { return Some(Duration::ZERO); }
        let mut next: Option<Duration> = self.store.save_in();
        for w in [Some(&self.main), self.mini.as_ref()].into_iter().flatten().filter(|w| !w.hidden) {
            if w.dirty || w.moving { return Some(Duration::ZERO); }
            if let Some(t) = w.wake { let d = t.saturating_duration_since(Instant::now()); next = Some(next.map_or(d, |n| n.min(d))); }
        }
        next
    }
    fn frame(&mut self, mini: bool) {
        let (rev, set_theme, anim) = (self.store.rev, self.store.set.theme, self.store.anim());
        let th = theme(set_theme);
        let App { store, gfx, main, mini: mw, screen, cmds, reveal, vsync, .. } = self;
        let Some(win) = (if mini { mw.as_mut() } else { Some(main) }) else { return };
        let now = Instant::now();
        let dt = if win.moving { (now - win.last).as_secs_f32().min(0.05) } else { 1.0 / 60.0 };
        win.last = now;
        win.dirty = false;
        let i = &win.input;
        let acted = i.pressed || i.released || i.wheel != 0.0 || !i.keys.is_empty() || !i.chars.is_empty();
        let mouse = i.mouse;
        gfx.mc = th.mc();
        let bg = if mini { alpha(th.bg, store.set.mini_opacity.sqrt()) } else { th.bg };
        // premultiplied by hand: Clear does not do it
        let bg = if mini { let a = (bg & 255) as f32 / 255.0; mix(0, bg | 255, a) & 0xffffff00 | (bg & 255) } else { bg };
        if gfx.begin(&mut win.surf, bg).is_err() { return; }
        let mut ui = Ui::new(gfx, &mut win.ui, &mut win.input, th, &win.surf, dt, anim);
        if mini { screens::mini::draw(&mut ui, store, cmds) } else { screens::draw(&mut ui, store, screen, cmds) }
        ui.finish();
        let (busy, wake, click) = (ui.busy, ui.wake, ui.click);
        if store.set.theme != set_theme && !mini && anim {
            unsafe { let _ = gfx.dc.Flush(None, None); }
            *reveal = gfx.snapshot(&win.surf).map(|old| Reveal { old, at: mouse, start: Instant::now() });
        }
        let mut more = busy;
        if let (Some(r), false) = (&*reveal, mini) {
            let t = r.start.elapsed().as_secs_f32() / 0.55;
            if t >= 1.0 { *reveal = None; } else {
                let (w, h) = (win.surf.size.0 as f32 / win.surf.scale, win.surf.size.1 as f32 / win.surf.scale);
                let far = r.at.0.max(w - r.at.0).hypot(r.at.1.max(h - r.at.1));
                gfx.reveal(&r.old, r.at, far * (1.0 - (1.0 - t).powi(3)), w, h);
                more = true;
            }
        }
        let shown = match gfx.end(&win.surf, if more { *vsync } else { 0 }) { Ok(s) => s, Err(_) => { cmds.push(Cmd::Recover); true } };
        win.moving = more && shown;
        win.dirty = acted; // what was clicked shows its effect in the next frame
        win.wake = (wake < 1e6).then(|| now + Duration::from_secs_f32(wake));
        let i = &mut win.input;
        (i.pressed, i.released, i.double, i.wheel) = (false, false, false, 0.0);
        i.keys.clear();
        i.chars.clear();
        if store.rev != rev { self.main.dirty = true; if let Some(m) = &mut self.mini { m.dirty = true; } }
        if self.store.set.theme != set_theme { let t = self.store.set.theme; self.title_bar(t); }
        if click && th.mc() && self.store.set.mc_sound { self.play(); }
    }
    fn title_bar(&mut self, t: ThemeId) {
        let dark = theme(t).dark;
        if self.dark != Some(dark) || self.mini.is_some() {
            self.dark = Some(dark);
            let v = BOOL(dark as i32);
            for h in [Some(self.main.hwnd), self.mini.as_ref().map(|m| m.hwnd)].into_iter().flatten() { unsafe { let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const _ as _, 4); } }
        }
    }
    /// The game's own click, from icons\ui\mc\click.ogg.
    fn play(&mut self) {
        if self.sound.is_none() { self.sound = Some(std::fs::read(self.store.dir.join("icons/ui/mc/click.ogg")).ok().and_then(wav).unwrap_or_default()); }
        if let Some(s) = self.sound.as_ref().filter(|s| !s.is_empty()) { unsafe { let _ = PlaySoundW(PCWSTR(s.as_ptr() as _), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT); } }
    }
}
/// OGG → WAV in memory, at the volume the game uses for its buttons.
fn wav(ogg: Vec<u8>) -> Option<Vec<u8>> {
    let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(ogg)).ok()?;
    let (ch, hz) = (r.ident_hdr.audio_channels as u16, r.ident_hdr.audio_sample_rate);
    let mut pcm: Vec<u8> = vec![];
    while let Ok(Some(p)) = r.read_dec_packet_itl() { for s in p { pcm.extend(((s as f32 * 0.25) as i16).to_le_bytes()); } }
    let mut w = vec![];
    w.extend(b"RIFF"); w.extend((36 + pcm.len() as u32).to_le_bytes()); w.extend(b"WAVEfmt "); w.extend(16u32.to_le_bytes()); w.extend(1u16.to_le_bytes()); w.extend(ch.to_le_bytes());
    w.extend(hz.to_le_bytes()); w.extend((hz * ch as u32 * 2).to_le_bytes()); w.extend((ch * 2).to_le_bytes()); w.extend(16u16.to_le_bytes()); w.extend(b"data"); w.extend((pcm.len() as u32).to_le_bytes()); w.extend(pcm);
    Some(w)
}

// ---------- things that open windows: done outside of drawing ----------
fn command(c: Cmd) {
    let hwnd = with(|a| a.main.hwnd);
    match c {
        Cmd::PickList => {
            let start = with(|a| a.store.set.materials_dir.clone()).flatten().map(PathBuf::from).map(|d| { let l = d.join("config\\litematica"); if l.is_dir() { l } else { d } }).filter(|d| d.is_dir());
            let Some(p) = open_dialog(hwnd, Some(("Litematica material list", "*.txt")), start) else { return };
            let text = std::fs::read(&p).map(|b| String::from_utf8_lossy(&b).into_owned());
            with(|a| { let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let lib = crate::platform::archive_import(&a.store.dir, &p); a.screen.picked_list(&mut a.store, text.ok().and_then(|t| crate::core::parse_litematica(&t, &name)), lib); a.main.dirty = true; });
        }
        Cmd::PickFolder => { let start = with(|a| a.store.set.materials_dir.clone()).flatten().map(PathBuf::from); if let Some(p) = open_dialog(hwnd, None, start) { with(|a| a.store.edit_settings(|s| s.materials_dir = Some(p.to_string_lossy().into_owned()))); } }
        Cmd::ExportBackup => {
            let Some(p) = save_dialog(hwnd, &format!("MTR-backup-{}.json", crate::platform::today())) else { return };
            with(|a| { let r = std::fs::write(&p, a.store.export()); a.screen.backup_done(r.err().map(|e| e.to_string())); });
        }
        Cmd::PickBackup => { if let Some(t) = open_dialog(hwnd, Some(("JSON", "*.json")), None).and_then(|p| std::fs::read_to_string(p).ok()) { with(|a| a.screen.picked_backup(t)); } }
        Cmd::OpenData => { let dir = with(|a| a.store.dir.join("data")); if let Some(d) = dir { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(d.as_os_str()), None, None, SW_SHOW); } } }
        Cmd::OpenMini => open_mini(),
        Cmd::ShowMain => show_main(),
        Cmd::OnTop(v) => { if let Some(h) = with(|a| a.mini.as_ref().map(|m| m.hwnd)).flatten() { top_most(h, v); } }
        Cmd::Recover => { with(|a| { a.gfx.forget(); if let Ok(g) = Gfx::new(a.store.dir.join("icons")) { a.gfx = g; let (h, m) = (a.main.hwnd, a.mini.as_ref().map(|m| m.hwnd)); if let Ok(w) = unsafe { window(&a.gfx, h, false) } { a.main.surf = w.surf; a.main.dirty = true; } if let (Some(h), Some(mw)) = (m, a.mini.as_mut()) { if let Ok(w) = unsafe { window(&a.gfx, h, true) } { mw.surf = w.surf; mw.dirty = true; } } } }); }
    }
    with(|a| a.main.dirty = true);
}
fn top_most(h: HWND, v: bool) { unsafe { let _ = SetWindowPos(h, Some(if v { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
fn show_main() { if let Some(h) = with(|a| { a.main.hidden = false; a.main.dirty = true; let (h, k) = (a.main.hwnd, a.main.surf.scale); let mut r = RECT::default(); if unsafe { GetClientRect(h, &mut r) }.is_ok() { let _ = a.gfx.resize(&mut a.main.surf, (r.right as u32, r.bottom as u32), k); } h }) { unsafe { let _ = ShowWindow(h, SW_SHOW); if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } let _ = SetForegroundWindow(h); } } }
fn open_mini() {
    let Some((have, main, b, on_top, hide)) = with(|a| (a.mini.as_ref().map(|m| m.hwnd), a.main.hwnd, a.store.set.mini_bounds, a.store.set.mini_on_top, a.store.set.hide_main_on_mini)) else { return };
    unsafe {
        let h = if let Some(h) = have { h } else {
            let scale = GetDpiForWindow(main) as f32 / 96.0;
            let at = b.map(|b| ((b.x as f32 * scale) as i32, (b.y as f32 * scale) as i32)).filter(|p| !windows::Win32::Graphics::Gdi::MonitorFromPoint(POINT { x: p.0 + 40, y: p.1 + 20 }, windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONULL).is_invalid());
            let Ok(h) = create(w!("MTR · Đang thu thập"), at.or(Some(((GetSystemMetrics(SM_CXSCREEN) as f32 - 380.0 * scale) as i32, (48.0 * scale) as i32))), b.map_or((340.0, 460.0), |b| (b.w as f32, b.h as f32)), scale, true) else { return };
            with(|a| { a.mini = window(&a.gfx, h, true).ok(); let t = a.store.set.theme; a.title_bar(t); a.frame(true); });
            h
        };
        top_most(h, on_top);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        if hide { let _ = ShowWindow(main, SW_HIDE); with(|a| { a.main.hidden = true; let k = a.main.surf.scale; let _ = a.gfx.resize(&mut a.main.surf, (8, 8), k); a.gfx.forget(); }); rest(); }
    }
}
fn message(h: Option<HWND>, text: &str) { unsafe { MessageBoxW(h, &HSTRING::from(text), w!("MTR Check list"), MB_ICONWARNING); } }

fn open_dialog(h: Option<HWND>, kind: Option<(&str, &str)>, start: Option<PathBuf>) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        match kind {
            Some((n, p)) => { let (n, p) = (HSTRING::from(n), HSTRING::from(p)); d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }]).ok()?; }
            None => d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS).ok()?,
        }
        if let Some(i) = start.and_then(|s| SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(s.as_os_str()), None).ok()) { let _ = d.SetFolder(&i); }
        d.Show(h).ok()?;
        chosen(&d.GetResult().ok()?)
    }
}
fn save_dialog(h: Option<HWND>, name: &str) -> Option<PathBuf> {
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("JSON"), pszSpec: w!("*.json") }]).ok()?;
        d.SetDefaultExtension(w!("json")).ok()?;
        d.SetFileName(&HSTRING::from(name)).ok()?;
        d.Show(h).ok()?;
        chosen(&d.GetResult().ok()?)
    }
}
unsafe fn chosen(i: &IShellItem) -> Option<PathBuf> { let p = i.GetDisplayName(SIGDN_FILESYSPATH).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s.map(PathBuf::from) }

pub fn clipboard() -> Vec<u16> {
    unsafe {
        if OpenClipboard(None).is_err() { return vec![]; }
        let v = GetClipboardData(13).ok().map(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; let max = GlobalSize(g) / 2; let mut v = vec![]; if !p.is_null() { for i in 0..max { let c = *p.add(i); if c == 0 { break; } v.push(c); } let _ = GlobalUnlock(g); } v }).unwrap_or_default();
        let _ = CloseClipboard();
        v
    }
}
pub fn set_clipboard(t: &[u16]) {
    unsafe {
        if OpenClipboard(None).is_err() { return; }
        let _ = EmptyClipboard();
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, (t.len() + 1) * 2) {
            let p = GlobalLock(g) as *mut u16;
            if !p.is_null() { std::ptr::copy_nonoverlapping(t.as_ptr(), p, t.len()); *p.add(t.len()) = 0; let _ = GlobalUnlock(g); let _ = SetClipboardData(13, Some(HANDLE(g.0))); }
        }
        let _ = CloseClipboard();
    }
}

// ---------- messages ----------
extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = |a: &mut App| a.win(h).map(|(w, _)| { let k = w.surf.scale; ((lp.0 & 0xffff) as i16 as f32 / k, (lp.0 >> 16 & 0xffff) as i16 as f32 / k) });
    unsafe {
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => { let _ = ValidateRect(Some(h), None); with(|a| if let Some((w, _)) = a.win(h) { w.dirty = true; }); return LRESULT(0); }
            WM_SIZE => {
                let size = ((lp.0 & 0xffff) as u32, (lp.0 >> 16 & 0xffff) as u32);
                with(|a| {
                    let App { gfx, .. } = a;
                    let g = gfx as *mut Gfx; // the window and the renderer are separate fields
                    let Some((w, mini)) = a.win(h) else { return };
                    w.hidden = wp.0 as u32 == SIZE_MINIMIZED;
                    if w.hidden { let k = w.surf.scale; let _ = (*g).resize(&mut w.surf, (8, 8), k); (*g).forget(); rest(); return; }
                    let k = w.surf.scale;
                    let _ = (*g).resize(&mut w.surf, size, k);
                    a.frame(mini); // Windows runs its own loop while the user drags the edge
                    if mini { remember_mini(a); }
                });
                return LRESULT(0);
            }
            WM_MOVE => { with(remember_mini); }
            WM_DPICHANGED => {
                let r = *(lp.0 as *const RECT);
                with(|a| if let Some((w, _)) = a.win(h) { let (s, k) = (w.surf.size, (wp.0 & 0xffff) as f32 / 96.0); let g = &a.gfx as *const Gfx; if let Some((w, _)) = a.win(h) { let _ = (*g).resize(&mut w.surf, s, k); } });
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let mini = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0;
                let (k, min) = (GetDpiForWindow(h) as f32 / 96.0, if mini { MIN_MINI } else { MIN_MAIN });
                let mut r = RECT { left: 0, top: 0, right: (min.0 * k) as i32, bottom: (min.1 * k) as i32 };
                let _ = AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), (k * 96.0) as u32);
                (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: r.right - r.left, y: r.bottom - r.top };
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                with(|a| { let p = xy(a); if let (Some((w, _)), Some(p)) = (a.win(h), p) { if w.input.mouse != p { w.input.mouse = p; w.dirty = true; } } });
                return LRESULT(0);
            }
            WM_MOUSELEAVE => { with(|a| if let Some((w, _)) = a.win(h) { w.input.mouse = (-1.0, -1.0); w.dirty = true; }); return LRESULT(0); }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP => {
                let down = m != WM_LBUTTONUP;
                if down { SetCapture(h); } else { let _ = ReleaseCapture(); }
                with(|a| {
                    let p = xy(a);
                    let Some((w, mini)) = a.win(h) else { return };
                    let i = &mut w.input;
                    if let Some(p) = p { i.mouse = p; }
                    (i.down, i.pressed, i.released, i.double) = (down, down, !down, m == WM_LBUTTONDBLCLK);
                    modifiers(i);
                    a.frame(mini); // each click gets its own frame, so quick ones are never merged
                });
                return LRESULT(0);
            }
            WM_CAPTURECHANGED => { with(|a| if let Some((w, _)) = a.win(h) { if w.input.down { w.input.down = false; w.input.released = true; w.dirty = true; } }); }
            WM_MOUSEWHEEL => { with(|a| if let Some((w, _)) = a.win(h) { w.input.wheel += (wp.0 >> 16) as i16 as f32 / 120.0; let mut p = POINT { x: (lp.0 & 0xffff) as i16 as i32, y: (lp.0 >> 16) as i16 as i32 }; if ScreenToClient(h, &mut p).as_bool() { w.input.mouse = (p.x as f32 / w.surf.scale, p.y as f32 / w.surf.scale); } w.dirty = true; }); return LRESULT(0); }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                with(|a| if let Some((w, mini)) = a.win(h) { modifiers(&mut w.input); w.input.keys.push(wp.0 as u16); if wp.0 as u16 != 0xe5 { a.frame(mini); } });
                if m == WM_KEYDOWN { return LRESULT(0); }
            }
            WM_CHAR => { let c = wp.0 as u16; if c >= 32 && c != 127 { with(|a| if let Some((w, mini)) = a.win(h) { modifiers(&mut w.input); if !w.input.ctrl || GetKeyState(VK_MENU.0 as i32) < 0 { w.input.chars.push(c); a.frame(mini); } }); } return LRESULT(0); }
            WM_IME_STARTCOMPOSITION => {
                if let Some(Some((x, y, k))) = with(|a| a.win(h).and_then(|(w, _)| w.ui.caret.map(|c| (c.0, c.1, w.surf.scale)))) {
                    let ime = ImmGetContext(h);
                    let _ = ImmSetCompositionWindow(ime, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: (x * k) as i32, y: ((y - 18.0) * k) as i32 }, rcArea: RECT::default() });
                    let _ = ImmReleaseContext(h, ime);
                }
            }
            WM_SETCURSOR if lp.0 & 0xffff == HTCLIENT as isize => {
                let c = with(|a| a.win(h).map(|w| w.0.ui.cursor)).flatten().unwrap_or_default();
                SetCursor(LoadCursorW(None, match c { Cursor::Arrow => IDC_ARROW, Cursor::Hand => IDC_HAND, Cursor::Text => IDC_IBEAM }).ok());
                return LRESULT(1);
            }
            WM_ACTIVATE => { with(|a| if let Some((w, _)) = a.win(h) { w.dirty = true; }); if wp.0 & 0xffff == 0 { rest(); } }
            WM_CLOSE => {
                if with(|a| a.win(h).is_some_and(|w| w.1)) == Some(true) {
                    with(|a| { remember_mini(a); a.mini = None; a.store.flush(); });
                    let _ = DestroyWindow(h);
                    show_main();
                } else {
                    let failed = with(|a| { a.screen.leave(&mut a.store); a.store.flush(); a.store.unsaved() }).unwrap_or(false);
                    if failed && MessageBoxW(Some(h), w!("Chưa lưu được dữ liệu. Vẫn đóng app?\n\nCould not save. Close anyway?"), w!("MTR Check list"), MB_YESNO | MB_ICONWARNING) != IDYES { return LRESULT(0); }
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            WM_ENDSESSION => { with(|a| a.store.flush()); }
            _ => {}
        }
        DefWindowProcW(h, m, wp, lp)
    }
}
fn modifiers(i: &mut Input) { unsafe { i.ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0; i.shift = GetKeyState(VK_SHIFT.0 as i32) < 0; } }
/// In the background: hand unused memory back to Windows.
fn rest() { unsafe { let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); } }
fn remember_mini(a: &mut App) {
    let Some(m) = a.mini.as_ref().filter(|m| !m.hidden) else { return };
    let (mut r, k) = (RECT::default(), m.surf.scale);
    if unsafe { GetWindowRect(m.hwnd, &mut r) }.is_err() { return; }
    let b = Bounds { x: (r.left as f32 / k) as i32, y: (r.top as f32 / k) as i32, w: (m.surf.size.0 as f32 / k) as i32, h: (m.surf.size.1 as f32 / k) as i32 };
    if a.store.set.mini_bounds.is_none_or(|o| (o.x, o.y, o.w, o.h) != (b.x, b.y, b.w, b.h)) { a.store.edit_settings(|s| s.mini_bounds = Some(b)); }
}
