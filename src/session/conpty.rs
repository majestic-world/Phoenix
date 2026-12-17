//! Use the system ConPTY on Windows 11 and Microsoft's redistributable on Windows 10.
//! The console and the job are both attached in the initial CreateProcessW.
use super::Size;
use crate::chat::process::{Child, Job, pipe};
use anyhow::{Context, Result, ensure};
use ntapi::ntrtl::RtlGetVersion;
use std::{
    env,
    ffi::OsStr,
    fs::File,
    mem::{forget, size_of, transmute},
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::Path,
    process::Command,
    sync::LazyLock,
};
use windows::{
    Win32::{
        Foundation::HANDLE,
        System::{
            Console::{COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole},
            LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
            SystemInformation::OSVERSIONINFOW,
        },
    },
    core::{HRESULT, Owned, PCWSTR, s},
};

const WINDOWS_11_BUILD: u32 = 22_000;

#[derive(Clone, Copy)]
enum Backend {
    System,
    Bundled(Bundled),
}

type Create = unsafe extern "system" fn(COORD, HANDLE, HANDLE, u32, *mut HPCON) -> HRESULT;
type Resize = unsafe extern "system" fn(HPCON, COORD) -> HRESULT;
type Close = unsafe extern "system" fn(HPCON);

#[derive(Clone, Copy)]
struct Bundled {
    create: Create,
    resize: Resize,
    close: Close,
}

impl Bundled {
    fn load(directory: &Path) -> Result<Self> {
        // Without OpenConsole the DLL silently falls back to the old system host.
        ensure!(directory.join("OpenConsole.exe").is_file(), "OpenConsole.exe não encontrado em {}", directory.display());
        let dll = directory.join("conpty.dll");
        let path: Vec<_> = dll.as_os_str().encode_wide().chain([0]).collect();
        // Use only the app's side-by-side DLL; dependencies can only come from System32.
        let module = unsafe { Owned::new(LoadLibraryExW(PCWSTR(path.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?) };
        let api = unsafe {
            type Export = unsafe extern "system" fn() -> isize;
            let create = GetProcAddress(*module, s!("ConptyCreatePseudoConsole")).context("ConptyCreatePseudoConsole")?;
            let resize = GetProcAddress(*module, s!("ConptyResizePseudoConsole")).context("ConptyResizePseudoConsole")?;
            let close = GetProcAddress(*module, s!("ConptyClosePseudoConsole")).context("ConptyClosePseudoConsole")?;
            Self {
                create: transmute::<Export, Create>(create),
                resize: transmute::<Export, Resize>(resize),
                close: transmute::<Export, Close>(close),
            }
        };
        // Keep the DLL referenced for the lifetime of the process, including all consoles.
        forget(module);
        Ok(api)
    }
}

fn requires_bundle(build: u32) -> bool {
    // Windows 10's inbox ConPTY drops CSI ... _ Win32 key records.
    build < WINDOWS_11_BUILD
}

fn windows_build() -> Result<u32> {
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // RtlGetVersion reports the real build, independent of the app's compatibility manifest.
    let status = unsafe { RtlGetVersion((&raw mut version).cast()) };
    ensure!(status >= 0, "Não foi possível consultar a build do Windows ({status:#x}).");
    Ok(version.dwBuildNumber)
}

fn system_backend() -> Result<Backend> {
    static BACKEND: LazyLock<Result<Backend>> = LazyLock::new(|| {
        if !requires_bundle(windows_build()?) {
            return Ok(Backend::System);
        }
        let exe = env::current_exe().context("Localizar o executável do Phoenix")?;
        let directory = exe.parent().context("Localizar a pasta do Phoenix")?.join("conpty");
        Bundled::load(&directory)
            .with_context(|| format!("Carregar o console do Windows 10 em {}. Reinstale o Phoenix para restaurar esses arquivos", directory.display()))
            .map(Backend::Bundled)
    });
    BACKEND.as_ref().copied().map_err(|error| anyhow::anyhow!("{error:#}"))
}

pub(super) struct Console {
    handle: HPCON,
    backend: Backend,
}

fn coordinates(size: Size) -> Result<COORD> {
    Ok(COORD { X: size.0.try_into()?, Y: size.1.try_into()? })
}

impl Console {
    pub(super) fn open(size: Size) -> Result<(Self, File, File)> {
        Self::open_with(size, system_backend()?)
    }

    fn open_with(size: Size, backend: Backend) -> Result<(Self, File, File)> {
        let (input, write) = pipe()?;
        let (read, output) = pipe()?;
        let size = coordinates(size)?;
        let input_handle = HANDLE(input.as_raw_handle());
        let output_handle = HANDLE(output.as_raw_handle());
        let handle = unsafe {
            match backend {
                // Preserve the existing resize and input flags on Windows 11.
                Backend::System => CreatePseudoConsole(size, input_handle, output_handle, 0x2 | 0x4),
                Backend::Bundled(api) => {
                    // OpenConsole accepts Win32 records without the old flags.
                    let mut console = HPCON::default();
                    (api.create)(size, input_handle, output_handle, 0, &mut console).ok().map(|()| console)
                }
            }
        }.context("Criar o console do Windows")?;
        Ok((Self { handle, backend }, read, write))
    }

    pub(super) fn resize(&self, size: Size) -> Result<()> {
        let size = coordinates(size)?;
        unsafe {
            match self.backend {
                Backend::System => ResizePseudoConsole(self.handle, size),
                Backend::Bundled(api) => (api.resize)(self.handle, size).ok(),
            }
        }?;
        Ok(())
    }

    pub(super) fn spawn<'a>(&self, exe: &Path, args: impl Iterator<Item = &'a OsStr>, directory: &Path, job: &Job, vars: Command) -> Result<Child> {
        job.spawn_console(self.handle, exe, args, directory, vars)
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        unsafe {
            match self.backend {
                Backend::System => ClosePseudoConsole(self.handle),
                Backend::Bundled(api) => (api.close)(self.handle),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{keys, session::environment};
    use gpui::Keystroke;
    use std::{io::{BufRead, BufReader, Write}, path::PathBuf, sync::mpsc, thread, time::Duration};

    #[test]
    fn only_inbox_builds_older_than_windows_11_need_the_bundle() {
        assert!(requires_bundle(19_045));
        assert!(requires_bundle(21_999));
        assert!(!requires_bundle(22_000));
        assert!(!requires_bundle(26_200));
    }

    #[test]
    #[ignore = "requires PHOENIX_TEST_CONPTY_DIR pointing to the packaged Microsoft runtime"]
    fn conpty_keyboard_records_reach_powershell_with_modifiers() -> Result<()> {
        let directory = PathBuf::from(env::var_os("PHOENIX_TEST_CONPTY_DIR").context("Set PHOENIX_TEST_CONPTY_DIR")?);
        let bundled = Backend::Bundled(Bundled::load(&directory)?);
        let system = (!requires_bundle(windows_build()?)).then(system_backend).transpose()?;
        if let Some(backend) = system {
            assert!(matches!(backend, Backend::System));
        }
        for (name, backend) in [("bundled", Some(bundled)), ("system", system)] {
            if let Some(backend) = backend {
                check_powershell(name, backend)?;
            }
        }
        Ok(())
    }

    fn check_powershell(name: &str, backend: Backend) -> Result<()> {
        let powershell = PathBuf::from(env::var_os("SystemRoot").context("SystemRoot")?)
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let (exe, vars) = environment::prepare(powershell.as_os_str())?;
        let (console, reader, mut writer) = Console::open_with(Size(80, 25), backend)?;
        let (ready, start) = mpsc::channel();
        let drain = thread::spawn(move || -> Result<Vec<u8>> {
            let mut reader = BufReader::new(reader);
            let mut transcript = Vec::new();
            let mut offset = 0;
            while reader.read_until(b'\n', &mut transcript)? != 0 {
                if transcript[offset..].windows(b"PHOENIX-READY".len()).any(|b| b == b"PHOENIX-READY") {
                    let _ = ready.send(());
                }
                offset = transcript.len();
            }
            Ok(transcript)
        });
        let job = Job::new()?;
        let script = "Write-Host 'PHOENIX-READY'; \
            $expected = 'Backspace:0','LeftArrow:Control','Tab:Shift','A:Alt','Enter:Shift','Enter:0'; \
            foreach ($want in $expected) { $key = [Console]::ReadKey($true); \
            $actual = '{0}:{1}' -f $key.Key,$key.Modifiers; \
            if ($actual -cne $want) { Write-Host ('Expected {0}, got {1}' -f $want,$actual); exit 5 } }; exit 0";
        let child = console.spawn(&exe, ["-NoProfile", "-Command", script].map(OsStr::new).into_iter(),
            &env::current_dir()?, &job, vars)?;
        let (send, done) = mpsc::channel();
        thread::spawn(move || { let _ = send.send(child.wait()); });
        let timeout = Duration::from_secs(8);
        let exit = (|| -> Result<u32> {
            start.recv_timeout(timeout).context("PowerShell did not start reading input")?;
            console.resize(Size(88, 27))?;
            for key in ["backspace", "ctrl-left", "shift-tab", "alt-a", "shift-enter", "enter"] {
                let key = Keystroke::parse(key).unwrap();
                writer.write_all(&keys::encode(&key, false).unwrap())?;
            }
            done.recv_timeout(timeout)?
        })();
        job.stop();
        drop(writer);
        drop(console);
        let transcript = drain.join().unwrap()?;
        let describe = || format!("{name} ConPTY: {}", String::from_utf8_lossy(&transcript));
        assert_eq!(exit.with_context(describe)?, 0, "{}", describe());
        Ok(())
    }
}
