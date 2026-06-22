use std::{mem::size_of, ptr::copy_nonoverlapping};

use thiserror::Error;
use windows::{
    core::{Error as WindowsError, Owned},
    Win32::{
        Foundation::HANDLE,
        Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, GetDC, GetDIBits,
            ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
            DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, RGBQUAD, SRCCOPY,
        },
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        },
        UI::{
            HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
            WindowsAndMessaging::{
                GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
                SM_YVIRTUALSCREEN,
            },
        },
    },
};

const CF_DIB: u32 = 8;
const BYTES_PER_PIXEL: i32 = 4;
const BITMAP_PLANES: u16 = 1;
const BITMAP_BITS_PER_PIXEL: u16 = 32;

#[derive(Debug, Clone, Copy)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ScreenRect {
    fn validate(self) -> Result<Self, ScreenshotError> {
        if self.width <= 0 || self.height <= 0 {
            return Err(ScreenshotError::EmptySelection);
        }

        Ok(self)
    }

    fn bytes_len(self) -> Result<usize, ScreenshotError> {
        let stride = self
            .width
            .checked_mul(BYTES_PER_PIXEL)
            .ok_or(ScreenshotError::ImageTooLarge)?;
        let bytes = stride
            .checked_mul(self.height)
            .ok_or(ScreenshotError::ImageTooLarge)?;
        usize::try_from(bytes).map_err(|_| ScreenshotError::ImageTooLarge)
    }
}

#[derive(Debug, Error)]
pub enum ScreenshotError {
    #[error("选区宽高必须大于 0")]
    EmptySelection,
    #[error("截图区域太大")]
    ImageTooLarge,
    #[error("无法获取屏幕设备上下文")]
    ScreenDcUnavailable,
    #[error("无法创建内存设备上下文")]
    MemoryDcUnavailable,
    #[error("无法创建截图位图")]
    BitmapUnavailable,
    #[error("无法锁定剪切板内存")]
    ClipboardMemoryLockFailed,
    #[error("Windows API 调用失败: {0}")]
    Windows(#[from] WindowsError),
}

struct ScreenDc(HDC);

impl ScreenDc {
    fn acquire() -> Result<Self, ScreenshotError> {
        let hdc = unsafe { GetDC(None) };
        if hdc.is_invalid() {
            Err(ScreenshotError::ScreenDcUnavailable)
        } else {
            Ok(Self(hdc))
        }
    }
}

impl Drop for ScreenDc {
    fn drop(&mut self) {
        unsafe {
            ReleaseDC(None, self.0);
        }
    }
}

struct MemoryDc(HDC);

impl MemoryDc {
    fn create(screen: HDC) -> Result<Self, ScreenshotError> {
        let hdc = unsafe { CreateCompatibleDC(Some(screen)) };
        if hdc.is_invalid() {
            Err(ScreenshotError::MemoryDcUnavailable)
        } else {
            Ok(Self(hdc))
        }
    }
}

impl Drop for MemoryDc {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

struct SelectedObject {
    hdc: HDC,
    previous: HGDIOBJ,
}

impl SelectedObject {
    fn select(hdc: HDC, object: HGDIOBJ) -> Result<Self, ScreenshotError> {
        let previous = unsafe { SelectObject(hdc, object) };
        if previous.is_invalid() {
            Err(ScreenshotError::BitmapUnavailable)
        } else {
            Ok(Self { hdc, previous })
        }
    }
}

impl Drop for SelectedObject {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.previous);
        }
    }
}

struct Clipboard;

impl Clipboard {
    fn open() -> Result<Self, ScreenshotError> {
        unsafe { OpenClipboard(None)? };
        Ok(Self)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

pub fn enable_dpi_awareness() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn virtual_screen_rect() -> Result<ScreenRect, ScreenshotError> {
    let rect = unsafe {
        ScreenRect {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    };

    rect.validate()
}

pub fn capture_region_to_clipboard(region: ScreenRect) -> Result<(), ScreenshotError> {
    let region = region.validate()?;
    let dib = capture_region_as_dib(region)?;
    write_dib_to_clipboard(&dib)
}

fn capture_region_as_dib(region: ScreenRect) -> Result<Vec<u8>, ScreenshotError> {
    let screen_dc = ScreenDc::acquire()?;
    let memory_dc = MemoryDc::create(screen_dc.0)?;
    let bitmap = unsafe { CreateCompatibleBitmap(screen_dc.0, region.width, region.height) };
    if bitmap.is_invalid() {
        return Err(ScreenshotError::BitmapUnavailable);
    }
    let bitmap = unsafe { Owned::new(bitmap) };
    let selection = SelectedObject::select(memory_dc.0, HGDIOBJ(bitmap.0))?;

    unsafe {
        BitBlt(
            memory_dc.0,
            0,
            0,
            region.width,
            region.height,
            Some(screen_dc.0),
            region.x,
            region.y,
            SRCCOPY | CAPTUREBLT,
        )?;
    }
    drop(selection);

    let mut info = bitmap_info(region, false);
    let pixel_bytes = region.bytes_len()?;
    let header_bytes = size_of::<BITMAPINFOHEADER>();
    let mut dib = vec![0_u8; header_bytes + pixel_bytes];
    unsafe {
        copy_nonoverlapping(
            (&info.bmiHeader as *const BITMAPINFOHEADER).cast::<u8>(),
            dib.as_mut_ptr(),
            header_bytes,
        );
    }

    let scan_lines = unsafe {
        GetDIBits(
            memory_dc.0,
            HBITMAP(bitmap.0),
            0,
            region.height as u32,
            Some(dib[header_bytes..].as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    if scan_lines == 0 {
        Err(ScreenshotError::Windows(WindowsError::from_win32()))
    } else {
        Ok(dib)
    }
}

fn bitmap_info(region: ScreenRect, top_down: bool) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: region.width,
            biHeight: if top_down { -region.height } else { region.height },
            biPlanes: BITMAP_PLANES,
            biBitCount: BITMAP_BITS_PER_PIXEL,
            biCompression: BI_RGB.0,
            biSizeImage: region.bytes_len().unwrap_or(0) as u32,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [RGBQUAD::default()],
    }
}

fn write_dib_to_clipboard(dib: &[u8]) -> Result<(), ScreenshotError> {
    let allocation = unsafe { Owned::new(GlobalAlloc(GMEM_MOVEABLE, dib.len())?) };
    let handle = *allocation;
    let memory = unsafe { GlobalLock(handle) };
    if memory.is_null() {
        return Err(ScreenshotError::ClipboardMemoryLockFailed);
    }

    unsafe {
        copy_nonoverlapping(dib.as_ptr(), memory.cast::<u8>(), dib.len());
        let _ = GlobalUnlock(handle);
    }

    let _clipboard = Clipboard::open()?;
    unsafe {
        EmptyClipboard()?;
        SetClipboardData(CF_DIB, Some(HANDLE(handle.0)))?;
    }
    std::mem::forget(allocation);

    Ok(())
}
