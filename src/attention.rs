//! Background-only attention. The Shell owns presentation; no provider, polling or focus change.
use async_channel::Sender;
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    mem::size_of,
    process,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                DefSubclassProc, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_REALTIME, NIF_SHOWTIP,
                NIF_TIP, NIIF_LARGE_ICON, NIIF_RESPECT_QUIET_TIME, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIM_SETVERSION, NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT, NIN_BALLOONUSERCLICK,
                NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, RemoveWindowSubclass,
                SetWindowSubclass, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, FLASHW_TRAY, FLASHWINFO, FlashWindowEx,
                GetForegroundWindow, GetLastActivePopup, GetParent, GetWindowThreadProcessId,
                IsIconic, IsWindowVisible, LoadIconW, SW_RESTORE, SetForegroundWindow, SetTimer,
                ShowWindow, WM_APP, WM_LBUTTONUP, WM_NCDESTROY, WM_TIMER, WS_CHILD,
                WS_EX_NOPARENTNOTIFY,
            },
        },
    },
    core::{PCWSTR, w},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Chat(u64),
    Terminal(u64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Attention {
    Finished,
    Bell,
    Input,
    Failed,
    Exited,
}

/// One occurrence, shared by the desktop inbox and remote catalog even across reconnects.
#[derive(Clone, Copy)]
pub(crate) struct Notice {
    pub reason: Attention,
    pub serial: u64,
}

impl Notice {
    pub fn new(reason: Attention) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self { reason, serial: NEXT.fetch_add(1, Ordering::Relaxed) }
    }
}

impl Attention {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Finished => "Atividade concluída",
            Self::Bell => "Solicitação de atenção",
            Self::Input => "Resposta necessária",
            Self::Failed => "Falha na execução",
            Self::Exited => "Sessão encerrada",
        }
    }
}

const APP_NAME: &str = "Phoenix IDE";
const BELL_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Default)]
struct AttentionPolicy {
    // All entries expire in insertion order. A burst from one terminal cannot silence another.
    recent_bells: VecDeque<(Instant, HWND, Source)>,
}

impl AttentionPolicy {
    fn allow(&mut self, foreground: u32, target: HWND, origin: Source, event: Attention, now: Instant) -> bool {
        if !other_process(foreground) {
            return false;
        }
        if event != Attention::Bell {
            return true;
        }
        while self.recent_bells.front().is_some_and(|(at, _, _)| now.duration_since(*at) >= BELL_INTERVAL) {
            self.recent_bells.pop_front();
        }
        if self.recent_bells.len() >= 64 || self.recent_bells.iter().any(|(_, w, s)| *w == target && *s == origin) {
            return false;
        }
        self.recent_bells.push_back((now, target, origin));
        true
    }
}

fn foreground_pid() -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid
}

fn other_process(pid: u32) -> bool {
    // Windows can report no foreground window during activation changes. Fail closed then.
    pid != 0 && pid != process::id()
}

/// `source` is a public agent/terminal label, never a prompt, command, output or project path.
pub(crate) fn notify(window: &Window, source: &str, event: Attention, origin: Source, clicks: &Sender<Source>) {
    thread_local! { static POLICY: RefCell<AttentionPolicy> = RefCell::default(); }
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
    let target = HWND(handle.hwnd.get() as _);
    let foreground = foreground_pid();
    // Commit the rate limit before entering the Shell, which can dispatch messages reentrantly.
    if !POLICY.with_borrow_mut(|policy| policy.allow(foreground, target, origin, event, Instant::now())) {
        return;
    }
    if balloon(target, source, event, origin, clicks).is_err() && other_process(foreground_pid()) {
        unsafe {
            let _ = FlashWindowEx(&FLASHWINFO {
                cbSize: size_of::<FLASHWINFO>() as u32,
                hwnd: target,
                dwFlags: FLASHW_TRAY,
                uCount: 3,
                dwTimeout: 0,
            });
        }
    }
}

// A private, invisible child per balloon isolates its callbacks and timeout from GPUI and from
// other balloons. Windows destroys it when the target closes. No hook or timer survives it.
const SHELL_CALLBACK: u32 = WM_APP + 1;
const LIFETIME_TIMER: usize = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

thread_local! {
    static BALLOON_CLICKS: RefCell<HashMap<usize, (Source, Sender<Source>)>> = RefCell::default();
}

fn subclass_balloon(hwnd: HWND, origin: Source, clicks: &Sender<Source>) -> Result<(), &'static str> {
    if !unsafe { SetWindowSubclass(hwnd, Some(balloon_proc), 1, 0) }.as_bool() {
        return Err("SetWindowSubclass");
    }
    BALLOON_CLICKS.with_borrow_mut(|routes| routes.insert(hwnd.0 as usize, (origin, clicks.clone())));
    Ok(())
}

fn take_activation(hwnd: HWND) -> Option<(Source, Sender<Source>)> {
    BALLOON_CLICKS.try_with(|routes| routes.borrow_mut().remove(&(hwnd.0 as usize))).ok().flatten()
}

fn icon_id(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

fn wide<const N: usize>(parts: &[&str]) -> [u16; N] {
    let mut buffer = [0; N];
    let mut offset = 0;
    for c in parts.iter().flat_map(|part| part.chars()) {
        let end = offset + c.len_utf16();
        if end >= N || c == '\0' {
            break;
        }
        c.encode_utf16(&mut buffer[offset..end]);
        offset = end;
    }
    buffer
}

fn balloon(
    target: HWND, source: &str, event: Attention, origin: Source, clicks: &Sender<Source>,
) -> Result<HWND, &'static str> {
    unsafe {
        let module = GetModuleHandleW(None).map_err(|_| "GetModuleHandleW")?;
        // Resource 1 is Phoenix's executable icon. LoadIconW returns a shared handle.
        let icon = LoadIconW(Some(module.into()), PCWSTR(1usize as *const u16)).map_err(|_| "LoadIconW(resource 1)")?;
        let hwnd = CreateWindowExW(
            WS_EX_NOPARENTNOTIFY, w!("STATIC"), None, WS_CHILD, 0, 0, 0, 0,
            Some(target), None, Some(module.into()), None,
        ).map_err(|_| "CreateWindowExW")?;
        let mut data = icon_id(hwnd);
        data.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_MESSAGE;
        data.hIcon = icon;
        data.szTip = wide(&[APP_NAME]);
        data.uCallbackMessage = SHELL_CALLBACK;
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // Bound the lifetime even when Explorer restarts or never sends a dismissal callback.
        let result = (|| {
            subclass_balloon(hwnd, origin, clicks)?;
            if SetTimer(Some(hwnd), LIFETIME_TIMER, 60_000, None) == 0 {
                return Err("SetTimer");
            }
            if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                return Err("NIM_ADD");
            }
            if !Shell_NotifyIconW(NIM_SETVERSION, &data).as_bool() {
                return Err("NIM_SETVERSION");
            }
            if !other_process(foreground_pid()) {
                return Err("no other process in foreground");
            }
            // Don't queue a stale balloon to appear later while the user is back in Phoenix.
            data.uFlags = NIF_INFO | NIF_REALTIME;
            // LoadIconW returns SM_CXICON, not SM_CXSMICON. The Shell rejects a custom
            // balloon icon of this size with ERROR_INCORRECT_SIZE unless marked large.
            data.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON | NIIF_RESPECT_QUIET_TIME;
            data.hBalloonIcon = icon;
            data.szInfoTitle = wide(&[APP_NAME]);
            data.szInfo = wide(&[event.label(), ": ", source]);
            if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
                return Err("NIM_MODIFY");
            }
            Ok(hwnd)
        })();
        if result.is_err() {
            let _ = take_activation(hwnd);
            let _ = DestroyWindow(hwnd);
        }
        result
    }
}

unsafe extern "system" fn balloon_proc(
    hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, subclass: usize, _: usize,
) -> LRESULT {
    unsafe {
        let clicked = match msg {
            // Version 4 packs the notification code into LOWORD(lParam).
            SHELL_CALLBACK => match (lp.0 as u32) & 0xffff {
                WM_LBUTTONUP | NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => true,
                NIN_BALLOONHIDE | NIN_BALLOONTIMEOUT => false,
                _ => return LRESULT(0),
            },
            WM_TIMER if wp.0 == LIFETIME_TIMER => false,
            _ => {
                if msg == WM_NCDESTROY {
                    // Detach before Shell IPC: nested messages must not operate on a dying child.
                    let _ = take_activation(hwnd);
                    let _ = RemoveWindowSubclass(hwnd, Some(balloon_proc), subclass);
                    let _ = Shell_NotifyIconW(NIM_DELETE, &icon_id(hwnd));
                }
                return DefSubclassProc(hwnd, msg, wp, lp);
            }
        };

        // Take the route before window activation, which can dispatch messages reentrantly.
        if let Some((origin, clicks)) = take_activation(hwnd) {
            if clicked {
                if let Ok(target) = GetParent(hwnd) {
                    if IsIconic(target).as_bool() {
                        let _ = ShowWindow(target, SW_RESTORE);
                    }
                    let popup = GetLastActivePopup(target);
                    let _ = SetForegroundWindow(if IsWindowVisible(popup).as_bool() { popup } else { target });
                }
                let _ = clicks.try_send(origin);
            }
            let _ = DestroyWindow(hwnd);
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_channel::TryRecvError;
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, SendMessageW, WS_POPUP};

    fn fixture_hwnd(parent: Option<HWND>) -> HWND {
        let style = if parent.is_some() { WS_CHILD } else { WS_POPUP };
        unsafe {
            CreateWindowExW(
                WS_EX_NOPARENTNOTIFY, w!("STATIC"), None, style, 0, 0, 0, 0,
                parent, None, None, None,
            ).unwrap()
        }
    }

    #[test]
    fn native_dialog_and_unknown_foreground_suppress_without_spending_the_cooldown() {
        let mut p = AttentionPolicy::default();
        let w = HWND::default();
        let now = Instant::now();
        let chat = Source::Chat(1);
        for pid in [process::id(), 0] {
            assert!(!p.allow(pid, w, chat, Attention::Bell, now));
            assert!(!p.allow(pid, w, chat, Attention::Finished, now));
        }
        assert!(p.allow(process::id() + 1, w, chat, Attention::Bell, now));
    }

    #[test]
    fn repeated_bells_do_not_postpone_the_next_alert_or_hide_other_events() {
        let mut p = AttentionPolicy::default();
        let w = HWND::default();
        let pid = process::id() + 1;
        let now = Instant::now();
        let terminal = Source::Terminal(1);
        let chat = Source::Chat(1);
        assert!(p.allow(pid, w, terminal, Attention::Bell, now));
        let later = now + Duration::from_secs(9);
        assert!(!p.allow(pid, w, terminal, Attention::Bell, later));
        assert!(p.allow(pid, w, Source::Terminal(2), Attention::Bell, later));
        assert!(p.allow(pid, HWND(1usize as _), terminal, Attention::Bell, later));
        assert!(p.allow(pid, w, chat, Attention::Bell, later));
        assert!(p.allow(pid, w, chat, Attention::Input, later));
        assert!(p.allow(pid, w, chat, Attention::Input, later));
        assert!(p.allow(pid, w, terminal, Attention::Exited, later));
        assert!(p.allow(pid, w, terminal, Attention::Bell, later + Duration::from_secs(1)));
    }

    #[test]
    fn native_mouse_and_keyboard_activations_route_to_their_own_origin_once() {
        let (clicks, received) = async_channel::unbounded();
        // Standalone invisible fixtures exercise the subclass without asking Windows to focus an owner.
        let callbacks = [
            (NIN_BALLOONUSERCLICK, Source::Chat(1)),
            (NIN_KEYSELECT, Source::Chat(2)),
            (NIN_SELECT, Source::Terminal(1)),
            (WM_LBUTTONUP, Source::Terminal(2)),
        ].map(|(code, origin)| {
            let hwnd = fixture_hwnd(None);
            subclass_balloon(hwnd, origin, &clicks).unwrap();
            (hwnd, code, origin)
        });
        drop(clicks);
        for (hwnd, code, origin) in callbacks.into_iter().rev() {
            unsafe {
                SendMessageW(hwnd, SHELL_CALLBACK, None, Some(LPARAM((0x1_0000 | code) as isize)));
                assert!(!IsWindow(Some(hwnd)).as_bool());
            }
            assert_eq!(received.try_recv(), Ok(origin));
        }
        assert_eq!(received.try_recv(), Err(TryRecvError::Closed));
    }

    #[test]
    fn native_dismissal_and_owner_destruction_release_routes_without_activating() {
        let owner = fixture_hwnd(None);
        let (clicks, received) = async_channel::unbounded();
        let children = [Source::Chat(1), Source::Chat(2), Source::Terminal(1), Source::Terminal(2)]
            .map(|origin| {
                let hwnd = fixture_hwnd(Some(owner));
                subclass_balloon(hwnd, origin, &clicks).unwrap();
                hwnd
            });
        drop(clicks);
        unsafe {
            for (hwnd, code) in children.into_iter().zip([NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT]) {
                SendMessageW(hwnd, SHELL_CALLBACK, None, Some(LPARAM(code as isize)));
                assert!(!IsWindow(Some(hwnd)).as_bool());
            }
            SendMessageW(children[2], WM_TIMER, Some(WPARAM(LIFETIME_TIMER)), None);
            assert!(!IsWindow(Some(children[2])).as_bool());
            assert_eq!(received.try_recv(), Err(TryRecvError::Empty));
            DestroyWindow(owner).unwrap();
            assert!(!IsWindow(Some(children[3])).as_bool());
        }
        assert_eq!(received.try_recv(), Err(TryRecvError::Closed));
    }

    #[test]
    #[ignore = "explicit opt-in: submits a real Phoenix IDE notification to interactive Explorer"]
    fn native_shell_accepts_balloon_and_owner_close_cleans_up_without_activation() {
        unsafe {
            let owner = fixture_hwnd(None);
            let (clicks, received) = async_channel::unbounded();
            let child = balloon(owner, "Teste", Attention::Finished, Source::Chat(1), &clicks);
            let activated = foreground_pid() == process::id();
            DestroyWindow(owner).unwrap();
            assert!(!activated);
            assert!(!IsWindow(Some(child.expect("native delivery failed"))).as_bool());
            drop(clicks);
            assert_eq!(received.try_recv(), Err(TryRecvError::Closed));
        }
    }
}
