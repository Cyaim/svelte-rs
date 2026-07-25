//! 原生桌面集成门面(Electron 对标 R2:`dialog` / `Notification` / `shell.*`)。
//!
//! 三块各自独立 feature(默认全关,依赖卫生同 lottie/pag):
//! - `dialogs` —— 原生文件/消息对话框(`rfd`:win/mac 系统原生,linux gtk3);
//! - `notifications` —— 系统通知(`notify-rust`);
//! - `opener` —— 打开外链 / 文件管理器定位(`opener`)。
//!
//! 都是**同步阻塞**薄门面(对话框弹出期间事件循环停住——与 Electron
//! `showOpenDialogSync` 同语义;桌面模态对话框本就该挡住交互)。失败一律
//! **不 panic**:返回 `None`/`false` + `log::warn!` 留痕——桌面服务缺失
//! (无 dbus/无通知中心)不该把应用带崩。
//!
//! 稳定门面而非 re-export:消费方不接触 rfd/notify-rust 类型,后端 crate
//! 可换(与 [`crate::window::ColorTheme`] 不漏 winit 同一纪律)。

#[cfg(feature = "opener")]
use std::path::Path;
#[cfg(feature = "dialogs")]
use std::path::PathBuf;

/// 文件对话框的公共选项(全部可缺省)。
///
/// `filters`:每项 = (显示名, 扩展名表),如 `("图片", &["png", "jpg"])` ——
/// 扩展名**不带点**。
#[cfg(feature = "dialogs")]
#[derive(Debug, Default, Clone)]
pub struct FileDialogOptions {
    /// 对话框标题(None = 平台默认)
    pub title: Option<String>,
    /// 起始目录
    pub directory: Option<PathBuf>,
    /// 预填文件名(保存对话框常用)
    pub file_name: Option<String>,
    /// 扩展名过滤器:(显示名, 扩展名表)
    pub filters: Vec<(String, Vec<String>)>,
}

#[cfg(feature = "dialogs")]
fn file_dialog(opts: &FileDialogOptions) -> rfd::FileDialog {
    let mut d = rfd::FileDialog::new();
    if let Some(t) = &opts.title {
        d = d.set_title(t);
    }
    if let Some(dir) = &opts.directory {
        d = d.set_directory(dir);
    }
    if let Some(name) = &opts.file_name {
        d = d.set_file_name(name);
    }
    for (label, exts) in &opts.filters {
        let exts: Vec<&str> = exts.iter().map(String::as_str).collect();
        d = d.add_filter(label, &exts);
    }
    d
}

/// 选单个文件(Electron `dialog.showOpenDialog`)。取消返回 None
#[cfg(feature = "dialogs")]
pub fn pick_file(opts: &FileDialogOptions) -> Option<PathBuf> {
    file_dialog(opts).pick_file()
}

/// 选多个文件。取消返回空 Vec
#[cfg(feature = "dialogs")]
pub fn pick_files(opts: &FileDialogOptions) -> Vec<PathBuf> {
    file_dialog(opts).pick_files().unwrap_or_default()
}

/// 选目录(Electron `properties: ['openDirectory']`)
#[cfg(feature = "dialogs")]
pub fn pick_folder(opts: &FileDialogOptions) -> Option<PathBuf> {
    file_dialog(opts).pick_folder()
}

/// 保存对话框(Electron `dialog.showSaveDialog`)。覆盖确认由系统弹
#[cfg(feature = "dialogs")]
pub fn save_file(opts: &FileDialogOptions) -> Option<PathBuf> {
    file_dialog(opts).save_file()
}

/// 消息框级别(图标随平台)
#[cfg(feature = "dialogs")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLevel {
    Info,
    Warning,
    Error,
}

#[cfg(feature = "dialogs")]
fn message_dialog(title: &str, description: &str, level: MessageLevel) -> rfd::MessageDialog {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(description)
        .set_level(match level {
            MessageLevel::Info => rfd::MessageLevel::Info,
            MessageLevel::Warning => rfd::MessageLevel::Warning,
            MessageLevel::Error => rfd::MessageLevel::Error,
        })
}

/// 原生消息框,单 OK(Electron `dialog.showMessageBox`)
#[cfg(feature = "dialogs")]
pub fn message(title: &str, description: &str, level: MessageLevel) {
    let _ = message_dialog(title, description, level)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

/// 原生确认框(OK/Cancel),OK 返回 true
#[cfg(feature = "dialogs")]
pub fn confirm(title: &str, description: &str) -> bool {
    matches!(
        message_dialog(title, description, MessageLevel::Info)
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show(),
        rfd::MessageDialogResult::Ok
    )
}

/// 系统通知(Electron `new Notification()`)。发出与否返回 bool
/// (通知服务缺失时 false + warn,不 panic)
#[cfg(feature = "notifications")]
pub fn notify(summary: &str, body: &str) -> bool {
    match notify_rust::Notification::new()
        .summary(summary)
        .body(body)
        .show()
    {
        Ok(_) => true,
        Err(e) => {
            log::warn!("系统通知发送失败:{e}");
            false
        }
    }
}

/// 用系统默认程序打开 URL / 文件(Electron `shell.openExternal`/`openPath`)
#[cfg(feature = "opener")]
pub fn open_external(target: &str) -> bool {
    match opener::open(target) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("打开外部目标失败({target}):{e}");
            false
        }
    }
}

/// 在文件管理器里定位一个文件(Electron `shell.showItemInFolder`)
#[cfg(feature = "opener")]
pub fn reveal_in_folder(path: &Path) -> bool {
    match opener::reveal(path) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("文件管理器定位失败({}):{e}", path.display());
            false
        }
    }
}

#[cfg(feature = "clipboard-image")]
thread_local! {
    /// 图片剪贴板的懒建 arboard 实例(与编辑内核的文本剪贴板实例分开——
    /// 那个被 move 进 sv-ui 的 clipboard 槽,拿不回来;arboard 允许多实例)
    static IMAGE_CLIPBOARD: std::cell::RefCell<Option<arboard::Clipboard>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "clipboard-image")]
fn with_image_clipboard<T>(f: impl FnOnce(&mut arboard::Clipboard) -> T) -> Option<T> {
    IMAGE_CLIPBOARD.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_none() {
            *c = arboard::Clipboard::new()
                .map_err(|e| log::warn!("剪贴板初始化失败:{e}"))
                .ok();
        }
        c.as_mut().map(f)
    })
}

/// 读系统剪贴板图片(Electron `clipboard.readImage`)。
/// 返回 (RGBA8 直通像素, 宽, 高);剪贴板里不是图 / 服务缺失返回 None
#[cfg(feature = "clipboard-image")]
pub fn clipboard_image() -> Option<(Vec<u8>, u32, u32)> {
    with_image_clipboard(|c| {
        c.get_image()
            .ok()
            .map(|img| (img.bytes.into_owned(), img.width as u32, img.height as u32))
    })
    .flatten()
}

/// 写图片进系统剪贴板(Electron `clipboard.writeImage`)。
/// `rgba` 是 RGBA8 直通像素(长度须 = w×h×4,否则 false + warn)
#[cfg(feature = "clipboard-image")]
pub fn set_clipboard_image(rgba: &[u8], w: u32, h: u32) -> bool {
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        log::warn!(
            "图片剪贴板:字节数 {} ≠ {w}×{h}×4,拒绝写入",
            rgba.len()
        );
        return false;
    }
    with_image_clipboard(|c| {
        c.set_image(arboard::ImageData {
            width: w as usize,
            height: h as usize,
            bytes: std::borrow::Cow::Borrowed(rgba),
        })
        .map_err(|e| log::warn!("图片剪贴板写入失败:{e}"))
        .is_ok()
    })
    .unwrap_or(false)
}

#[cfg(all(test, feature = "clipboard-image"))]
mod clipboard_tests {
    /// 坏长度在触碰 OS 剪贴板**之前**被拒(headless CI 安全;
    /// 真回写会覆盖用户剪贴板,不在单测里做)
    #[test]
    fn bad_image_length_rejected_before_os() {
        assert!(!super::set_clipboard_image(&[1, 2, 3], 2, 2));
    }
}
