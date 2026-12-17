//! One notification icon per active runtime, owned by its hidden host window.
use std::{
    mem::{size_of, zeroed},
    ptr::null,
    sync::OnceLock,
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub(super) const CALLBACK: u32 = WM_APP + 9;
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

pub(super) fn explorer_restarted(message: u32) -> bool {
    message >= 0xc000 && TASKBAR_CREATED.get() == Some(&message)
}

pub(super) struct Tray(NOTIFYICONDATAW);

impl Tray {
    pub(super) fn new(host: HWND) -> Self {
        unsafe {
            TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
            let mut data: NOTIFYICONDATAW = zeroed();
            data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = host;
            data.uID = 1;
            data.uCallbackMessage = CALLBACK;
            data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            // Resource 1 is the same multi-resolution F as the Studio title bar.
            data.hIcon = LoadImageW(
                GetModuleHandleW(null()),
                1usize as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            );
            for (slot, c) in data
                .szTip
                .iter_mut()
                .zip("ForgeUI · Widgets".encode_utf16())
            {
                *slot = c;
            }
            let tray = Self(data);
            tray.add();
            tray
        }
    }

    pub(super) fn add(&self) {
        // Explorer may be unavailable during sign-in. Its next TaskbarCreated
        // broadcast retries registration without polling or interrupting widgets.
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &self.0);
        }
    }

    pub(super) fn click(&self, event: u32) -> Option<Action> {
        match event {
            WM_LBUTTONUP => Some(Action::Open),
            WM_RBUTTONUP => self.menu(),
            _ => None,
        }
    }

    fn menu(&self) -> Option<Action> {
        unsafe {
            let host = self.0.hWnd;
            let mut point: POINT = zeroed();
            if GetCursorPos(&mut point) == 0 {
                return None;
            }
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            AppendMenuW(menu, MF_STRING, 1, w!("&Open ForgeUI"));
            AppendMenuW(menu, MF_STRING, 2, w!("&Stop widgets"));
            SetForegroundWindow(host);
            let command = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                host,
                null(),
            );
            // Give Windows a message to complete menu dismissal before reopening.
            PostMessageW(host, WM_NULL, 0, 0);
            DestroyMenu(menu);
            match command {
                1 => Some(Action::Open),
                2 => Some(Action::Stop),
                _ => None,
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.0);
        }
        // LoadImageW with LR_SHARED leaves icon lifetime with Windows.
    }
}

pub(super) enum Action {
    Open,
    Stop,
}
