//! Critical error screen. A panic that takes Phoenix down leaves a report on disk and opens
//! it in a second Phoenix process: the failing one still has GPUI borrowed and is about to
//! abort, so it can neither draw nor pump window messages.
use crate::{
    PhoenixAssets,
    dialog::{Tone, badge},
    explorer::show_in_explorer,
    settings::fonts,
    theme::palette,
    title_bar,
    workspace::Preferences,
};
use gpui::{prelude::*, *};
use gpui_kit::component::scroll::ScrollableElement;
use std::{
    backtrace::Backtrace,
    cell::RefCell,
    env,
    ffi::OsStr,
    fmt::Write,
    fs, io,
    panic::{self, PanicHookInfo},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::{OnceLock, atomic::{AtomicBool, Ordering}},
    thread,
};
use windows::{
    Win32::{
        System::{
            Diagnostics::Debug::{
                EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, LPTOP_LEVEL_EXCEPTION_FILTER,
                SetUnhandledExceptionFilter,
            },
            LibraryLoader::GetModuleHandleW,
            SystemInformation::GetLocalTime,
        },
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, MB_ICONERROR, MB_SETFOREGROUND, MessageBoxW, SC_CLOSE,
        },
    },
    core::{HSTRING, w},
};

/// `phoenix.exe --crash-report <file>` shows that report instead of opening the IDE.
const ARGUMENT: &str = "--crash-report";
const STACK: &str = "\n\nPilha de chamadas:\n";
/// The exception code of a Rust panic under MSVC, shared with C++ exceptions.
const PANIC_EXCEPTION: i32 = 0xe06d_7363_u32 as i32;

thread_local! {
    /// The last panic on this thread, in case it turns out to be fatal.
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

static PREVIOUS_FILTER: OnceLock<LPTOP_LEVEL_EXCEPTION_FILTER> = OnceLock::new();

/// Report every panic that ends the process. Call it on the main thread. A panic on another
/// thread ends only that thread, with two exceptions. If it reaches a function that cannot
/// unwind, Rust panics a second time, just before aborting. If nothing up the stack catches
/// it, as on the Windows thread pool that runs GPUI's background tasks, it never unwinds and
/// goes straight to the unhandled exception filter.
pub(crate) fn install() {
    // SAFETY: `uncaught` has the required signature and lives as long as the process.
    let filter = unsafe { SetUnhandledExceptionFilter(Some(uncaught)) };
    let _ = PREVIOUS_FILTER.set(filter);
    let main = thread::current().id();
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        previous(info);
        // `PanicHookInfo::can_unwind` is unstable; this is core's wording for the abort.
        let aborting = info.payload_as_str().is_some_and(|text| text.starts_with("panic in a "));
        let report = aborting.then(last_panic).flatten().unwrap_or_else(|| describe(info));
        if aborting || thread::current().id() == main {
            present(&report);
        } else {
            let _ = LAST.try_with(|last| last.replace(Some(report)));
        }
    }));
}

fn last_panic() -> Option<String> {
    // `try_with`: a panic here, even while the thread is being torn down, would abort.
    LAST.try_with(RefCell::take).ok().flatten()
}

unsafe extern "system" fn uncaught(exception: *const EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows passes a valid exception that outlives this call.
    let code = unsafe { (*(*exception).ExceptionRecord).ExceptionCode };
    if code.0 == PANIC_EXCEPTION && let Some(report) = last_panic() {
        present(&report);
    }
    match PREVIOUS_FILTER.get() {
        // SAFETY: the filter this one replaced, called with the arguments it expects.
        Some(Some(previous)) => unsafe { previous(exception) },
        _ => EXCEPTION_CONTINUE_SEARCH,
    }
}

/// Only the first fatal panic counts; later ones are its consequences.
fn present(report: &str) {
    static REPORTED: AtomicBool = AtomicBool::new(false);
    if !REPORTED.swap(true, Ordering::Relaxed)
        && save(report).and_then(|path| open(&path)).is_err()
    {
        alert(report);
    }
}

fn describe(info: &PanicHookInfo) -> String {
    // SAFETY: plain reads of the clock and of this process's own module handle.
    let (now, base) = unsafe { (GetLocalTime(), GetModuleHandleW(None).unwrap_or_default()) };
    let mut report = info.payload_as_str().unwrap_or("Erro sem mensagem.").to_owned();
    report.push('\n');
    if let Some(location) = info.location() {
        let _ = write!(report, "\nLocal: {location}");
    }
    let _ = write!(
        report,
        "\nThread: {}\nVersão: {}\nData: {:04}-{:02}-{:02} {:02}:{:02}:{:02}\nEndereço base: {:p}",
        thread::current().name().unwrap_or("sem nome"),
        env!("CARGO_PKG_VERSION"),
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond,
        base.0,
    );
    // The alternate form keeps the address of every frame. Without the build's PDB there are
    // no names, and the addresses relative to the base are what locates the code.
    let _ = write!(report, "{STACK}{:#}", Backtrace::force_capture());
    report
}

fn save(report: &str) -> io::Result<PathBuf> {
    let write = |folder: PathBuf| {
        fs::create_dir_all(&folder)?;
        // SAFETY: a plain read of the clock.
        let now = unsafe { GetLocalTime() };
        let path = folder.join(format!(
            "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}_{}.txt",
            now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond, process::id(),
        ));
        fs::write(&path, report)?;
        Ok(path)
    };
    Preferences::path().map_err(io::Error::other)
        .and_then(|profile| write(profile.with_file_name("crashes")))
        .or_else(|_| write(env::temp_dir().join("Phoenix IDE")))
}

fn launch(arguments: &[&OsStr]) -> io::Result<()> {
    let child = Command::new(env::current_exe()?).args(arguments)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn()?;
    // Fails only when this process is not in front, and then there is nothing to pass on.
    // SAFETY: a plain Win32 call without pointers.
    let _ = unsafe { AllowSetForegroundWindow(child.id()) };
    Ok(())
}

fn open(report: &Path) -> io::Result<()> {
    launch(&[ARGUMENT.as_ref(), report.as_os_str()])
}

/// The plain Windows dialog, for when the screen itself cannot open.
fn alert(report: &str) {
    let summary = report.split(STACK).next().unwrap_or(report);
    let text = HSTRING::from(summary);
    // Its message loop would deliver messages to this thread's GPUI windows; give it a thread.
    let dialog = thread::Builder::new().spawn(move || {
        // SAFETY: both strings are NUL-terminated and outlive the call.
        unsafe { MessageBoxW(None, &text, w!("Phoenix IDE: erro crítico"), MB_ICONERROR | MB_SETFOREGROUND) };
    });
    if let Ok(dialog) = dialog {
        let _ = dialog.join();
    }
}

/// The report this process was started to show.
pub(crate) fn requested() -> Option<PathBuf> {
    let mut arguments = env::args_os().skip(1);
    (arguments.next()? == ARGUMENT).then(|| arguments.next()).flatten().map(PathBuf::from)
}

pub(crate) fn show(path: PathBuf) {
    let report = fs::read_to_string(&path)
        .unwrap_or_else(|error| format!("Não foi possível ler {}: {error}", path.display()));
    // Whatever broke Phoenix, such as the graphics driver, may break this window too.
    let fallback = report.clone();
    let shown = AtomicBool::new(false);
    panic::set_hook(Box::new(move |_| {
        if !shown.swap(true, Ordering::Relaxed) {
            alert(&fallback);
        }
    }));
    gpui_platform::application().with_assets(PhoenixAssets).run(move |cx| {
        gpui_kit::init(cx);
        Preferences::load().unwrap_or_default().apply_appearance(cx);
        fonts::init(fonts::DEFAULT_FAMILY, cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(760.), px(540.)), cx)),
            window_min_size: Some(size(px(600.), px(360.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Phoenix IDE: erro crítico".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            window.set_window_title("Phoenix IDE: erro crítico");
            cx.new(|cx| {
                let buttons = std::array::from_fn(|_| cx.focus_handle().tab_index(0).tab_stop(true));
                let screen = Screen { report: report.into(), path, buttons, copied: false, error: None };
                window.focus(&screen.buttons[REOPEN], cx);
                screen
            })
        })
        .expect("open crash report window");
        cx.activate(true);
    });
}

const COPY: usize = 0;
const FOLDER: usize = 1;
const CLOSE: usize = 2;
const REOPEN: usize = 3;

struct Screen {
    report: SharedString,
    path: PathBuf,
    buttons: [FocusHandle; 4],
    copied: bool,
    error: Option<SharedString>,
}

impl Screen {
    fn button(&self, index: usize, label: &'static str, window: &Window) -> Stateful<Div> {
        let p = palette();
        let focused = self.buttons[index].is_focused(window);
        let primary = index == REOPEN;
        let (fill, hover, ink) = if primary {
            (p.primary, p.primary_hover, p.button_text())
        } else {
            (p.raised, p.selected, p.text)
        };
        div()
            .id(("crash-action", index))
            .role(Role::Button)
            .aria_label(label)
            .track_focus(&self.buttons[index])
            .h(px(34.))
            .px(px(14.))
            .flex_none()
            .flex()
            .items_center()
            .rounded(px(8.))
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .bg(rgb(if focused { hover } else { fill }))
            .text_color(rgb(ink))
            .hover(move |s| s.bg(rgb(hover)))
            .child(label)
    }
}

impl Render for Screen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette();
        let caption = div().flex_none().flex().h(px(title_bar::HEIGHT))
            .child(div().id("crash-caption").flex_1().h_full().flex().items_center().pl(px(20.))
                .window_control_area(WindowControlArea::Drag)
                .text_color(rgb(p.muted)).child("Phoenix IDE"))
            .child(title_bar::control("caption-close", "Fechar", WindowControlArea::Close, SC_CLOSE, "icons/x.svg"));
        let header = div().flex_none().flex().items_center().gap(px(14.)).px(px(20.)).pb(px(16.))
            .child(badge("icons/triangle-alert.svg", Tone::Danger))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.))
                .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child("Erro crítico"))
                .child(div().text_color(rgb(p.muted))
                    .child("O Phoenix precisou fechar. Alterações não salvas podem ter sido perdidas.")));
        let report = div().flex_1().min_h_0().mx(px(20.)).rounded(px(8.)).overflow_hidden().bg(rgb(p.panel))
            .child(div().id("crash-report").size_full().overflow_y_scrollbar()
                .child(div().p(px(14.)).font_family("JetBrains Mono").line_height(px(19.)).child(self.report.clone())));
        let copy = self.button(COPY, if self.copied { "Copiado" } else { "Copiar relatório" }, window)
            .on_click(cx.listener(|view, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(view.report.to_string()));
                view.copied = true;
                cx.notify();
            }));
        let folder = self.button(FOLDER, "Abrir pasta", window)
            .on_click(cx.listener(|view, _, _, cx| {
                show_in_explorer(view.path.clone(), true, cx, |view: &mut Self, error, _| {
                    view.error = Some(format!("Não foi possível abrir o Explorador: {error}").into());
                });
            }));
        let close = self.button(CLOSE, "Fechar", window).on_click(|_, _, cx| cx.quit());
        let reopen = self.button(REOPEN, "Reabrir o Phoenix", window)
            .on_click(cx.listener(|view, _, _, cx| match launch(&[]) {
                Ok(()) => cx.quit(),
                Err(error) => {
                    view.error = Some(format!("Não foi possível reabrir o Phoenix: {error}").into());
                    cx.notify();
                }
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(p.frame))
            .text_color(rgb(p.text))
            .text_size(px(13.))
            .on_key_down(|event, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.quit();
                }
            })
            .child(caption)
            .child(header)
            .child(report)
            .children(self.error.clone().map(|error| {
                div().flex_none().px(px(20.)).pt(px(10.)).text_color(rgb(p.danger_ink)).child(error)
            }))
            .child(div().flex_none().flex().items_center().gap(px(8.)).p(px(20.))
                .child(copy).child(folder).child(div().flex_1()).child(close).child(reopen))
    }
}

#[cfg(test)]
mod tests {
    use super::{STACK, install};
    use std::{env, ffi::c_void, fs, process::{Command, Stdio}, thread, time::Duration};
    use windows::Win32::System::Threading::{PTP_CALLBACK_INSTANCE, TrySubmitThreadpoolCallback};

    const CASE: &str = "PHOENIX_TEST_CRASH";

    extern "C" fn cannot_unwind() {
        panic!("falha de fundo");
    }

    unsafe extern "system" fn pool_task(_: PTP_CALLBACK_INSTANCE, _: *mut c_void) {
        cannot_unwind();
    }

    #[test]
    #[ignore = "crashes on purpose; run by the tests below"]
    fn crashing_child() {
        let Ok(case) = env::var(CASE) else { return };
        install();
        match case.as_str() {
            "main" => panic!("falha principal"),
            "abort" => { let _ = thread::spawn(|| cannot_unwind()).join(); }
            "pool" => {
                // SAFETY: the callback ignores its context.
                unsafe { TrySubmitThreadpoolCallback(Some(pool_task), None, None) }.unwrap();
                thread::sleep(Duration::from_secs(20));
            }
            _ => assert!(thread::spawn(|| panic!("falha contida")).join().is_err()),
        }
    }

    /// The reports a child process leaves, and whether it survived.
    fn crash(case: &str) -> (Vec<String>, bool) {
        let profile = tempfile::tempdir().unwrap();
        let status = Command::new(env::current_exe().unwrap())
            .args(["--ignored", "--exact", "crash::tests::crashing_child"])
            .env(CASE, case).env("LOCALAPPDATA", profile.path())
            .stdout(Stdio::null()).stderr(Stdio::null())
            .status().unwrap();
        let reports = ignore::Walk::new(profile.path()).map(Result::unwrap)
            .filter(|entry| entry.path().parent().is_some_and(|folder| folder.ends_with("crashes")))
            .map(|entry| fs::read_to_string(entry.path()).unwrap())
            .collect();
        (reports, status.success())
    }

    #[test]
    fn a_main_thread_panic_is_reported_with_message_location_and_stack() {
        let (reports, survived) = crash("main");
        assert!(!survived);
        let [report] = reports.as_slice() else { panic!("expected one report: {reports:?}") };
        assert!(report.starts_with("falha principal\n"), "{report}");
        assert!(report.contains("crash.rs:") && report.contains(STACK), "{report}");
    }

    #[test]
    fn a_fatal_panic_on_another_thread_reports_the_original_message() {
        for case in ["abort", "pool"] {
            let (reports, survived) = crash(case);
            assert!(!survived, "{case}");
            let [report] = reports.as_slice() else { panic!("{case}: expected one report: {reports:?}") };
            assert!(report.starts_with("falha de fundo\n"), "{case}: {report}");
        }
    }

    #[test]
    fn a_panic_that_only_ends_its_thread_is_not_a_crash() {
        assert_eq!(crash("contained"), (Vec::new(), true));
    }
}
