//! Everything OS-specific lives here. Porting to Windows = implementing these.

use board_core::model::JumpTarget;
use std::path::Path;
use std::process::Command;

/// Bring the place where a session lives to front.
pub fn jump(target: &JumpTarget) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("/usr/bin/open");
        match target {
            JumpTarget::Url { url } => cmd.arg(url),
            JumpTarget::OpenFolder { app, path } => cmd.args(["-a", app, path]),
            JumpTarget::ActivateApp { bundle } => cmd.args(["-b", bundle]),
            JumpTarget::None => return Err("这个会话没有可跳转的位置".into()),
        };
        let status = cmd.status().map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("打开失败：目标 app 可能已卸载或不支持这个链接".into())
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = target;
        Err("当前平台暂不支持跳转".into())
    }
}

/// Copy the bundled hook binary to a stable path that tool configs point at,
/// so hooks keep working when the app is moved or updated.
pub fn install_hook_binary(dest: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("找不到应用目录")?;
    let name = if cfg!(windows) { "agent-board-hook.exe" } else { "agent-board-hook" };
    let src = dir.join(name);
    if !src.exists() {
        return Err(format!("找不到 hook 程序：{}", src.display()));
    }
    let same = std::fs::metadata(dest).ok().zip(std::fs::metadata(&src).ok()).is_some_and(|(a, b)| {
        a.len() == b.len() && std::fs::read(dest).ok() == std::fs::read(&src).ok()
    });
    if same {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    // Copy beside, then rename: a hook running right now never sees a half-written file.
    let tmp = dest.with_extension("new");
    std::fs::copy(&src, &tmp).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

pub fn reveal(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/usr/bin/open").arg("-R").arg(path).status();
    }
    #[cfg(not(target_os = "macos"))]
    let _ = path;
}

/// Bundle id of the frontmost app, if it can be read.
pub fn frontmost_bundle() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let asn = Command::new("/usr/bin/lsappinfo").arg("front").output().ok()?;
        let asn = String::from_utf8_lossy(&asn.stdout).trim().to_string();
        let out = Command::new("/usr/bin/lsappinfo").args(["info", "-only", "bundleid", &asn]).output().ok()?;
        // Prints: "CFBundleIdentifier"="com.googlecode.iterm2"
        let text = String::from_utf8_lossy(&out.stdout);
        let id = text.rsplit('=').next()?.trim().trim_matches('"').to_string();
        (!id.is_empty() && id != "[ NULL ]").then_some(id)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// PNG of an installed app's icon, extracted once and cached under `cache_dir`.
/// None when the app isn't installed or has no .icns.
pub fn app_icon_png(bundle_id: &str, cache_dir: &Path) -> Option<Vec<u8>> {
    let out = cache_dir.join(format!("{bundle_id}.png"));
    if let Ok(bytes) = std::fs::read(&out) {
        return Some(bytes);
    }
    #[cfg(target_os = "macos")]
    {
        let found = Command::new("/usr/bin/mdfind")
            .arg(format!("kMDItemCFBundleIdentifier == '{bundle_id}'"))
            .output()
            .ok()?;
        let paths = String::from_utf8_lossy(&found.stdout);
        // Prefer a real install over helper copies buried in Library/.
        let app = paths
            .lines()
            .filter(|p| p.ends_with(".app"))
            .min_by_key(|p| (p.contains("/Library/"), p.len()))?
            .to_string();
        let plist = format!("{app}/Contents/Info.plist");
        let name = Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", "Print CFBundleIconFile", &plist])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())?;
        let file = if name.ends_with(".icns") { name } else { format!("{name}.icns") };
        let icns = format!("{app}/Contents/Resources/{file}");
        std::fs::create_dir_all(cache_dir).ok()?;
        let ok = Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", "-Z", "64", &icns, "--out"])
            .arg(&out)
            .output()
            .ok()?
            .status
            .success();
        if ok { std::fs::read(&out).ok() } else { None }
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}
