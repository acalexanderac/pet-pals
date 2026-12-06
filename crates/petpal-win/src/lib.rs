#![cfg(windows)]

use std::cell::RefCell;
use std::ffi::OsString;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use petpal_core::{
    ActionKind, Caps, Desktop, Engine, Event, MenuCmd, Monitor, Out, PerchMode, PersonalityPreset,
    PetBundle, PointerEv, PxPoint, Rect, ScaleMode, ToyKind, WinInfo, WinState,
};
use windows_sys::Win32::Foundation::{
    COLORREF, ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT,
    RECT, SIZE, WPARAM,
};
use windows_sys::core::BOOL;
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateBitmap,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    EnumDisplayMonitors, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO,
    SelectObject,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
    PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetProcessInformation,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, LASTINPUTINFO, ReleaseCapture, SetCapture,
};
use windows_sys::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, HDROP, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD,
    NIM_DELETE, NOTIFYICONDATAW, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    SHQueryUserNotificationState, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CS_DBLCLKS, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_UNCLOAKED,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, FindWindowW, GA_ROOT, GWL_EXSTYLE,
    GWL_STYLE, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow, GetMessageW,
    GetWindowLongW, GetWindowThreadProcessId, HICON, HWND_TOPMOST, ICONINFO, IDC_HAND, IsIconic,
    IsWindow, IsWindowVisible, IsZoomed, KillTimer, LoadCursorW, MA_NOACTIVATE, MF_CHECKED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, OBJID_WINDOW, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW, SetCoalescableTimer, SetForegroundWindow,
    SetWindowDisplayAffinity, SetWindowPos, ShowWindow, TIMERV_DEFAULT_COALESCING, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, ULW_ALPHA,
    UpdateLayeredWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_COPYDATA, WM_DESTROY, WM_DISPLAYCHANGE, WM_DROPFILES,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSEXW,
    WS_CAPTION, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WINDOW_CLASS: &str = "PetPalsOverlayWindow_v1";
const TOY_WINDOW_CLASS: &str = "PetPalsToyWindow_v1";
const MUTEX_NAME: &str = "Local\\PetPals_SingleInstance_v1";

// Stable Win32 ABI constants
const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;
const PBT_APMSUSPEND: u32 = 0x0004;
const PBT_APMRESUMEAUTOMATIC: u32 = 0x0012;
const WTS_SESSION_LOCK: u32 = 0x7;
const WTS_SESSION_UNLOCK: u32 = 0x8;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_MBUTTONUP: u32 = 0x0208;
const WS_THICKFRAME: u32 = 0x0004_0000;

const TIMER_TICK_ID: usize = 1;
const TRAY_UID: u32 = 1001;
const WM_APP_TRAY: u32 = WM_APP + 1;
const WM_APP_REPOSITION: u32 = WM_APP + 2;
const WM_APP_TARGET_DRAG: u32 = WM_APP + 3;
const COPYDATA_LOAD_PET: usize = 0x5045_5450; // "PETP"

// Menu command IDs
const CMD_ACT_IDLE: u32 = 101;
const CMD_ACT_SIT: u32 = 102;
const CMD_ACT_SLEEP: u32 = 103;
const CMD_ACT_PLAY: u32 = 104;
const CMD_ACT_ZOOMIN: u32 = 105;
const CMD_PERCH_WINDOW: u32 = 201;
const CMD_PERCH_TASKBAR: u32 = 202;
const CMD_PERS_VELCRO: u32 = 301;
const CMD_PERS_CHILL: u32 = 302;
const CMD_PERS_GREMLIN: u32 = 303;
const CMD_SCALE_AUTO: u32 = 400;
const CMD_SCALE_2X: u32 = 402;
const CMD_SCALE_3X: u32 = 403;
const CMD_SCALE_4X: u32 = 404;
const CMD_TOGGLE_CAPTURE: u32 = 501;
const CMD_TOGGLE_HALO: u32 = 502;
const CMD_TOGGLE_PAUSE: u32 = 503;
const CMD_SHOO: u32 = 504;
const CMD_OPEN_FILE: u32 = 601;
const CMD_RESET_DEFAULT: u32 = 602;
const CMD_TOY_BALL: u32 = 701;
const CMD_TOY_YARN: u32 = 702;
const CMD_TOY_BONE: u32 = 703;
const CMD_TOY_FISH: u32 = 704;
const CMD_TOY_CLEAR: u32 = 709;
const CMD_QUIT: u32 = 999;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn now_ms() -> u64 {
    unsafe { GetTickCount64() }
}

struct DibSurface {
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    w: u32,
    h: u32,
}

impl DibSurface {
    fn new(w: u32, h: u32) -> Result<Self, String> {
        unsafe {
            let mem_dc = CreateCompatibleDC(null_mut());
            if mem_dc.is_null() {
                return Err("CreateCompatibleDC failed".into());
            }
            let mut surf = Self {
                mem_dc,
                bitmap: null_mut(),
                old_obj: null_mut(),
                bits: null_mut(),
                w: 0,
                h: 0,
            };
            surf.ensure_size(w, h)?;
            Ok(surf)
        }
    }

    fn ensure_size(&mut self, w: u32, h: u32) -> Result<(), String> {
        if self.w == w && self.h == h && !self.bitmap.is_null() {
            return Ok(());
        }
        unsafe {
            if !self.bitmap.is_null() {
                SelectObject(self.mem_dc, self.old_obj);
                DeleteObject(self.bitmap as HGDIOBJ);
                self.bitmap = null_mut();
                self.bits = null_mut();
            }
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut bits: *mut core::ffi::c_void = null_mut();
            let bmp = CreateDIBSection(
                self.mem_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                null_mut(),
                0,
            );
            if bmp.is_null() || bits.is_null() {
                return Err("CreateDIBSection failed".into());
            }
            let old = SelectObject(self.mem_dc, bmp as HGDIOBJ);
            self.bitmap = bmp;
            self.old_obj = old;
            self.bits = bits as *mut u32;
            self.w = w;
            self.h = h;
            Ok(())
        }
    }

    fn slice_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) }
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.bitmap.is_null() {
                SelectObject(self.mem_dc, self.old_obj);
                DeleteObject(self.bitmap as HGDIOBJ);
            }
            if !self.mem_dc.is_null() {
                DeleteDC(self.mem_dc);
            }
        }
    }
}

struct WinDesktop {
    own_hwnd: HWND,
    toy_hwnd: HWND,
    monitors: Vec<Monitor>,
    target: Option<WinInfo>,
    target_dragging: bool,
}

impl WinDesktop {
    fn new(own_hwnd: HWND, toy_hwnd: HWND) -> Self {
        let mut d = Self {
            own_hwnd,
            toy_hwnd,
            monitors: Vec::new(),
            target: None,
            target_dragging: false,
        };
        d.refresh_monitors();
        d.refresh_target();
        d
    }

    fn refresh_monitors(&mut self) {
        self.monitors.clear();
        unsafe extern "system" fn enum_proc(
            hmon: HMONITOR,
            _hdc: HDC,
            _rc: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            let list = unsafe { &mut *(lparam as *mut Vec<Monitor>) };
            let mut info: MONITORINFO = unsafe { zeroed() };
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if unsafe { GetMonitorInfoW(hmon, &mut info) } != 0 {
                let mut dpi_x = 96u32;
                let mut dpi_y = 96u32;
                let _ = unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
                list.push(Monitor {
                    rect: Rect {
                        left: info.rcMonitor.left,
                        top: info.rcMonitor.top,
                        right: info.rcMonitor.right,
                        bottom: info.rcMonitor.bottom,
                    },
                    work: Rect {
                        left: info.rcWork.left,
                        top: info.rcWork.top,
                        right: info.rcWork.right,
                        bottom: info.rcWork.bottom,
                    },
                    dpi: dpi_x.max(72),
                    primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
                });
            }
            1
        }
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                null(),
                Some(enum_proc),
                (&mut self.monitors as *mut Vec<Monitor>) as LPARAM,
            );
        }
    }

    fn refresh_target(&mut self) -> Option<HWND> {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_null() {
                self.target = None;
                return None;
            }
            let root = GetAncestor(fg, GA_ROOT);
            let hwnd = if root.is_null() { fg } else { root };
            if hwnd == self.own_hwnd || hwnd == self.toy_hwnd {
                return None;
            }
            if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 {
                self.target = None;
                return None;
            }
            if is_shell_class(hwnd) {
                self.target = None;
                return None;
            }
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & WS_EX_TOOLWINDOW) != 0 {
                // Keep perching on current target if it's still alive; otherwise fall back to taskbar.
                if let Some(prev) = self.target {
                    let prev_hwnd = prev.id as usize as HWND;
                    if IsWindow(prev_hwnd) == 0 || IsWindowVisible(prev_hwnd) == 0 {
                        self.target = None;
                    }
                }
                return None;
            }
            let mut cloaked: u32 = 0;
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                &mut cloaked as *mut u32 as *mut core::ffi::c_void,
                size_of::<u32>() as u32,
            );
            if cloaked != 0 {
                self.target = None;
                return None;
            }
            if IsIconic(hwnd) != 0 {
                self.target = Some(WinInfo {
                    id: hwnd as usize as u64,
                    frame: Rect::default(),
                    state: WinState::Minimized,
                    is_dragging: false,
                });
                return Some(hwnd);
            }

            let mut rc: RECT = zeroed();
            let hr = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                &mut rc as *mut RECT as *mut core::ffi::c_void,
                size_of::<RECT>() as u32,
            );
            if hr != 0 {
                self.target = None;
                return None;
            }
            let frame = Rect {
                left: rc.left,
                top: rc.top,
                right: rc.right,
                bottom: rc.bottom,
            };
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let zoomed = IsZoomed(hwnd) != 0;
            // Only treat a non-maximized, non-resizable, captionless window covering the ENTIRE monitor
            // (including taskbar) as true borderless fullscreen. Electron/Chromium/custom-chrome apps
            // retain WS_THICKFRAME (or IsZoomed) so Alt+Tabbing to them never hides the pet!
            let is_borderless_fullscreen = !zoomed
                && (style & WS_CAPTION) == 0
                && (style & WS_THICKFRAME) == 0
                && self.monitors.iter().any(|m| {
                    frame.left <= m.rect.left
                        && frame.top <= m.rect.top
                        && frame.right >= m.rect.right
                        && frame.bottom >= m.rect.bottom
                        && m.work.bottom < m.rect.bottom
                });
            let state = if is_borderless_fullscreen {
                WinState::Fullscreen
            } else if zoomed {
                WinState::Maximized
            } else {
                WinState::Normal
            };

            self.target = Some(WinInfo {
                id: hwnd as usize as u64,
                frame,
                state,
                is_dragging: self.target_dragging,
            });
            Some(hwnd)
        }
    }
}

impl Desktop for WinDesktop {
    fn caps(&self) -> Caps {
        Caps {
            perch_on_windows: true,
            alpha_hit_test: true,
            capture_exclusion: true,
            fullscreen_detect: true,
        }
    }

    fn monitors(&self) -> &[Monitor] {
        &self.monitors
    }

    fn target(&self) -> Option<WinInfo> {
        self.target
    }

    fn quiet_mode(&self) -> bool {
        if let Some(t) = self.target {
            if t.state == WinState::Fullscreen {
                return true;
            }
        }
        unsafe {
            let mut state = 0i32;
            if SHQueryUserNotificationState(&mut state) == 0 {
                // Only auto-hide on exclusive D3D fullscreen games or Windows Presentation Mode.
                // Never hide on QUNS_BUSY (2), which Windows reports constantly during normal desktop use!
                return state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE;
            }
        }
        false
    }

    fn afk_ms(&self) -> u64 {
        unsafe {
            let mut info: LASTINPUTINFO = zeroed();
            info.cbSize = size_of::<LASTINPUTINFO>() as u32;
            if GetLastInputInfo(&mut info) != 0 {
                let now32 = (GetTickCount64() & 0xFFFF_FFFF) as u32;
                return now32.wrapping_sub(info.dwTime) as u64;
            }
        }
        0
    }

    fn cursor(&self) -> Option<PxPoint> {
        unsafe {
            let mut pt: POINT = zeroed();
            if GetCursorPos(&mut pt) != 0 {
                Some(PxPoint { x: pt.x, y: pt.y })
            } else {
                None
            }
        }
    }
}

fn is_shell_class(hwnd: HWND) -> bool {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return false;
    }
    let name = String::from_utf16_lossy(&buf[..len as usize]);
    matches!(
        name.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow"
            | "Xaml_WindowedPopupClass"
            | "MultitaskingViewFrame"
            | "ForegroundStaging"
            | "TaskSwitcherWnd"
            | "TaskListThumbnailWnd"
            | "NotifyIconOverflowWindow"
            | "Shell_InputSwitchTopLevelWindow"
    )
}

struct AppState {
    hwnd: HWND,
    toy_hwnd: HWND,
    engine: Engine,
    desktop: WinDesktop,
    surface: DibSurface,
    toy_surface: DibSurface,
    tray_icon: HICON,
    taskbar_created_msg: u32,
    global_hooks: Vec<HWINEVENTHOOK>,
    target_hook: HWINEVENTHOOK,
    hooked_target: HWND,
    last_fg_hwnd: HWND,
    reposition_queued: bool,
    dragging_pet: bool,
    dragging_toy: bool,
    last_visible: bool,
    last_toy_visible: bool,
    last_capture_excluded: bool,
    current_timer_ms: Option<u32>,
}

thread_local! {
    static APP: RefCell<Option<Box<AppState>>> = const { RefCell::new(None) };
}

impl AppState {
    fn apply_out(&mut self, out: Out) {
        if out.capture_excluded != self.last_capture_excluded {
            self.last_capture_excluded = out.capture_excluded;
            let affinity = if out.capture_excluded {
                WDA_EXCLUDEFROMCAPTURE
            } else {
                WDA_NONE
            };
            unsafe {
                let _ = SetWindowDisplayAffinity(self.hwnd, affinity);
                let _ = SetWindowDisplayAffinity(self.toy_hwnd, affinity);
            }
        }

        if !out.visible {
            if self.last_visible {
                self.last_visible = false;
                unsafe {
                    ShowWindow(self.hwnd, SW_HIDE);
                }
            }
            if self.last_toy_visible {
                self.last_toy_visible = false;
                unsafe {
                    ShowWindow(self.toy_hwnd, SW_HIDE);
                }
            }
            self.schedule_timer(out.next_wake_ms);
            return;
        }

        let size_changed = out.size.w != self.surface.w || out.size.h != self.surface.h;
        if size_changed {
            let _ = self.surface.ensure_size(out.size.w, out.size.h);
        }

        if out.dirty_pixels || size_changed {
            self.engine.render_current_frame(self.surface.slice_mut());
        }

        if out.dirty_pixels || out.dirty_place || size_changed || !self.last_visible {
            let pt_dst = POINT {
                x: out.origin.x,
                y: out.origin.y,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let sz = SIZE {
                cx: out.size.w as i32,
                cy: out.size.h as i32,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: out.opacity,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            unsafe {
                UpdateLayeredWindow(
                    self.hwnd,
                    null_mut(),
                    &pt_dst,
                    &sz,
                    self.surface.mem_dc,
                    &pt_src,
                    0 as COLORREF,
                    &blend,
                    ULW_ALPHA,
                );
                if !self.last_visible {
                    self.last_visible = true;
                    ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    );
                }
            }
        }

        // Apply optional interactive desktop toy window state.
        if !out.toy.visible {
            if self.last_toy_visible {
                self.last_toy_visible = false;
                unsafe {
                    ShowWindow(self.toy_hwnd, SW_HIDE);
                }
            }
        } else {
            let toy_size_changed =
                out.toy.size.w != self.toy_surface.w || out.toy.size.h != self.toy_surface.h;
            if toy_size_changed {
                let _ = self.toy_surface.ensure_size(out.toy.size.w, out.toy.size.h);
            }
            if out.toy.dirty_pixels || toy_size_changed || !self.last_toy_visible {
                self.engine.render_current_toy(self.toy_surface.slice_mut());
            }
            if out.toy.dirty_pixels || out.toy.dirty_place || toy_size_changed || !self.last_toy_visible {
                let pt_dst = POINT {
                    x: out.toy.origin.x,
                    y: out.toy.origin.y,
                };
                let pt_src = POINT { x: 0, y: 0 };
                let sz = SIZE {
                    cx: out.toy.size.w as i32,
                    cy: out.toy.size.h as i32,
                };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: out.opacity,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                unsafe {
                    UpdateLayeredWindow(
                        self.toy_hwnd,
                        null_mut(),
                        &pt_dst,
                        &sz,
                        self.toy_surface.mem_dc,
                        &pt_src,
                        0 as COLORREF,
                        &blend,
                        ULW_ALPHA,
                    );
                    if !self.last_toy_visible {
                        self.last_toy_visible = true;
                        ShowWindow(self.toy_hwnd, SW_SHOWNOACTIVATE);
                        SetWindowPos(
                            self.toy_hwnd,
                            HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                        );
                    }
                }
            }
        }

        self.schedule_timer(out.next_wake_ms);
    }

    fn ensure_topmost(&self) {
        unsafe {
            if self.last_visible {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
            if self.last_toy_visible {
                SetWindowPos(
                    self.toy_hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
    }

    fn reassert_topmost_if_fg_changed(&mut self) {
        let fg = unsafe { GetForegroundWindow() };
        if fg != self.last_fg_hwnd && fg != self.hwnd && fg != self.toy_hwnd {
            self.last_fg_hwnd = fg;
            self.ensure_topmost();
        }
    }

    fn schedule_timer(&mut self, next_ms: Option<u32>) {
        if next_ms == self.current_timer_ms {
            return;
        }
        unsafe {
            match next_ms {
                Some(ms) => {
                    SetCoalescableTimer(
                        self.hwnd,
                        TIMER_TICK_ID,
                        ms.max(16),
                        None,
                        TIMERV_DEFAULT_COALESCING,
                    );
                }
                None => {
                    KillTimer(self.hwnd, TIMER_TICK_ID);
                }
            }
        }
        self.current_timer_ms = next_ms;
    }

    fn rehook_target_window(&mut self, target_hwnd: Option<HWND>) {
        let new_hwnd = target_hwnd.unwrap_or(null_mut());
        if new_hwnd == self.hooked_target {
            return;
        }
        unsafe {
            if !self.target_hook.is_null() {
                UnhookWinEvent(self.target_hook);
                self.target_hook = null_mut();
            }
            self.hooked_target = new_hwnd;
            if !new_hwnd.is_null() {
                let mut pid = 0u32;
                let tid = GetWindowThreadProcessId(new_hwnd, &mut pid);
                if pid != 0 {
                    self.target_hook = SetWinEventHook(
                        EVENT_OBJECT_DESTROY,
                        EVENT_OBJECT_UNCLOAKED,
                        null_mut(),
                        Some(win_event_proc),
                        pid,
                        tid,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    );
                }
            }
            // Re-assert TOPMOST even when target switches to None (Taskbar / Desktop / Alt+Tab).
            self.ensure_topmost();
        }
    }

    fn add_tray_icon(&self) {
        let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = self.tray_icon;
        let tip = format!("Pet Pals — {}", self.engine.pet().manifest.name);
        for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
            *dst = src;
        }
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &nid);
        }
    }

    fn remove_tray_icon(&self) {
        let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = TRAY_UID;
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    fn try_load_path(&mut self, path: &Path) {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(bundle) = PetBundle::load_bytes(&bytes) {
                let out = self.engine.load_pet(bundle, now_ms(), &self.desktop);
                self.apply_out(out);
            }
        }
    }

    fn menu_snapshot(&self) -> MenuSnapshot {
        MenuSnapshot {
            hwnd: self.hwnd,
            action: self.engine.action(),
            perch_mode: self.engine.perch_mode(),
            personality: self.engine.personality(),
            scale_mode: self.engine.scale_mode(),
            active_toy: self.engine.active_toy(),
            capture_excluded: self.engine.capture_excluded(),
            sticker_halo: self.engine.sticker_halo(),
            paused: self.engine.paused(),
        }
    }

    fn dispatch_menu_cmd(&mut self, cmd: u32) {
        let now = now_ms();
        let mapped = match cmd {
            CMD_ACT_IDLE => Some(MenuCmd::ForceAction(ActionKind::Idle)),
            CMD_ACT_SIT => Some(MenuCmd::ForceAction(ActionKind::Sit)),
            CMD_ACT_SLEEP => Some(MenuCmd::ForceAction(ActionKind::Sleep)),
            CMD_ACT_PLAY => Some(MenuCmd::ForceAction(ActionKind::Play)),
            CMD_ACT_ZOOMIN => Some(MenuCmd::ForceAction(ActionKind::Zoomin)),
            CMD_PERCH_WINDOW => Some(MenuCmd::SetPerchMode(PerchMode::ActiveWindow)),
            CMD_PERCH_TASKBAR => Some(MenuCmd::SetPerchMode(PerchMode::TaskbarOnly)),
            CMD_PERS_VELCRO => Some(MenuCmd::SetPersonality(PersonalityPreset::Velcro)),
            CMD_PERS_CHILL => Some(MenuCmd::SetPersonality(PersonalityPreset::Chill)),
            CMD_PERS_GREMLIN => Some(MenuCmd::SetPersonality(PersonalityPreset::Gremlin)),
            CMD_SCALE_AUTO => Some(MenuCmd::SetScale(ScaleMode::Auto)),
            CMD_SCALE_2X => Some(MenuCmd::SetScale(ScaleMode::Fixed(2))),
            CMD_SCALE_3X => Some(MenuCmd::SetScale(ScaleMode::Fixed(3))),
            CMD_SCALE_4X => Some(MenuCmd::SetScale(ScaleMode::Fixed(4))),
            CMD_TOY_BALL => Some(MenuCmd::ThrowToy(ToyKind::Ball)),
            CMD_TOY_YARN => Some(MenuCmd::ThrowToy(ToyKind::Yarn)),
            CMD_TOY_BONE => Some(MenuCmd::ThrowToy(ToyKind::Bone)),
            CMD_TOY_FISH => Some(MenuCmd::ThrowToy(ToyKind::Fish)),
            CMD_TOY_CLEAR => Some(MenuCmd::ClearToy),
            CMD_TOGGLE_CAPTURE => Some(MenuCmd::ToggleCaptureExcluded),
            CMD_TOGGLE_HALO => Some(MenuCmd::ToggleHalo),
            CMD_TOGGLE_PAUSE => Some(MenuCmd::TogglePaused),
            CMD_SHOO => Some(MenuCmd::Shoo),
            CMD_RESET_DEFAULT => Some(MenuCmd::ResetDefaultPet),
            CMD_QUIT => {
                unsafe {
                    PostQuitMessage(0);
                }
                None
            }
            _ => None,
        };
        if let Some(m) = mapped {
            let out = self.engine.step(Event::Menu { now_ms: now, cmd: m }, &self.desktop);
            self.apply_out(out);
        }
    }
}

#[derive(Clone, Copy)]
struct MenuSnapshot {
    hwnd: HWND,
    action: ActionKind,
    perch_mode: PerchMode,
    personality: PersonalityPreset,
    scale_mode: ScaleMode,
    active_toy: Option<ToyKind>,
    capture_excluded: bool,
    sticker_halo: bool,
    paused: bool,
}

/// Runs the modal popup menu completely OUTSIDE any `APP` RefCell borrow so that
/// nested Win32 messages (WM_TIMER, WM_INITMENUPOPUP, etc.) never hit a borrow panic.
fn show_context_menu_unborrowed() {
    let snap = APP.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|b| b.as_ref().map(|a| a.menu_snapshot()))
    });
    let Some(snap) = snap else {
        return;
    };

    let cmd = unsafe {
        let menu = CreatePopupMenu();
        let check = |cond: bool| if cond { MF_STRING | MF_CHECKED } else { MF_STRING | MF_UNCHECKED };

        let toy_menu = CreatePopupMenu();
        append_item(toy_menu, check(snap.active_toy == Some(ToyKind::Ball)), CMD_TOY_BALL, "Throw Tennis Ball");
        append_item(toy_menu, check(snap.active_toy == Some(ToyKind::Yarn)), CMD_TOY_YARN, "Throw Yarn Ball");
        append_item(toy_menu, check(snap.active_toy == Some(ToyKind::Bone)), CMD_TOY_BONE, "Throw Dog Bone");
        append_item(toy_menu, check(snap.active_toy == Some(ToyKind::Fish)), CMD_TOY_FISH, "Throw Fish Plush");
        if snap.active_toy.is_some() {
            AppendMenuW(toy_menu, MF_SEPARATOR, 0, null());
            append_item(toy_menu, MF_STRING, CMD_TOY_CLEAR, "Put Toy Away");
        }
        let toy_label = to_wide("Toys");
        AppendMenuW(menu, MF_POPUP, toy_menu as usize, toy_label.as_ptr());

        let act_menu = CreatePopupMenu();
        append_item(act_menu, check(snap.action == ActionKind::Sit), CMD_ACT_SIT, "Sit (Perched)");
        append_item(act_menu, check(snap.action == ActionKind::Idle), CMD_ACT_IDLE, "Idle");
        append_item(act_menu, check(snap.action == ActionKind::Sleep), CMD_ACT_SLEEP, "Sleep");
        append_item(act_menu, check(snap.action == ActionKind::Play), CMD_ACT_PLAY, "Play");
        append_item(act_menu, check(snap.action == ActionKind::Zoomin), CMD_ACT_ZOOMIN, "Zoomies!");

        let act_label = to_wide("Action");
        AppendMenuW(menu, MF_POPUP, act_menu as usize, act_label.as_ptr());

        let perch_menu = CreatePopupMenu();
        append_item(
            perch_menu,
            check(snap.perch_mode == PerchMode::ActiveWindow),
            CMD_PERCH_WINDOW,
            "Active Window Top Border",
        );
        append_item(
            perch_menu,
            check(snap.perch_mode == PerchMode::TaskbarOnly),
            CMD_PERCH_TASKBAR,
            "Taskbar Only",
        );
        let perch_label = to_wide("Perch Mode");
        AppendMenuW(menu, MF_POPUP, perch_menu as usize, perch_label.as_ptr());

        let pers_menu = CreatePopupMenu();
        append_item(pers_menu, check(snap.personality == PersonalityPreset::Velcro), CMD_PERS_VELCRO, "Velcro Buddy");
        append_item(pers_menu, check(snap.personality == PersonalityPreset::Chill), CMD_PERS_CHILL, "Chill Loafer");
        append_item(pers_menu, check(snap.personality == PersonalityPreset::Gremlin), CMD_PERS_GREMLIN, "Chaotic Gremlin");
        let pers_label = to_wide("Personality");
        AppendMenuW(menu, MF_POPUP, pers_menu as usize, pers_label.as_ptr());

        let scale_menu = CreatePopupMenu();
        append_item(scale_menu, check(snap.scale_mode == ScaleMode::Auto), CMD_SCALE_AUTO, "Auto (Monitor DPI)");
        append_item(scale_menu, check(snap.scale_mode == ScaleMode::Fixed(2)), CMD_SCALE_2X, "2x Crisp");
        append_item(scale_menu, check(snap.scale_mode == ScaleMode::Fixed(3)), CMD_SCALE_3X, "3x Crisp");
        append_item(scale_menu, check(snap.scale_mode == ScaleMode::Fixed(4)), CMD_SCALE_4X, "4x Crisp");
        let scale_label = to_wide("Size");
        AppendMenuW(menu, MF_POPUP, scale_menu as usize, scale_label.as_ptr());

        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        append_item(menu, MF_STRING, CMD_SHOO, "Shoo! (Hop to Taskbar)");
        append_item(menu, check(snap.capture_excluded), CMD_TOGGLE_CAPTURE, "Hide from Screen Share");
        append_item(menu, check(snap.sticker_halo), CMD_TOGGLE_HALO, "1px Light Rim Halo");
        append_item(menu, check(snap.paused), CMD_TOGGLE_PAUSE, "Pause");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        append_item(menu, MF_STRING, CMD_OPEN_FILE, "Load .petpal / Pet Card...");
        append_item(menu, MF_STRING, CMD_RESET_DEFAULT, "Reset to Mochi");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        append_item(menu, MF_STRING, CMD_QUIT, "Quit Pet Pals");

        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(snap.hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            snap.hwnd,
            null(),
        ) as u32;
        DestroyMenu(menu);
        chosen
    };

    if cmd == 0 {
        return;
    }

    if cmd == CMD_OPEN_FILE {
        // Keep the file picker dialog outside any APP borrow too.
        if let Some(p) = pick_petpal_file(snap.hwnd) {
            APP.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(app) = b.as_mut() {
                        app.try_load_path(&p);
                    }
                }
            });
        }
        return;
    }

    APP.with(|cell| {
        if let Ok(mut b) = cell.try_borrow_mut() {
            if let Some(app) = b.as_mut() {
                app.dispatch_menu_cmd(cmd);
            }
        }
    });
}

unsafe fn append_item(menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU, flags: u32, id: u32, text: &str) {
    let w = to_wide(text);
    unsafe {
        AppendMenuW(menu, flags, id as usize, w.as_ptr());
    }
}

fn pick_petpal_file(owner: HWND) -> Option<PathBuf> {
    let mut file_buf = [0u16; 1024];
    let filter: Vec<u16> = "Pet Pals (*.petpal;*.png)\0*.petpal;*.png\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = to_wide("Load Pet Pal");
    let mut ofn: OPENFILENAMEW = unsafe { zeroed() };
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if unsafe { GetOpenFileNameW(&mut ofn) } != 0 {
        let len = file_buf.iter().position(|&c| c == 0).unwrap_or(0);
        if len > 0 {
            return Some(PathBuf::from(OsString::from_wide(&file_buf[..len])));
        }
    }
    None
}

/// Build a tiny 16x16 tray HICON procedurally (a cute fluffy black dog face with bright eyes!).
fn build_tray_icon() -> HICON {
    const S: i32 = 16;
    const ICON_ART: [&[u8; 16]; 16] = [
        b"................",
        b".....kkkkkk.....",
        b"...kkLLRRLLkk...",
        b"..kMMLLLLLLMMk..",
        b".kMMDDDDDDDDMMk.",
        b".kMLDDDDDDDDLMk.",
        b"kMMDDDDDDDDDDMMk",
        b"kMLDDWWDDWWDDLMk",
        b"kMLDDWEDDWEDDLMk",
        b"kMMDDDDGGDDDDMMk",
        b".kMDDGGNNGGDDMk.",
        b".kMMGGkGGkGGMMk.",
        b"..kkGGk..kGGkk..",
        b"....kk....kk....",
        b"................",
        b"................",
    ];
    unsafe {
        let mem_dc = CreateCompatibleDC(null_mut());
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: S,
            biHeight: -S,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..zeroed()
        };
        let mut bits: *mut core::ffi::c_void = null_mut();
        let color_bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bits.is_null() {
            let px = std::slice::from_raw_parts_mut(bits as *mut u32, (S * S) as usize);
            for y in 0..16 {
                for x in 0..16 {
                    let argb = match ICON_ART[y][x] {
                        b'k' => 0xFF0A_0A0Du32,
                        b'D' => 0xFF16_151Bu32,
                        b'M' => 0xFF29_2732u32,
                        b'L' => 0xFF42_3E4Eu32,
                        b'R' => 0xFF64_5F76u32,
                        b'G' => 0xFF66_6272u32,
                        b'W' => 0xFFF4_F4F8u32,
                        b'E' => 0xFF10_1014u32,
                        b'N' => 0xFFE2_E0EAu32,
                        _ => 0x0000_0000u32,
                    };
                    px[y * 16 + x] = argb;
                }
            }
        }
        let mask_bmp = CreateBitmap(S, S, 1, 1, null());
        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let hicon = CreateIconIndirect(&ii);
        DeleteObject(color_bmp as HGDIOBJ);
        DeleteObject(mask_bmp as HGDIOBJ);
        DeleteDC(mem_dc);
        hicon
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != OBJID_WINDOW || id_child != 0 {
        return;
    }
    APP.with(|cell| {
        if let Ok(mut borrow) = cell.try_borrow_mut() {
            if let Some(app) = borrow.as_mut() {
                if hwnd == app.hwnd || hwnd == app.toy_hwnd {
                    return;
                }
                match event {
                    EVENT_SYSTEM_MOVESIZESTART => {
                        if hwnd == app.hooked_target {
                            unsafe {
                                PostMessageW(app.hwnd, WM_APP_TARGET_DRAG, 1, 0);
                            }
                        }
                    }
                    EVENT_SYSTEM_MOVESIZEEND => {
                        if hwnd == app.hooked_target {
                            unsafe {
                                PostMessageW(app.hwnd, WM_APP_TARGET_DRAG, 0, 0);
                            }
                        }
                    }
                    EVENT_SYSTEM_FOREGROUND
                    | EVENT_SYSTEM_MINIMIZESTART
                    | EVENT_SYSTEM_MINIMIZEEND
                    | EVENT_OBJECT_LOCATIONCHANGE
                    | EVENT_OBJECT_DESTROY
                    | EVENT_OBJECT_HIDE
                    | EVENT_OBJECT_CLOAKED
                    | EVENT_OBJECT_UNCLOAKED => {
                        let relevant = event == EVENT_SYSTEM_FOREGROUND
                            || event == EVENT_SYSTEM_MINIMIZESTART
                            || event == EVENT_SYSTEM_MINIMIZEEND
                            || hwnd == app.hooked_target;
                        if relevant && !app.reposition_queued {
                            app.reposition_queued = true;
                            unsafe {
                                PostMessageW(app.hwnd, WM_APP_REPOSITION, event as WPARAM, 0);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    });
}

enum PostAction {
    None,
    Capture,
    Release,
    ShowMenu,
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }

    let (handled, post) = APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return (false, PostAction::None);
        };
        let Some(app) = borrow.as_mut() else {
            return (false, PostAction::None);
        };

        if msg == app.taskbar_created_msg && app.taskbar_created_msg != 0 {
            app.add_tray_icon();
            return (true, PostAction::None);
        }

        match msg {
            WM_TIMER if wparam == TIMER_TICK_ID => {
                let target_hwnd = app.desktop.refresh_target();
                app.rehook_target_window(target_hwnd);
                let out = app.engine.step(Event::Tick { now_ms: now_ms() }, &app.desktop);
                app.apply_out(out);
                app.reassert_topmost_if_fg_changed();
                (true, PostAction::None)
            }
            WM_APP_REPOSITION => {
                app.reposition_queued = false;
                let target_hwnd = app.desktop.refresh_target();
                app.rehook_target_window(target_hwnd);
                let ev = match wparam as u32 {
                    EVENT_OBJECT_LOCATIONCHANGE => Event::TargetMoved { now_ms: now_ms() },
                    EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE | EVENT_OBJECT_CLOAKED => {
                        Event::TargetGone { now_ms: now_ms() }
                    }
                    _ => Event::TargetChanged { now_ms: now_ms() },
                };
                let out = app.engine.step(ev, &app.desktop);
                app.apply_out(out);
                app.reassert_topmost_if_fg_changed();
                (true, PostAction::None)
            }
            WM_APP_TARGET_DRAG => {
                app.desktop.target_dragging = wparam != 0;
                let ev = if wparam != 0 {
                    Event::TargetDragStart { now_ms: now_ms() }
                } else {
                    let _ = app.desktop.refresh_target();
                    Event::TargetDragEnd { now_ms: now_ms() }
                };
                let out = app.engine.step(ev, &app.desktop);
                app.apply_out(out);
                (true, PostAction::None)
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                app.desktop.refresh_monitors();
                let _ = app.desktop.refresh_target();
                let out = app
                    .engine
                    .step(Event::DisplaysChanged { now_ms: now_ms() }, &app.desktop);
                app.apply_out(out);
                (true, PostAction::None)
            }
            WM_WTSSESSION_CHANGE => {
                let suspended = wparam as u32 == WTS_SESSION_LOCK;
                if wparam as u32 == WTS_SESSION_LOCK || wparam as u32 == WTS_SESSION_UNLOCK {
                    let out = app.engine.step(
                        Event::SystemSuspended {
                            suspended,
                            now_ms: now_ms(),
                        },
                        &app.desktop,
                    );
                    app.apply_out(out);
                }
                (true, PostAction::None)
            }
            WM_POWERBROADCAST => {
                if wparam as u32 == PBT_APMSUSPEND || wparam as u32 == PBT_APMRESUMEAUTOMATIC {
                    let suspended = wparam as u32 == PBT_APMSUSPEND;
                    let out = app.engine.step(
                        Event::SystemSuspended {
                            suspended,
                            now_ms: now_ms(),
                        },
                        &app.desktop,
                    );
                    app.apply_out(out);
                }
                (true, PostAction::None)
            }
            WM_LBUTTONDOWN => {
                app.dragging_pet = true;
                let local = unpack_lparam_point(lparam);
                let screen = app.desktop.cursor().unwrap_or(local);
                let out = app.engine.step(
                    Event::Pointer {
                        now_ms: now_ms(),
                        ev: PointerEv::Down { screen, local },
                    },
                    &app.desktop,
                );
                app.apply_out(out);
                (true, PostAction::Capture)
            }
            WM_MOUSEMOVE => {
                let local = unpack_lparam_point(lparam);
                let screen = app.desktop.cursor().unwrap_or(local);
                let pev = if app.dragging_pet {
                    PointerEv::Move { screen, local }
                } else {
                    PointerEv::Hover { screen, local }
                };
                let out = app.engine.step(
                    Event::Pointer {
                        now_ms: now_ms(),
                        ev: pev,
                    },
                    &app.desktop,
                );
                app.apply_out(out);
                (true, PostAction::None)
            }
            WM_LBUTTONUP => {
                if app.dragging_pet {
                    app.dragging_pet = false;
                    let local = unpack_lparam_point(lparam);
                    let screen = app.desktop.cursor().unwrap_or(local);
                    let out = app.engine.step(
                        Event::Pointer {
                            now_ms: now_ms(),
                            ev: PointerEv::Up { screen, local },
                        },
                        &app.desktop,
                    );
                    app.apply_out(out);
                    (true, PostAction::Release)
                } else {
                    (true, PostAction::None)
                }
            }
            WM_CAPTURECHANGED => {
                if app.dragging_pet {
                    app.dragging_pet = false;
                    let screen = app.desktop.cursor().unwrap_or_default();
                    let out = app.engine.step(
                        Event::Pointer {
                            now_ms: now_ms(),
                            ev: PointerEv::Up {
                                screen,
                                local: PxPoint::default(),
                            },
                        },
                        &app.desktop,
                    );
                    app.apply_out(out);
                }
                (true, PostAction::None)
            }
            WM_LBUTTONDBLCLK => {
                let was_dragging = app.dragging_pet;
                app.dragging_pet = false;
                let local = unpack_lparam_point(lparam);
                let screen = app.desktop.cursor().unwrap_or(local);
                let out = app.engine.step(
                    Event::Pointer {
                        now_ms: now_ms(),
                        ev: PointerEv::DoubleClick { screen, local },
                    },
                    &app.desktop,
                );
                app.apply_out(out);
                (
                    true,
                    if was_dragging {
                        PostAction::Release
                    } else {
                        PostAction::None
                    },
                )
            }
            WM_MBUTTONUP => {
                let kind = app.engine.next_quick_toy();
                let out = app.engine.step(
                    Event::Menu {
                        now_ms: now_ms(),
                        cmd: MenuCmd::ThrowToy(kind),
                    },
                    &app.desktop,
                );
                app.apply_out(out);
                (true, PostAction::None)
            }
            WM_RBUTTONUP => (true, PostAction::ShowMenu),
            WM_APP_TRAY => {
                let event_msg = (lparam & 0xFFFF) as u32;
                if event_msg == WM_RBUTTONUP {
                    (true, PostAction::ShowMenu)
                } else if event_msg == WM_LBUTTONDBLCLK {
                    let out = app.engine.step(
                        Event::Menu {
                            now_ms: now_ms(),
                            cmd: MenuCmd::ForceAction(ActionKind::Zoomin),
                        },
                        &app.desktop,
                    );
                    app.apply_out(out);
                    (true, PostAction::None)
                } else {
                    (true, PostAction::None)
                }
            }
            WM_DROPFILES => {
                let hdrop = wparam as HDROP;
                unsafe {
                    let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, null_mut(), 0);
                    if count > 0 {
                        let len = DragQueryFileW(hdrop, 0, null_mut(), 0) as usize;
                        let mut buf = vec![0u16; len + 1];
                        DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), buf.len() as u32);
                        let path = PathBuf::from(OsString::from_wide(&buf[..len]));
                        app.try_load_path(&path);
                    }
                    DragFinish(hdrop);
                }
                (true, PostAction::None)
            }
            WM_COPYDATA => {
                let cds = unsafe { &*(lparam as *const COPYDATASTRUCT) };
                if cds.dwData == COPYDATA_LOAD_PET && !cds.lpData.is_null() && cds.cbData > 0 {
                    let slice = unsafe {
                        std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
                    };
                    if let Ok(path_str) = std::str::from_utf8(slice) {
                        app.try_load_path(Path::new(path_str));
                    }
                }
                (true, PostAction::None)
            }
            WM_DESTROY => {
                app.remove_tray_icon();
                unsafe {
                    for &h in &app.global_hooks {
                        if !h.is_null() {
                            UnhookWinEvent(h);
                        }
                    }
                    if !app.target_hook.is_null() {
                        UnhookWinEvent(app.target_hook);
                    }
                    WTSUnRegisterSessionNotification(hwnd);
                    if !app.tray_icon.is_null() {
                        DestroyIcon(app.tray_icon);
                    }
                    PostQuitMessage(0);
                }
                (true, PostAction::None)
            }
            _ => (false, PostAction::None),
        }
    });

    // Perform Win32 calls that synchronously re-enter WndProc or run modal loops
    // strictly AFTER the RefCell borrow has been dropped!
    match post {
        PostAction::None => {}
        PostAction::Capture => unsafe {
            SetCapture(hwnd);
        },
        PostAction::Release => unsafe {
            ReleaseCapture();
        },
        PostAction::ShowMenu => {
            show_context_menu_unborrowed();
        }
    }

    if handled {
        0
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

unsafe extern "system" fn toy_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }

    let (handled, post) = APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return (false, PostAction::None);
        };
        let Some(app) = borrow.as_mut() else {
            return (false, PostAction::None);
        };

        match msg {
            WM_LBUTTONDOWN => {
                app.dragging_toy = true;
                let local = unpack_lparam_point(lparam);
                let screen = app.desktop.cursor().unwrap_or(local);
                let out = app.engine.step(
                    Event::ToyPointer {
                        now_ms: now_ms(),
                        ev: PointerEv::Down { screen, local },
                    },
                    &app.desktop,
                );
                app.apply_out(out);
                (true, PostAction::Capture)
            }
            WM_MOUSEMOVE => {
                if app.dragging_toy {
                    let local = unpack_lparam_point(lparam);
                    let screen = app.desktop.cursor().unwrap_or(local);
                    let out = app.engine.step(
                        Event::ToyPointer {
                            now_ms: now_ms(),
                            ev: PointerEv::Move { screen, local },
                        },
                        &app.desktop,
                    );
                    app.apply_out(out);
                }
                (true, PostAction::None)
            }
            WM_LBUTTONUP => {
                if app.dragging_toy {
                    app.dragging_toy = false;
                    let local = unpack_lparam_point(lparam);
                    let screen = app.desktop.cursor().unwrap_or(local);
                    let out = app.engine.step(
                        Event::ToyPointer {
                            now_ms: now_ms(),
                            ev: PointerEv::Up { screen, local },
                        },
                        &app.desktop,
                    );
                    app.apply_out(out);
                    (true, PostAction::Release)
                } else {
                    (true, PostAction::None)
                }
            }
            WM_CAPTURECHANGED => {
                if app.dragging_toy {
                    app.dragging_toy = false;
                    let screen = app.desktop.cursor().unwrap_or_default();
                    let out = app.engine.step(
                        Event::ToyPointer {
                            now_ms: now_ms(),
                            ev: PointerEv::Up {
                                screen,
                                local: PxPoint::default(),
                            },
                        },
                        &app.desktop,
                    );
                    app.apply_out(out);
                }
                (true, PostAction::None)
            }
            WM_LBUTTONDBLCLK => {
                let was_dragging = app.dragging_toy;
                app.dragging_toy = false;
                let local = unpack_lparam_point(lparam);
                let screen = app.desktop.cursor().unwrap_or(local);
                let out = app.engine.step(
                    Event::ToyPointer {
                        now_ms: now_ms(),
                        ev: PointerEv::DoubleClick { screen, local },
                    },
                    &app.desktop,
                );
                app.apply_out(out);
                (
                    true,
                    if was_dragging {
                        PostAction::Release
                    } else {
                        PostAction::None
                    },
                )
            }
            WM_RBUTTONUP => (true, PostAction::ShowMenu),
            _ => (false, PostAction::None),
        }
    });

    match post {
        PostAction::None => {}
        PostAction::Capture => unsafe {
            SetCapture(hwnd);
        },
        PostAction::Release => unsafe {
            ReleaseCapture();
        },
        PostAction::ShowMenu => {
            show_context_menu_unborrowed();
        }
    }

    if handled {
        0
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

fn unpack_lparam_point(lparam: LPARAM) -> PxPoint {
    PxPoint {
        x: (lparam as i16) as i32,
        y: ((lparam >> 16) as i16) as i32,
    }
}

fn enable_eco_qos() {
    unsafe {
        let mut throttling = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        };
        let _ = SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &mut throttling as *mut _ as *const core::ffi::c_void,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
    }
}

/// Launch the ultra-lightweight Win32 Pet Pals overlay runner.
pub fn run(initial_pet: PetBundle, cli_file_to_forward: Option<&Path>) -> Result<(), String> {
    unsafe {
        // 1. Per-Monitor V2 DPI awareness before any window/monitor API calls.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // 2. Single-instance check: forward .petpal path to running instance if already open.
        let mutex_w = to_wide(MUTEX_NAME);
        let _mutex = CreateMutexW(null(), 0, mutex_w.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Some(path) = cli_file_to_forward {
                let cls_w = to_wide(WINDOW_CLASS);
                let existing = FindWindowW(cls_w.as_ptr(), null());
                if !existing.is_null() {
                    let s = path.to_string_lossy();
                    let bytes = s.as_bytes();
                    let cds = COPYDATASTRUCT {
                        dwData: COPYDATA_LOAD_PET,
                        cbData: bytes.len() as u32,
                        lpData: bytes.as_ptr() as *mut core::ffi::c_void,
                    };
                    SendMessageW(
                        existing,
                        WM_COPYDATA,
                        0,
                        &cds as *const COPYDATASTRUCT as LPARAM,
                    );
                }
            }
            return Ok(());
        }

        // 3. Opt into Windows 11 EcoQoS (efficiency cores + no high-res timer pressure).
        enable_eco_qos();

        let hinst: HINSTANCE = GetModuleHandleW(null());
        let cls_w = to_wide(WINDOW_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: cls_w.as_ptr(),
            ..zeroed()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err("RegisterClassExW failed".into());
        }

        let toy_cls_w = to_wide(TOY_WINDOW_CLASS);
        let toy_wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(toy_wnd_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: toy_cls_w.as_ptr(),
            ..zeroed()
        };
        if RegisterClassExW(&toy_wc) == 0 {
            return Err("RegisterClassExW (toy) failed".into());
        }

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            cls_w.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            128,
            128,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            return Err("CreateWindowExW failed".into());
        }

        let toy_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            toy_cls_w.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            48,
            48,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if toy_hwnd.is_null() {
            DestroyWindow(hwnd);
            return Err("CreateWindowExW (toy) failed".into());
        }

        DragAcceptFiles(hwnd, 1);
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);

        let desktop = WinDesktop::new(hwnd, toy_hwnd);
        let now = now_ms();
        let engine = Engine::new(initial_pet, now, &desktop);
        let surface = DibSurface::new(128, 128)?;
        let toy_surface = DibSurface::new(48, 48)?;
        let tray_icon = build_tray_icon();
        let taskbar_created_msg = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());

        // Global out-of-context WinEvent hooks (zero DLL injection, zero idle CPU).
        let h_fg = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let h_min = SetWinEventHook(
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MINIMIZEEND,
            null_mut(),
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let h_move = SetWinEventHook(
            EVENT_SYSTEM_MOVESIZESTART,
            EVENT_SYSTEM_MOVESIZEEND,
            null_mut(),
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );

        let mut app = Box::new(AppState {
            hwnd,
            toy_hwnd,
            engine,
            desktop,
            surface,
            toy_surface,
            tray_icon,
            taskbar_created_msg,
            global_hooks: vec![h_fg, h_min, h_move],
            target_hook: null_mut(),
            hooked_target: null_mut(),
            last_fg_hwnd: null_mut(),
            reposition_queued: false,
            dragging_pet: false,
            dragging_toy: false,
            last_visible: false,
            last_toy_visible: false,
            last_capture_excluded: false,
            current_timer_ms: None,
        });

        app.add_tray_icon();
        let target_hwnd = app.desktop.refresh_target();
        app.rehook_target_window(target_hwnd);
        let out = app.engine.step(Event::Tick { now_ms: now }, &app.desktop);
        app.apply_out(out);

        APP.with(|cell| {
            *cell.borrow_mut() = Some(app);
        });

        // Main single-threaded Win32 message loop.
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        DestroyWindow(toy_hwnd);
        DestroyWindow(hwnd);
        APP.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }
    Ok(())
}
