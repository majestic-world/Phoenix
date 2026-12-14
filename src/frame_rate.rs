//! Pace GPUI's normal Win32 paint requests, not input, layout or forced device recovery.
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::ValidateRect,
    UI::{
        Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{WM_NCDESTROY, WM_PAINT},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u16")]
pub(crate) struct FrameRate(u16);

impl Default for FrameRate {
    fn default() -> Self {
        Self(60)
    }
}

impl From<u16> for FrameRate {
    fn from(fps: u16) -> Self {
        Self::OPTIONS
            .iter()
            .find(|(rate, _)| rate.0 == fps)
            .map(|(rate, _)| *rate)
            .unwrap_or_default()
    }
}

impl FrameRate {
    pub(crate) const OPTIONS: [(Self, &'static str); 6] = [
        (Self(30), "30 FPS"),
        (Self(60), "60 FPS"),
        (Self(90), "90 FPS"),
        (Self(120), "120 FPS"),
        (Self(144), "144 FPS"),
        (Self(0), "Automático"),
    ];

    pub(crate) fn apply(self, window: &Window) -> Result<(), &'static str> {
        const ERROR: &str = "Não foi possível aplicar o limite de quadros nesta janela.";
        let handle = HasWindowHandle::window_handle(window).map_err(|_| ERROR)?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err(ERROR);
        };
        let hwnd = HWND(handle.hwnd.get() as _);
        let mut data = 0;
        // The UI thread owns this subclass and its clock until WM_NCDESTROY.
        // Never borrow the clock across a call that can dispatch more messages.
        unsafe {
            if GetWindowSubclass(hwnd, Some(paint_proc), 1, Some(&mut data)).as_bool() {
                *(data as *mut Clock) = Clock::new(self);
            } else {
                let clock = Box::into_raw(Box::new(Clock::new(self)));
                if !SetWindowSubclass(hwnd, Some(paint_proc), 1, clock as usize).as_bool() {
                    drop(Box::from_raw(clock));
                    return Err(ERROR);
                }
            }
        }
        Ok(())
    }
}

struct Clock {
    interval: Duration,
    next: Option<Instant>,
}

impl Clock {
    fn new(rate: FrameRate) -> Self {
        let interval = Duration::from_secs(1)
            .checked_div(rate.0.into())
            .unwrap_or_default();
        Self {
            interval,
            next: None,
        }
    }

    fn due(&mut self, now: Instant) -> bool {
        if self.interval.is_zero() {
            return true;
        }
        let deadline = self.next.unwrap_or(now);
        if now + Duration::from_millis(1) < deadline {
            return false;
        }
        // Keep phase across uneven refresh ratios (e.g. 60 on 144 Hz). After a
        // stall start fresh instead of spending accumulated slots in a burst.
        let next = deadline + self.interval;
        self.next = Some(if next <= now {
            now + self.interval
        } else {
            next
        });
        true
    }
}

unsafe extern "system" fn paint_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    let clock = data as *mut Clock;
    unsafe {
        match msg {
            WM_PAINT => {
                // gpui-pre-windows invalidates the HWND on every VSync. Acknowledge
                // early ticks without clearing GPUI's dirty state or queuing a timer.
                if !(*clock).due(Instant::now()) && ValidateRect(Some(hwnd), None).as_bool() {
                    return LRESULT(0);
                }
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(hwnd, Some(paint_proc), subclass);
                drop(Box::from_raw(clock));
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::{Clock, Duration, FrameRate, Instant};

    #[test]
    fn pacing_preserves_fractional_refresh_ratios_and_monitor_limits() {
        let start = Instant::now();
        for (hz, fps) in [
            (60, 60),
            (120, 30),
            (120, 60),
            (144, 60),
            (120, 90),
            (60, 120),
            (240, 144),
            (240, 0),
        ] {
            let mut clock = Clock::new(FrameRate(fps));
            let frames = (0..hz * 10)
                .filter(|&tick| {
                    let time = Duration::from_secs_f64(tick as f64 / hz as f64);
                    clock.due(start + time + Duration::from_micros((tick % 3) * 200))
                })
                .count();
            let expected = if fps == 0 { hz } else { hz.min(u64::from(fps)) };
            assert_eq!(frames as u64, expected * 10, "{fps} fps on {hz} Hz");
        }
    }

    #[test]
    fn stalls_do_not_accumulate_frames() {
        let start = Instant::now();
        let mut clock = Clock::new(FrameRate(60));
        assert!(clock.due(start));
        let resumed = start + Duration::from_secs(2);
        assert!(clock.due(resumed));
        assert!(!clock.due(resumed + Duration::from_millis(8)));
        assert!(clock.due(resumed + Duration::from_millis(17)));
    }
}
