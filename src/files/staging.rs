use super::{Kind, guard_folders, kind, listing::find_child, recovery::LEGACY_NAME, relative::{self, Mode}};
use std::{
    collections::HashSet, env, ffi::OsStr, fs::File, io::{self, Read}, os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::{Path, PathBuf}, slice, sync::LazyLock,
};
use windows::{
    Win32::{
        Foundation::{HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
            GetSecurityDescriptorDacl, GetTokenInformation,
            PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    },
    core::{BOOL, HSTRING, PWSTR},
};

const RULES: &[u8] = b"# Phoenix IDE private save area v1\n*\n";

pub(super) struct Staging {
    pub dir: File,
    pub path: PathBuf,
    _legacy_rules: Option<File>,
}

impl Staging {
    pub fn temporary(parent: &File, create: bool) -> io::Result<Self> {
        TempRoot::open(create)?.folder(parent, create)
    }

    /// Older versions kept recovery data alongside the document. Never create or
    /// overwrite that directory; it can still contain the user's only draft.
    pub fn legacy(parent: &File, folder: &Path) -> io::Result<Self> {
        let dir = relative::open(parent, OsStr::new(LEGACY_NAME), Mode::Directory)?;
        if kind(&dir.metadata()?) != Kind::Folder { return Err(io::ErrorKind::NotADirectory.into()); }
        let rules = relative::open(&dir, OsStr::new(".gitignore"), Mode::LockedRead)?;
        let invalid = || io::Error::other("A área de recuperação antiga não pertence ao Phoenix ou foi alterada.");
        let meta = rules.metadata()?;
        if kind(&meta) != Kind::File || meta.len() != RULES.len() as u64 { return Err(invalid()); }
        let mut content = [0; RULES.len()];
        (&rules).read_exact(&mut content)?;
        if content != RULES { return Err(invalid()); }
        Ok(Self { dir, path: folder.join(LEGACY_NAME), _legacy_rules: Some(rules) })
    }
}

pub(super) struct TempRoot {
    dir: File,
    path: PathBuf,
}

impl TempRoot {
    pub fn open(create: bool) -> io::Result<Self> {
        let temp = env::temp_dir();
        let pins = guard_folders(&temp, &temp)?;
        let parent = pins.last().expect("pinned temp");
        static SID: LazyLock<io::Result<String>> = LazyLock::new(current_sid);
        let sid = SID.as_ref().map_err(|e| io::Error::other(e.to_string()))?;
        let name = format!("Phoenix IDE Recovery-{sid}");
        let name = OsStr::new(&name);
        let security = private_security(sid)?;
        let dir = match relative::open(parent, name, Mode::Anchor) {
            Err(e) if create && e.kind() == io::ErrorKind::NotFound => {
                match relative::open_with_security(parent, name, Mode::NewDirectory, PSECURITY_DESCRIPTOR(security.0)) {
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(e),
                }
                relative::open(parent, name, Mode::Anchor)?
            }
            result => result?,
        };
        if kind(&dir.metadata()?) != Kind::Folder { return Err(io::ErrorKind::NotADirectory.into()); }
        let acl = super::save::dacl(&dir)?;
        if acl_bytes(PSECURITY_DESCRIPTOR(acl.as_ptr().cast_mut().cast()))? != acl_bytes(PSECURITY_DESCRIPTOR(security.0))? {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "A pasta temporária de recuperação não é privada."));
        }
        Ok(Self { dir, path: temp.join(name) })
    }

    pub fn folder(&self, parent: &File, create: bool) -> io::Result<Staging> {
        // Key by the pinned directory, not the way this project spells its path.
        let id = relative::file_info(parent)?;
        let key = format!("{:08x}-{:08x}{:08x}", id.dwVolumeSerialNumber, id.nFileIndexHigh, id.nFileIndexLow);
        let name = OsStr::new(&key);
        let dir = match relative::open(&self.dir, name, Mode::Directory) {
            Err(e) if create && e.kind() == io::ErrorKind::NotFound => {
                match relative::open(&self.dir, name, Mode::NewDirectory) {
                    Ok(dir) => dir,
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => relative::open(&self.dir, name, Mode::Directory)?,
                    Err(e) => return Err(e),
                }
            }
            result => result?,
        };
        if kind(&dir.metadata()?) != Kind::Folder { return Err(io::ErrorKind::NotADirectory.into()); }
        Ok(Staging { dir, path: self.path.join(name), _legacy_rules: None })
    }
}

struct LocalMemory(*mut std::ffi::c_void);

impl Drop for LocalMemory {
    fn drop(&mut self) { unsafe { LocalFree(Some(HLOCAL(self.0))) }; }
}

fn current_sid() -> io::Result<String> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }?;
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    // TOKEN_USER plus the Windows maximum SID size, with native alignment.
    let mut data = [0usize; (size_of::<TOKEN_USER>() + 68).div_ceil(size_of::<usize>())];
    let mut length = 0;
    unsafe { GetTokenInformation(HANDLE(token.as_raw_handle()), TokenUser,
        Some(data.as_mut_ptr().cast()), size_of_val(&data) as u32, &mut length) }?;
    let user = unsafe { &*data.as_ptr().cast::<TOKEN_USER>() };
    let mut sid = PWSTR::null();
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid) }?;
    let _memory = LocalMemory(sid.0.cast());
    unsafe { sid.to_string() }.map_err(io::Error::other)
}

fn private_security(sid: &str) -> io::Result<LocalMemory> {
    // Recovery data can outlive a process. Do not inherit access from a shared TEMP.
    let sddl = HSTRING::from(format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{sid})"));
    let mut security = PSECURITY_DESCRIPTOR::default();
    unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&sddl, SDDL_REVISION_1, &mut security, None) }?;
    Ok(LocalMemory(security.0))
}

fn acl_bytes(descriptor: PSECURITY_DESCRIPTOR) -> io::Result<Vec<u8>> {
    let mut present = BOOL(0);
    let mut defaulted = BOOL(0);
    let mut acl = std::ptr::null_mut();
    unsafe { GetSecurityDescriptorDacl(descriptor, &mut present, &mut acl, &mut defaulted) }?;
    if !present.as_bool() || acl.is_null() { return Err(io::ErrorKind::PermissionDenied.into()); }
    Ok(unsafe { slice::from_raw_parts(acl.cast(), usize::from((*acl).AclSize)) }.to_vec())
}

/// Removing the exclusion while leaving crash artifacts behind would expose ignored
/// project contents even to ordinary `git add -A`. The entire area can be recycled.
pub(super) fn protect_rules(path: &Path) -> io::Result<()> {
    if path.file_name().and_then(OsStr::to_str).is_some_and(|s| s.eq_ignore_ascii_case(".gitignore"))
        && path.parent().and_then(Path::file_name).and_then(OsStr::to_str).is_some_and(|s| s.eq_ignore_ascii_case(LEGACY_NAME)) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Não remova isoladamente a proteção da área de recuperação."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::write_text;
    use std::fs;

    #[test]
    fn a_legacy_directory_with_user_data_no_longer_blocks_saves() {
        let project = tempfile::tempdir().unwrap();
        let root = project.path();
        let target = root.join("notes");
        fs::write(&target, "old").unwrap();
        let blocker = root.join(LEGACY_NAME);
        fs::create_dir(&blocker).unwrap();
        fs::write(blocker.join(".gitignore"), b"user rules").unwrap();
        assert!(matches!(write_text(root, &target, Some(b"old"), "saved").unwrap(), crate::files::WriteOutcome::Saved(_)));
        assert_eq!(fs::read(&target).unwrap(), b"saved");
        assert_eq!(fs::read(blocker.join(".gitignore")).unwrap(), b"user rules");
    }
}

/// IFileOperation resolves names, unlike the editor's handle-relative mutations. Keep
/// each receiving folder nonempty: Windows refuses a directory junction on a nonempty
/// directory. The other folders already contain the next pinned component.
pub(super) fn shell_anchor(parent: &File, folder: &Path, selected: &HashSet<&Path>) -> io::Result<File> {
    let existing = find_child(parent, |name, _| {
        if selected.contains(folder.join(name).as_path()) { return Ok(None); }
        Ok(relative::open(parent, name, Mode::Anchor).ok())
    })?;
    let anchor = match existing {
        Some(pin) => pin,
        None => {
            // DELETE_ON_CLOSE removes the empty anchor even if the process exits.
            tempfile::Builder::new().prefix(".phoenix-pin-").disable_cleanup(true)
                .make_in(folder, |name| relative::open(parent, relative::basename(name)?, Mode::TemporaryDirectory))?.into_file()
        }
    };
    if kind(&parent.metadata()?) != Kind::Folder { return Err(io::ErrorKind::NotADirectory.into()); }
    Ok(anchor)
}
