//! KDE animates toward the old editor geometry even after the smaller panel
//! has committed. KWin loads scripted effects into memory. Stage a scoped
//! exception only during reload, never overwrite an existing user effect.
use std::path::{Path, PathBuf};
use std::{env, fs, io};

const HOOK: &str = "window.minimizedChanged.connect(() => {";
const EXCEPTION: &str = r#"
            if (window.skipSwitcher && String(window.windowClass).toLowerCase().split(" ").includes("io.github.solosaftis.snagster")) return;"#;

fn filter(script: &str) -> Option<String> {
    if script.matches(HOOK).count() != 1 || !script.contains("squashEffect.init();") {
        return None;
    }
    Some(script.replacen(HOOK, &format!("{HOOK}{EXCEPTION}"), 1))
}

struct Staged(PathBuf);

impl Staged {
    fn create(root: &Path, metadata: &[u8], js: &str) -> io::Result<Self> {
        let effects = root.join("kwin/effects");
        fs::create_dir_all(&effects)?;
        let dir = effects.join("squash");
        // Exclusive even for two Snagster processes, including symlinks.
        fs::create_dir(&dir)?;
        let staged = Self(dir);
        fs::create_dir_all(staged.0.join("contents/code"))?;
        fs::write(staged.0.join("contents/code/main.js"), js)?;
        fs::write(staged.0.join("metadata.json"), metadata)?;
        Ok(staged)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        for file in ["metadata.json", "contents/code/main.js"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        for dir in ["contents/code", "contents", ""] {
            let _ = fs::remove_dir(self.0.join(dir));
        }
    }
}

async fn enable(root: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    use ashpd::zbus::{Connection, Proxy};
    let system = Path::new("/usr/share/kwin/effects/squash");
    let metadata = fs::read(system.join("metadata.json"))?;
    let info: serde_json::Value = serde_json::from_slice(&metadata)?;
    if info["KPlugin"]["Id"] != "squash" || info["X-Plasma-API"] != "javascript" {
        return Ok(());
    }
    let Some(js) = filter(&fs::read_to_string(system.join("contents/code/main.js"))?) else { return Ok(()) };
    let js = if env::var_os("SNAGSTER_KDE_TESTS").is_some() {
        format!("{js}\nprint('Snagster tray filter active');")
    } else {
        js
    };
    let bus = Connection::session().await?;
    let effects = Proxy::new(&bus, "org.kde.KWin", "/Effects", "org.kde.kwin.Effects").await?;
    let args = &("squash",);
    let active: bool = effects.call("isEffectLoaded", args).await?;
    if !active {
        return Ok(());
    }
    let staged = Staged::create(&root, &metadata, &js)?;
    let _: () = effects.call("unloadEffect", args).await?;
    let loaded: Result<bool, _> = effects.call("loadEffect", args).await;
    drop(staged);
    if !matches!(loaded, Ok(true)) {
        // Retry from the original system files if the local load was refused.
        let _: bool = effects.call("loadEffect", args).await?;
    }
    Ok(())
}

pub fn start() {
    if env::var_os("SNAGSTER_KEEP_KDE_ANIMATIONS").is_some() || Path::new("/.flatpak-info").exists() {
        return;
    }
    let root = env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    if let Some(root) = root.filter(|p| p.is_absolute()) {
        std::thread::spawn(move || {
            let _ = pollster::block_on(enable(root));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_squash_hooks_get_the_tray_exception() {
        assert!(filter("custom effect").is_none());
        let source = format!("{HOOK} original(); }}); squashEffect.init();");
        assert!(filter(&source.repeat(2)).is_none());
        let patched = filter(&source).unwrap();
        assert_eq!(patched.replace(EXCEPTION, ""), source);
        assert!(patched.contains("window.skipSwitcher") && patched.contains("io.github.solosaftis.snagster"));
    }

    #[test]
    fn reload_cleans_up_and_refuses_an_existing_effect() {
        let root = env::temp_dir().join(format!("snagster-effect-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let staged = Staged::create(&root, b"custom", "keep").unwrap();
        assert!(Staged::create(&root, b"other", "other").is_err());
        assert_eq!(fs::read_to_string(staged.0.join("contents/code/main.js")).unwrap(), "keep");
        drop(staged);
        assert!(!root.join("kwin/effects/squash").exists());
        fs::remove_dir(root.join("kwin/effects")).unwrap();
        fs::remove_dir(root.join("kwin")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
