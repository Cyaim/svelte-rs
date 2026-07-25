//! 应用级服务(Electron `app` 模块对标;无 feature,std-only):
//!
//! - **单实例**:`ensure_single_instance` + `set_on_second_instance` ——
//!   Electron `requestSingleInstanceLock` + `'second-instance'` 事件;
//! - **深链/自定义协议**:`set_as_default_protocol_client`(Windows 运行时
//!   注册 HKCU,与 Electron 同层;mac/linux 需安装期产物,warn+false);
//! - **崩溃落盘**:`install_panic_hook` —— panic 现场(载荷/位置/回溯)写
//!   崩溃目录,Electron `crashReporter` 的本地-only 最小面(无上传)。
//!
//! ## 单实例机制(std-only,无新依赖)
//!
//! 会合点是 `127.0.0.1` 上由 app id 哈希出的**确定端口**(49152–65535):
//! - 绑定成功 → 本进程是主实例,后台线程 accept 二启连接,读参数、验 app id
//!   魔数后转交主线程(`about_to_wait` 批末泵出回调);
//! - 绑定失败 → 连过去握手:对端应答对 → 是我们的主实例,转发本进程 argv 后
//!   返回 false(调用方应退出);应答不对(端口被无关程序占) → **降级为
//!   无锁运行**(warn;宁可双开不可拒启)。
//!
//! 深链接收即由此闭环:OS 以 `myapp://…` 启动第二个进程 → argv 转发给主
//! 实例 → `set_on_second_instance` 回调拿到 URL。
//!
//! 已知限制(记录在案,非隐患):argv 里的参数**自身含换行**会被按行拆散
//! (转发协议按 `\n` 分隔;深链 URL 与常规参数不含换行);转发通道 accept
//! 是串行的,单条恶意慢连接最多按 2s 读超时拖慢**后续二启转发**(仅
//! localhost 面,主应用不受影响)。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// 二启参数队列(后台 accept 线程 → 主线程);Mutex 而非 thread_local:跨线程
static SECOND_INSTANCE_ARGS: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());
/// 事件循环催醒句柄(EventLoopProxy 是 Send;循环未运行时 None,参数先攒着)
static WAKE_PROXY: Mutex<Option<winit::event_loop::EventLoopProxy<crate::UserEvent>>> =
    Mutex::new(None);
/// 主实例标记(listener 线程只起一次)
static IS_PRIMARY: AtomicBool = AtomicBool::new(false);

/// 二启回调(主线程侧持有的形状)
type SecondInstanceCb = std::rc::Rc<dyn Fn(Vec<String>)>;

thread_local! {
    static ON_SECOND: std::cell::RefCell<Option<SecondInstanceCb>> =
        const { std::cell::RefCell::new(None) };
}

/// 握手魔数前缀(协议版本号在内;不匹配 = 端口被无关程序占)
const MAGIC: &str = "sv-si1";

/// app id → 会合端口(49152–65535 动态段;FNV-1a,确定性)
fn port_of(app_id: &str) -> u16 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in app_id.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    49152 + (h % 16384) as u16
}

/// 申请单实例锁(Electron `app.requestSingleInstanceLock`)。
///
/// - 返回 **true**:本进程是主实例(或端口被无关程序占、降级无锁——warn 留痕);
/// - 返回 **false**:已有主实例在跑,**本进程的 argv 已转发过去**
///   (含深链 URL),调用方应直接退出。
///
/// `app_id` 用反域名式唯一串(如 `"com.example.myapp"`)。在 `run_app` 之前调。
pub fn ensure_single_instance(app_id: &str) -> bool {
    // 幂等护栏:本进程已是主实例时再调,bind 必失败 → 会连到**自己的**
    // listener 把自家 argv 当"二启"转发 + 返回 false(调用方误退出=自杀)。
    // 先查标记直接短路
    if IS_PRIMARY.load(Ordering::Relaxed) {
        return true;
    }
    let port = port_of(app_id);
    match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => {
            IS_PRIMARY.store(true, Ordering::Relaxed);
            let expect = format!("{MAGIC}\n{app_id}\n");
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let _ = handle_second(stream, &expect);
                }
            });
            true
        }
        Err(_) => {
            // 端口有人 → 大概率是主实例,握手确认并转发 argv
            match forward_to_primary(port, app_id) {
                Ok(()) => false,
                Err(e) => {
                    log::warn!(
                        "单实例:端口 {port} 被占但握手失败({e}),按无锁运行(宁可双开不可拒启)"
                    );
                    true
                }
            }
        }
    }
}

/// 主实例侧:收一条二启消息(验魔数 + app id,读 argv,应答 ok)
fn handle_second(mut stream: TcpStream, expect: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    let mut buf = String::new();
    // (&mut) 取 Read:take 按值吞 reader,别把 stream 交出去(应答还要用)
    (&mut stream).take(64 * 1024).read_to_string(&mut buf)?;
    let Some(rest) = buf.strip_prefix(expect) else {
        return Ok(()); // 无关连接(端口扫描等):不应答不入队
    };
    let args: Vec<String> = rest.lines().map(str::to_string).collect();
    stream.write_all(b"ok")?;
    SECOND_INSTANCE_ARGS
        .lock()
        .expect("二启队列锁 poisoned")
        .push(args);
    // 催醒事件循环(没在跑就先攒着,启动后首轮批末泵出)
    if let Some(proxy) = &*WAKE_PROXY.lock().expect("waker 锁 poisoned") {
        let _ = proxy.send_event(crate::UserEvent::Wake);
    }
    Ok(())
}

/// 二启侧:把本进程 argv 发给主实例,等应答
fn forward_to_primary(port: u16, app_id: &str) -> std::io::Result<()> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_write_timeout(Some(std::time::Duration::from_secs(2)))?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    let args: Vec<String> = std::env::args().collect();
    let msg = format!("{MAGIC}\n{app_id}\n{}", args.join("\n"));
    stream.write_all(msg.as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut reply = [0u8; 2];
    stream.read_exact(&mut reply)?;
    if &reply == b"ok" {
        Ok(())
    } else {
        Err(std::io::Error::other("应答不是 ok(端口被无关程序占)"))
    }
}

/// 挂二启回调(Electron `'second-instance'` 事件):主实例收到后续启动的
/// **完整 argv**(含深链 URL)。后设覆盖先设;在主线程调
pub fn set_on_second_instance(f: impl Fn(Vec<String>) + 'static) {
    ON_SECOND.with(|s| *s.borrow_mut() = Some(std::rc::Rc::new(f)));
}

/// 事件循环装催醒句柄(wire_globals 调)
pub(crate) fn set_wake_proxy(proxy: winit::event_loop::EventLoopProxy<crate::UserEvent>) {
    *WAKE_PROXY.lock().expect("waker 锁 poisoned") = Some(proxy);
}

/// 二启消息泵(`about_to_wait` 批末调)。**先整批取出再按序派发**(FIFO:
/// 连续两次深链点击须按点击序到达;逐条 pop 是 LIFO 会颠倒)。
/// 出锁再调回调——回调里可能再挂回调/触发新二启
pub(crate) fn pump_second_instance() {
    let batch: Vec<Vec<String>> =
        std::mem::take(&mut *SECOND_INSTANCE_ARGS.lock().expect("二启队列锁 poisoned"));
    if batch.is_empty() {
        return;
    }
    let cb = ON_SECOND.with(|s| s.borrow().clone());
    if let Some(cb) = cb {
        for args in batch {
            cb(args);
        }
    }
}

/// 注册自定义协议(深链;Electron `app.setAsDefaultProtocolClient`)。
///
/// **Windows**:运行时写 `HKCU\Software\Classes\{scheme}`(经系统自带
/// `reg.exe`,无注册表依赖库;当前用户级,无需管理员)——之后系统里点
/// `scheme://…` 会启动本 exe 并把 URL 作为 argv 传入;配合
/// [`ensure_single_instance`],URL 会转发到已运行的主实例。
/// **mac/linux**:协议注册是安装期产物(Info.plist / .desktop),运行时
/// 注册不可行 → warn + false。
pub fn set_as_default_protocol_client(scheme: &str) -> bool {
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        log::warn!("协议名 `{scheme}` 非法(仅限字母数字与 -)");
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        let Ok(exe) = std::env::current_exe() else {
            log::warn!("协议注册:拿不到本程序路径");
            return false;
        };
        let exe = exe.display().to_string();
        let base = format!(r"HKCU\Software\Classes\{scheme}");
        let cmd = format!(r#""{exe}" "%1""#);
        let steps: [&[&str]; 3] = [
            &["add", &base, "/ve", "/d", &format!("URL:{scheme}"), "/f"],
            &["add", &base, "/v", "URL Protocol", "/d", "", "/f"],
            &[
                "add",
                &format!(r"{base}\shell\open\command"),
                "/ve",
                "/d",
                &cmd,
                "/f",
            ],
        ];
        for args in steps {
            match std::process::Command::new("reg").args(args).output() {
                Ok(out) if out.status.success() => {}
                Ok(out) => {
                    log::warn!(
                        "协议注册失败:reg {:?} → {}",
                        args,
                        String::from_utf8_lossy(&out.stderr).trim()
                    );
                    return false;
                }
                Err(e) => {
                    log::warn!("协议注册失败(reg.exe 不可用?):{e}");
                    return false;
                }
            }
        }
        true
    }
    #[cfg(not(target_os = "windows"))]
    {
        log::warn!(
            "协议注册:{} 上是安装期产物(Info.plist / .desktop),运行时注册不可行",
            std::env::consts::OS
        );
        false
    }
}

/// 装 panic 崩溃落盘钩子(Electron `crashReporter` 的本地最小面,无上传)。
///
/// panic 时把「载荷 + 源码位置 + 回溯」写进 `crash_dir/crash-{unix 秒}.log`
/// (目录不存在自动建),然后照常走原有 panic 输出(链式,不吞)。
/// 建议 main 顶部调**一次**——重复调用会链式叠加(每层各写一份报告),
/// 不是"后设胜"。
pub fn install_panic_hook(crash_dir: impl Into<PathBuf>) {
    let dir: PathBuf = crash_dir.into();
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(非字符串载荷)".into());
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "(未知位置)".into());
        let backtrace = std::backtrace::Backtrace::force_capture();
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let body = format!(
            "svelte-rs 崩溃报告\ntime: {ts}(unix 秒)\nversion: {}\npanic: {payload}\nat: {location}\n\nbacktrace:\n{backtrace}\n",
            env!("CARGO_PKG_VERSION"),
        );
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(format!("crash-{ts}.log")), body);
        prev(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 动全局二启队列的测试共用一把串行锁——`pump_second_instance` 整批
    /// `mem::take`,并行跑会互偷条目(flaky)
    static TEST_SEQ: Mutex<()> = Mutex::new(());

    /// 单实例端到端(同进程模拟两侧):主实例 bind + 二启 forward →
    /// 参数带 app id 校验入队;无关连接(错魔数)不入队不应答
    #[test]
    fn single_instance_forwards_args_and_rejects_strangers() {
        let _seq = TEST_SEQ.lock().unwrap();
        // 不走 ensure_single_instance(它读真 argv、起全局线程),
        // 手工搭同款管道钉协议本身
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("应能绑定");
        let port = listener.local_addr().unwrap().port();
        let expect = format!("{MAGIC}\ntest-app\n");
        let h = std::thread::spawn(move || {
            // 第一条:合法二启;第二条:无关连接
            for stream in listener.incoming().flatten().take(2) {
                let _ = handle_second(stream, &expect);
            }
        });

        // 合法二启:魔数 + app id + 参数
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(format!("{MAGIC}\ntest-app\nmyapp://deep/link\n--flag").as_bytes())
            .unwrap();
        s.shutdown(std::net::Shutdown::Write).unwrap();
        let mut reply = [0u8; 2];
        s.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"ok", "合法二启应得到应答");

        // 无关连接:错 app id → 不应答(read 到 EOF)
        let mut s2 = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s2.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        s2.shutdown(std::net::Shutdown::Write).unwrap();
        let mut buf = Vec::new();
        let _ = s2.read_to_end(&mut buf);
        assert!(buf.is_empty(), "无关连接不应得到应答");
        h.join().unwrap();

        // 入队的参数正确(只有合法那条)
        let mut q = SECOND_INSTANCE_ARGS.lock().unwrap();
        let args = q.pop().expect("应有一条二启参数");
        assert!(q.is_empty(), "无关连接不应入队");
        drop(q);
        assert_eq!(args, vec!["myapp://deep/link", "--flag"]);
    }

    /// F1 回归:多条二启消息按 **FIFO** 派发(逐条 pop 是 LIFO,连续两次
    /// 深链点击会颠倒)——逐行复核 #80 时发现
    #[test]
    fn second_instance_pump_is_fifo() {
        let _seq = TEST_SEQ.lock().unwrap();
        SECOND_INSTANCE_ARGS
            .lock()
            .unwrap()
            .extend([vec!["第一".to_string()], vec!["第二".to_string()]]);
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        {
            let seen = seen.clone();
            set_on_second_instance(move |args| seen.borrow_mut().push(args[0].clone()));
        }
        pump_second_instance();
        ON_SECOND.with(|s| *s.borrow_mut() = None); // 摘回调,别漏到别的测试
        assert_eq!(*seen.borrow(), ["第一", "第二"], "二启派发必须按到达序");
    }

    /// F2 回归:主实例重复调用 `ensure_single_instance` 幂等返回 true——
    /// 修前会连到自己的 listener,把自家 argv 当二启转发并返回 false
    /// (调用方误退出 = 自杀)。逐行复核 #80 时发现
    #[test]
    fn ensure_single_instance_is_idempotent_for_primary() {
        let _seq = TEST_SEQ.lock().unwrap();
        // 唯一 id,避免与机器上其它进程/测试撞端口
        let id = format!("sv-test-idem-{}", std::process::id());
        assert!(ensure_single_instance(&id), "首调应成为主实例");
        assert!(
            ensure_single_instance(&id),
            "再调应幂等 true,而不是自转发后 false"
        );
        // 幂等路径不产生伪"二启"
        assert!(
            SECOND_INSTANCE_ARGS.lock().unwrap().is_empty(),
            "重复调用不应把自家 argv 当二启入队"
        );
    }

    /// 端口哈希:确定性 + 落在动态段
    #[test]
    fn port_hash_is_deterministic_and_in_range() {
        let p = port_of("com.example.app");
        assert_eq!(p, port_of("com.example.app"));
        assert!((49152..=65535).contains(&p));
        assert_ne!(p, port_of("com.example.other"), "不同 id 应大概率不同端口");
    }

    /// 非法协议名拒绝(不碰注册表)
    #[test]
    fn bad_scheme_rejected() {
        assert!(!set_as_default_protocol_client(""));
        assert!(!set_as_default_protocol_client("has space"));
        assert!(!set_as_default_protocol_client("in&ject"));
    }

    /// 崩溃落盘:panic 现场写进目录、原钩子仍在(链式)
    #[test]
    fn panic_hook_writes_crash_file() {
        let dir = std::env::temp_dir().join(format!("sv-crash-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        install_panic_hook(&dir);
        let _ = std::panic::catch_unwind(|| panic!("测试崩溃 boom"));
        // 恢复默认钩子,免得污染同进程其它测试的 panic 输出
        let _ = std::panic::take_hook();

        let entries: Vec<_> = std::fs::read_dir(&dir)
            .expect("崩溃目录应已建")
            .flatten()
            .collect();
        assert_eq!(entries.len(), 1, "应恰有一份崩溃报告");
        let body = std::fs::read_to_string(entries[0].path()).unwrap();
        assert!(body.contains("测试崩溃 boom"), "载荷应在:\n{body}");
        assert!(body.contains("app.rs"), "位置应在:\n{body}");
        assert!(body.contains("backtrace"), "回溯段应在:\n{body}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
