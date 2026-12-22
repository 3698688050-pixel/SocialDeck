use crate::model::Site;
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, WAIT_OBJECT_0},
    Storage::FileSystem::*,
    System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE},
};

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct Identity(u32, u64);
fn invalid() -> io::Error {
    io::Error::other("unsafe profile directory")
}
pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    // Never truncate a pre-existing temporary file or follow a stale link.
    let tmp = path.with_file_name(format!(".save-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn identify(path: &Path) -> io::Result<(File, Identity)> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid());
    }
    // Deny deletion/renaming while checking this directory and creating its children.
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: live directory handle and initialized writable output structure.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)
        != FILE_ATTRIBUTE_DIRECTORY
    {
        return Err(invalid());
    }
    Ok((
        file,
        Identity(
            info.dwVolumeSerialNumber,
            (info.nFileIndexHigh as u64) << 32 | info.nFileIndexLow as u64,
        ),
    ))
}
impl Identity {
    pub fn matches(self, path: &Path) -> bool {
        identify(path).is_ok_and(|(_, actual)| actual == self)
    }
}
fn writable(path: &Path) -> io::Result<()> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(path.join(format!(".probe-{}", uuid::Uuid::new_v4())))?;
    Ok(())
}
fn directory(path: &Path) -> io::Result<(File, Identity)> {
    match fs::create_dir(path) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    identify(path)
}

pub struct Instance {
    event: OwnedHandle,
    _root: File,
}
impl Instance {
    pub fn claim(root: &Path) -> io::Result<Option<Self>> {
        if !root.is_absolute() {
            return Err(invalid());
        }
        fs::create_dir_all(root)?;
        let (file, Identity(volume, index)) = identify(root)?;
        let name: Vec<_> = format!("Global\\SocialDeck-{volume:x}-{index:x}\0")
            .encode_utf16()
            .collect();
        // A named auto-reset event both claims the root atomically and queues activation
        // even if a second launch arrives before the first window exists.
        unsafe {
            let raw = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            let duplicate = GetLastError() == ERROR_ALREADY_EXISTS;
            let event = OwnedHandle::from_raw_handle(raw);
            if duplicate {
                if SetEvent(raw) == 0 {
                    return Err(io::Error::last_os_error());
                }
                return Ok(None);
            }
            writable(root)?;
            Ok(Some(Self { event, _root: file }))
        }
    }
    fn activated(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.event.as_raw_handle(), ms) == WAIT_OBJECT_0 }
    }
    pub fn listen(self, host: crate::Host) {
        std::thread::spawn(move || {
            while self.activated(INFINITE) {
                #[cfg(not(feature = "smoke"))]
                {
                    let _ = host.unminimize();
                    let _ = host.show();
                    let _ = host.set_focus();
                }
                #[cfg(feature = "smoke")]
                {
                    let _ = &host;
                    println!("PASS duplicate activation received");
                }
            }
        });
    }
}

pub struct Profile {
    pub path: PathBuf,
    pub id: Identity,
    _guards: Vec<File>,
}
pub fn profile(root: &Path, base: &Path, label: &str) -> io::Result<Profile> {
    let relative = base.strip_prefix(root).map_err(|_| invalid())?;
    let (guard, id) = identify(root)?;
    let mut guards = vec![guard];
    let mut seen = HashSet::from([id]);
    let mut path = root.to_owned();
    for component in relative.join("profiles").join(label).components() {
        let std::path::Component::Normal(part) = component else {
            return Err(invalid());
        };
        path.push(part);
        let (guard, id) = directory(&path)?;
        if !seen.insert(id) {
            return Err(invalid());
        }
        guards.push(guard);
    }
    // No `.probe-<uuid>` file here: Instance::claim already proved the root is
    // writable, and every component above was just created with create_dir.
    Ok(Profile {
        id: identify(&path)?.1,
        path,
        _guards: guards,
    })
}

/// Verifies and creates `<root>/<segments...>` component-by-component, holding directory
/// handles against TOCTOU deletion/reparse swaps and rejecting junctions or traversal.
pub fn verified_dir(root: &Path, segments: &[&str]) -> io::Result<Profile> {
    if !root.is_absolute() {
        return Err(invalid());
    }
    let (guard, id) = identify(root)?;
    let mut guards = vec![guard];
    let mut seen = HashSet::from([id]);
    let mut path = root.to_owned();
    for &seg in segments {
        if seg.is_empty() || seg.contains(['/', '\\', '\0']) || seg == "." || seg == ".." {
            return Err(invalid());
        }
        let mut comps = Path::new(seg).components();
        let (Some(std::path::Component::Normal(part)), None) = (comps.next(), comps.next()) else {
            return Err(invalid());
        };
        path.push(part);
        let (guard, id) = directory(&path)?;
        if !seen.insert(id) {
            return Err(invalid());
        }
        guards.push(guard);
    }
    writable(&path)?;
    Ok(Profile {
        id: identify(&path)?.1,
        path,
        _guards: guards,
    })
}

/// If `path` exists, verifies via handle metadata that it is a regular file, not a reparse
/// point, not a directory, and has no extra hard links (`nNumberOfLinks <= 1`).
pub fn check_regular_file(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        Ok(meta) => {
            if meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(invalid());
            }
        }
    }
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: live file handle and initialized output struct.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || info.nNumberOfLinks > 1
    {
        return Err(invalid());
    }
    Ok(())
}

pub fn preflight(root: &Path) -> io::Result<Profile> {
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
        return Err(invalid());
    }
    let shell = profile(root, root, "shell")?;
    let mut identities = HashSet::from([shell.id]);
    for site in Site::ALL {
        let dir = shell.path.with_file_name(site.label());
        match fs::symlink_metadata(&dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
            Ok(_) => {
                if !identities.insert(identify(&dir)?.1) {
                    return Err(invalid());
                }
            }
        }
    }
    Ok(shell)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp() -> PathBuf {
        std::env::temp_dir().join(format!("SocialDeck-unit-{}", uuid::Uuid::new_v4()))
    }
    #[test]
    fn duplicate_activates_only_the_matching_root() {
        let a = temp();
        let b = temp();
        {
            let first = Instance::claim(&a).unwrap().unwrap();
            let other = Instance::claim(&b).unwrap().unwrap();
            assert!(Instance::claim(&a.join(".")).unwrap().is_none());
            assert!(first.activated(100));
            assert!(!other.activated(0));
        }
        assert!(Instance::claim(&a).unwrap().is_some());
        fs::remove_dir_all(a).unwrap();
        fs::remove_dir_all(b).unwrap();
    }
    #[test]
    fn conflict_and_mismatch_preserve_original() {
        let root = temp();
        fs::create_dir(&root).unwrap();
        let shell = preflight(&root).unwrap();
        let original = root.join("profiles/x");
        fs::write(&original, b"keep").unwrap();
        assert!(preflight(&root).is_err());
        assert!(profile(&root, &root, "x").is_err());
        assert!(!shell.id.matches(&root));
        assert!(shell.id.matches(&shell.path));
        assert!(profile(&root, &root.join(".."), "test").is_err());
        assert_eq!(fs::read(original).unwrap(), b"keep");
        drop(shell);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unwritable_root_fails_without_replacing_files() {
        let root = temp();
        fs::create_dir(&root).unwrap();
        let original = root.join("original");
        fs::write(&original, b"keep").unwrap();
        // Deny only FILE_ADD_FILE on this newly created test directory, no inheritance.
        let acl = |op: &str, entry: &str| {
            std::process::Command::new("icacls.exe")
                .arg(&root)
                .args([op, entry])
                .status()
                .unwrap()
                .success()
        };
        assert!(acl("/deny", "*S-1-1-0:(WD)"));
        let result = Instance::claim(&root);
        assert!(acl("/remove:d", "*S-1-1-0"));
        assert!(result.is_err());
        assert_eq!(fs::read(original).unwrap(), b"keep");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn junction_is_rejected_before_writing_outside() {
        let root = temp();
        let outside = temp();
        fs::create_dir(&root).unwrap();
        fs::create_dir(&outside).unwrap();
        let link = root.join("profiles");
        assert!(std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .status()
            .unwrap()
            .success());
        assert!(preflight(&root).is_err());
        assert!(outside.read_dir().unwrap().next().is_none());
        fs::remove_dir(link).unwrap();
        fs::remove_dir(root).unwrap();
        fs::remove_dir(outside).unwrap();
    }
    #[test]
    fn verified_dir_and_regular_file_reject_junctions_and_hardlinks() {
        let root = temp();
        let outside = temp();
        fs::create_dir(&root).unwrap();
        fs::create_dir(&outside).unwrap();
        let link = root.join("sounds");
        assert!(std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .status()
            .unwrap()
            .success());
        assert!(verified_dir(&root, &["sounds"]).is_err());
        assert!(verified_dir(&root, &[".."]).is_err());
        assert!(verified_dir(&root, &["a/b"]).is_err());
        fs::remove_dir(&link).unwrap();

        let dir = verified_dir(&root, &["mail"]).unwrap();
        let original = outside.join("victim.sqlite3");
        fs::write(&original, b"keep").unwrap();
        let hard = dir.path.join("index.sqlite3");
        fs::hard_link(&original, &hard).unwrap();
        assert!(check_regular_file(&hard).is_err());
        fs::remove_file(&hard).unwrap();
        fs::write(&hard, b"ok").unwrap();
        assert!(check_regular_file(&hard).is_ok());
        drop(dir);
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }
}
