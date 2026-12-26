//! Small Windows helpers: folders, dates, system settings.
use std::path::{Path, PathBuf};
use windows::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::{GetLocalTime, GetSystemTime}, UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS}};

/// The folder holding `database\`: next to the exe, or the nearest one above it.
pub fn app_dir() -> PathBuf {
    if let Ok(d) = std::env::var("MTR_APP_DIR") { return d.into(); }
    let exe = std::env::current_exe().unwrap_or_default();
    let start = exe.parent().unwrap_or(Path::new("."));
    start.ancestors().find(|d| d.join("database").is_dir()).unwrap_or(start).to_path_buf()
}
pub fn today() -> String { let t = unsafe { GetLocalTime() }; format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay) }
pub fn now_iso() -> String {
    let SYSTEMTIME { wYear, wMonth, wDay, wHour, wMinute, wSecond, wMilliseconds, .. } = unsafe { GetSystemTime() };
    format!("{wYear:04}-{wMonth:02}-{wDay:02}T{wHour:02}:{wMinute:02}:{wSecond:02}.{wMilliseconds:03}Z")
}
/// Windows Settings → Accessibility → Animation effects.
pub fn system_animations() -> bool {
    let mut on = windows::core::BOOL(1);
    unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    on.as_bool()
}

/// Launcher instances with a config\litematica folder: Modrinth, vanilla, CurseForge, Prism / MultiMC.
pub fn litematica_dirs() -> Vec<PathBuf> {
    let subs = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let mut roots = vec![];
    if let Some(a) = std::env::var_os("APPDATA").map(PathBuf::from) {
        roots.push(a.join(".minecraft"));
        for s in ["ModrinthApp\\profiles", "PrismLauncher\\instances", "PolyMC\\instances", ".technic\\modpacks"] {
            for p in subs(a.join(s)) { roots.extend([p.join(".minecraft"), p.join("minecraft"), p]); }
        }
    }
    if let Some(u) = std::env::var_os("USERPROFILE").map(PathBuf::from) { roots.extend(subs(u.join("curseforge\\minecraft\\Instances"))); }
    let mut out: Vec<PathBuf> = vec![];
    for r in roots { if r.join("config\\litematica").is_dir() && !out.contains(&r) { out.push(r); } }
    out
}
/// Keep a copy of an imported list in data\imports; returns its stored name.
pub fn archive_import(dir: &Path, src: &Path) -> Option<String> {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
    let to = dir.join("data").join("imports");
    std::fs::create_dir_all(&to).ok()?;
    let name = format!("{ms}_{}", src.file_name()?.to_string_lossy());
    std::fs::copy(src, to.join(&name)).ok()?;
    Some(name)
}
