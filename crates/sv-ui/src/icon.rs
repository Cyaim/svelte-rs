//! 矢量图标内容原语(A3 图标管线的场景树侧)。
//!
//! [`parse_svg_path`] 把 SVG `<path d="…">` 解析成 [`IconSeg`] 序列——
//! 支持 M/m L/l H/h V/v C/c S/s Q/q T/t A/a Z/z、隐式命令重复、SVG 的
//! 全部数字词法怪癖(`4-4.95` 负号分隔、`.5.5` 双小数点分隔、弧的
//! 单字符标志位可与后续数字粘连)。**弧(A/a)按端点参数化转中心参数化
//! 后拆 ≤90° 段逐段转三次贝塞尔**(SVG 1.1 F.6 的标准数学)——调研 26
//! 点名的图标管线深坑就是这一段,正面实现并以 arco 真实图标钉测试。
//!
//! 渲染侧(sv-shell)把 [`IconSeg`] 按内容盒缩放后交给 Painter 的
//! `fill_path`/`stroke_path`;颜色吃 `Style.fg`(继承),尺寸缺省 1em。

use crate::{Doc, ElementKind, ViewId, dirty};

/// 路径段(已消解为绝对坐标的最小动词集:直线 + 三次贝塞尔 + 闭合;
/// Q/T/A 在解析期降为三次曲线,渲染侧无需再懂弧)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum IconSeg {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

/// 一枚图标的内容(kind = [`ElementKind::Icon`] 节点的载荷)。
#[derive(Clone, PartialEq, Debug)]
pub struct IconData {
    pub segs: Vec<IconSeg>,
    /// 源 viewBox 边长(arco 全家 48;按内容盒等比缩放)
    pub viewbox: f32,
    /// 描边宽(viewBox 坐标系;0 = 填充图标。arco 线性图标 stroke-width 4)
    pub stroke_width: f32,
    /// 填充规则 evenodd(arco fill 图标标注 fillRule: evenodd)
    pub even_odd: bool,
}

impl Doc {
    /// 建一枚图标节点(`fg` 上色、缺省 1em 见方;内容不可变——换图标换节点)
    pub fn create_icon(&self, data: IconData) -> ViewId {
        let id = self.create(ElementKind::Icon, "");
        self.with_inner_mut(|inner| {
            if let Some(n) = inner.nodes.get_mut(id) {
                n.icon = Some(Box::new(data));
            }
        });
        // create 已 bump 过 Paint;固有尺寸(1em)刚生效再记 Measure
        self.bump(dirty::DirtyItem::Measure { id });
        id
    }
}

// ---------------------------------------------------------------------------
// SVG path `d` 解析
// ---------------------------------------------------------------------------

struct PathLexer<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> PathLexer<'a> {
    fn skip_sep(&mut self) {
        while self.pos < self.s.len()
            && matches!(self.s[self.pos], b' ' | b',' | b'\n' | b'\t' | b'\r')
        {
            self.pos += 1;
        }
    }

    /// 下一个命令字母(跳过分隔;数字打头则返回 None——隐式重复)
    fn next_cmd(&mut self) -> Option<u8> {
        self.skip_sep();
        let c = *self.s.get(self.pos)?;
        if c.is_ascii_alphabetic() {
            self.pos += 1;
            Some(c)
        } else {
            None
        }
    }

    /// SVG 数字:`[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?`。负号/新小数点即分隔
    fn number(&mut self) -> Result<f32, String> {
        self.skip_sep();
        let start = self.pos;
        let s = self.s;
        let mut p = self.pos;
        if p < s.len() && (s[p] == b'+' || s[p] == b'-') {
            p += 1;
        }
        let mut seen_digit = false;
        while p < s.len() && s[p].is_ascii_digit() {
            p += 1;
            seen_digit = true;
        }
        if p < s.len() && s[p] == b'.' {
            p += 1;
            while p < s.len() && s[p].is_ascii_digit() {
                p += 1;
                seen_digit = true;
            }
        }
        if !seen_digit {
            return Err(format!("位置 {start} 处期望数字"));
        }
        if p < s.len() && (s[p] == b'e' || s[p] == b'E') {
            let mut q = p + 1;
            if q < s.len() && (s[q] == b'+' || s[q] == b'-') {
                q += 1;
            }
            if q < s.len() && s[q].is_ascii_digit() {
                while q < s.len() && s[q].is_ascii_digit() {
                    q += 1;
                }
                p = q;
            }
        }
        let text = std::str::from_utf8(&s[start..p]).map_err(|_| "非 ASCII".to_string())?;
        self.pos = p;
        text.parse::<f32>()
            .map_err(|e| format!("数字 `{text}`: {e}"))
    }

    /// 弧标志位:恰一个 '0'/'1'(可与后续数字粘连,不能按 number 读)
    fn flag(&mut self) -> Result<bool, String> {
        self.skip_sep();
        match self.s.get(self.pos) {
            Some(b'0') => {
                self.pos += 1;
                Ok(false)
            }
            Some(b'1') => {
                self.pos += 1;
                Ok(true)
            }
            _ => Err(format!("位置 {} 处期望弧标志 0/1", self.pos)),
        }
    }
}

/// 端点参数化弧 → 三次贝塞尔序列(SVG 1.1 附录 F.6;拆 ≤90° 段)。
/// 退化(半径 0 / 起终点重合)按规范降级为直线
#[allow(clippy::too_many_arguments)]
fn arc_to_cubics(
    out: &mut Vec<IconSeg>,
    (x1, y1): (f32, f32),
    (mut rx, mut ry): (f32, f32),
    rot_deg: f32,
    large: bool,
    sweep: bool,
    (x2, y2): (f32, f32),
) {
    if rx == 0.0 || ry == 0.0 || (x1 == x2 && y1 == y2) {
        out.push(IconSeg::LineTo(x2, y2));
        return;
    }
    (rx, ry) = (rx.abs(), ry.abs());
    let phi = rot_deg.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    // F.6.5.1:中点坐标系
    let dx2 = (x1 - x2) / 2.0;
    let dy2 = (y1 - y2) / 2.0;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;
    // F.6.6:半径不足则等比放大
    let lambda = (x1p / rx).powi(2) + (y1p / ry).powi(2);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    // F.6.5.2:圆心
    let num = (rx * ry).powi(2) - (rx * y1p).powi(2) - (ry * x1p).powi(2);
    let den = (rx * y1p).powi(2) + (ry * x1p).powi(2);
    let mut coef = (num.max(0.0) / den).sqrt();
    if large == sweep {
        coef = -coef;
    }
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) / 2.0;
    // F.6.5.4-6:起始角与扫角
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
        let mut a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };
    let theta1 = ang(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dtheta = ang(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    use std::f32::consts::PI;
    if !sweep && dtheta > 0.0 {
        dtheta -= 2.0 * PI;
    } else if sweep && dtheta < 0.0 {
        dtheta += 2.0 * PI;
    }
    // 拆 ≤90° 段,每段标准圆弧贝塞尔常数
    let n = (dtheta.abs() / (PI / 2.0)).ceil().max(1.0) as u32;
    let delta = dtheta / n as f32;
    let k = 4.0 / 3.0 * (delta / 4.0).tan();
    let mut t = theta1;
    for _ in 0..n {
        let (s1, c1) = t.sin_cos();
        let (s2, c2) = (t + delta).sin_cos();
        // 单位圆上的段端点与控制点 → 椭圆 → 旋转平移回用户系
        let map = |px: f32, py: f32| -> (f32, f32) {
            let ex = rx * px;
            let ey = ry * py;
            (
                cos_phi * ex - sin_phi * ey + cx,
                sin_phi * ex + cos_phi * ey + cy,
            )
        };
        let (p1x, p1y) = map(c1 - k * s1, s1 + k * c1);
        let (p2x, p2y) = map(c2 + k * s2, s2 - k * c2);
        let (ex, ey) = map(c2, s2);
        out.push(IconSeg::CubicTo(p1x, p1y, p2x, p2y, ex, ey));
        t += delta;
    }
}

/// 解析 SVG `<path d="…">`(见模块文档;错误带字节位置)。
pub fn parse_svg_path(d: &str) -> Result<Vec<IconSeg>, String> {
    let mut lx = PathLexer {
        s: d.as_bytes(),
        pos: 0,
    };
    let mut out = Vec::new();
    let (mut cx, mut cy) = (0.0f32, 0.0f32); // 当前点
    let (mut sx, mut sy) = (0.0f32, 0.0f32); // 子路径起点(Z 回到这)
    // 平滑命令的反射基准(上一命令的末控制点;S/T 语义)
    let mut last_cubic_ctrl: Option<(f32, f32)> = None;
    let mut last_quad_ctrl: Option<(f32, f32)> = None;
    let mut cmd: u8 = 0;

    loop {
        lx.skip_sep();
        if lx.pos >= lx.s.len() {
            break;
        }
        if let Some(c) = lx.next_cmd() {
            cmd = c;
        } else if cmd == 0 {
            return Err("path 应以命令字母开头".into());
        } else if cmd == b'M' {
            cmd = b'L'; // 隐式重复:M 的后续坐标是 L
        } else if cmd == b'm' {
            cmd = b'l';
        } else if cmd == b'Z' || cmd == b'z' {
            // Z 无参,不存在隐式重复——`Z5` 这类病态输入必须报错;
            // 放进 Z 臂会零消费 token 死循环(复核 #91 查获)
            return Err(format!("位置 {} 处 Z 后不应有参数", lx.pos));
        }
        let rel = cmd.is_ascii_lowercase();
        let up = cmd.to_ascii_uppercase();
        // 命令处理后按需清反射基准
        let mut new_cubic_ctrl = None;
        let mut new_quad_ctrl = None;
        match up {
            b'M' => {
                let x = lx.number()?;
                let y = lx.number()?;
                (cx, cy) = if rel { (cx + x, cy + y) } else { (x, y) };
                (sx, sy) = (cx, cy);
                out.push(IconSeg::MoveTo(cx, cy));
            }
            b'L' => {
                let x = lx.number()?;
                let y = lx.number()?;
                (cx, cy) = if rel { (cx + x, cy + y) } else { (x, y) };
                out.push(IconSeg::LineTo(cx, cy));
            }
            b'H' => {
                let x = lx.number()?;
                cx = if rel { cx + x } else { x };
                out.push(IconSeg::LineTo(cx, cy));
            }
            b'V' => {
                let y = lx.number()?;
                cy = if rel { cy + y } else { y };
                out.push(IconSeg::LineTo(cx, cy));
            }
            b'C' => {
                let (x1, y1) = (lx.number()?, lx.number()?);
                let (x2, y2) = (lx.number()?, lx.number()?);
                let (x, y) = (lx.number()?, lx.number()?);
                let (ax1, ay1) = if rel { (cx + x1, cy + y1) } else { (x1, y1) };
                let (ax2, ay2) = if rel { (cx + x2, cy + y2) } else { (x2, y2) };
                (cx, cy) = if rel { (cx + x, cy + y) } else { (x, y) };
                out.push(IconSeg::CubicTo(ax1, ay1, ax2, ay2, cx, cy));
                new_cubic_ctrl = Some((ax2, ay2));
            }
            b'S' => {
                // 首控制点 = 反射上一末控制点(无则 = 当前点)
                let (rx1, ry1) = match last_cubic_ctrl {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                let (x2, y2) = (lx.number()?, lx.number()?);
                let (x, y) = (lx.number()?, lx.number()?);
                let (ax2, ay2) = if rel { (cx + x2, cy + y2) } else { (x2, y2) };
                (cx, cy) = if rel { (cx + x, cy + y) } else { (x, y) };
                out.push(IconSeg::CubicTo(rx1, ry1, ax2, ay2, cx, cy));
                new_cubic_ctrl = Some((ax2, ay2));
            }
            b'Q' => {
                let (qx, qy) = (lx.number()?, lx.number()?);
                let (x, y) = (lx.number()?, lx.number()?);
                let (aqx, aqy) = if rel { (cx + qx, cy + qy) } else { (qx, qy) };
                let (nx, ny) = if rel { (cx + x, cy + y) } else { (x, y) };
                // 二次升三次
                let c1 = (cx + 2.0 / 3.0 * (aqx - cx), cy + 2.0 / 3.0 * (aqy - cy));
                let c2 = (nx + 2.0 / 3.0 * (aqx - nx), ny + 2.0 / 3.0 * (aqy - ny));
                out.push(IconSeg::CubicTo(c1.0, c1.1, c2.0, c2.1, nx, ny));
                (cx, cy) = (nx, ny);
                new_quad_ctrl = Some((aqx, aqy));
            }
            b'T' => {
                let (aqx, aqy) = match last_quad_ctrl {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                let (x, y) = (lx.number()?, lx.number()?);
                let (nx, ny) = if rel { (cx + x, cy + y) } else { (x, y) };
                let c1 = (cx + 2.0 / 3.0 * (aqx - cx), cy + 2.0 / 3.0 * (aqy - cy));
                let c2 = (nx + 2.0 / 3.0 * (aqx - nx), ny + 2.0 / 3.0 * (aqy - ny));
                out.push(IconSeg::CubicTo(c1.0, c1.1, c2.0, c2.1, nx, ny));
                (cx, cy) = (nx, ny);
                new_quad_ctrl = Some((aqx, aqy));
            }
            b'A' => {
                let (arx, ary) = (lx.number()?, lx.number()?);
                let rot = lx.number()?;
                let large = lx.flag()?;
                let sweep = lx.flag()?;
                let (x, y) = (lx.number()?, lx.number()?);
                let (nx, ny) = if rel { (cx + x, cy + y) } else { (x, y) };
                arc_to_cubics(&mut out, (cx, cy), (arx, ary), rot, large, sweep, (nx, ny));
                (cx, cy) = (nx, ny);
            }
            b'Z' => {
                out.push(IconSeg::Close);
                (cx, cy) = (sx, sy);
            }
            other => return Err(format!("不支持的 path 命令 `{}`", other as char)),
        }
        last_cubic_ctrl = new_cubic_ctrl;
        last_quad_ctrl = new_quad_ctrl;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// arco 真实图标全集钉解析器(线性四枚 + 填充四枚的 `d` 原文;
    /// 覆盖 M/m 隐式 L、c/C/S/s、a(弧)、h/v、Z、负号分隔、小数粘连)
    #[test]
    fn arco_icon_paths_all_parse() {
        let cases: &[(&str, &str)] = &[
            ("check", "M41.678 11.05 19.05 33.678 6.322 20.95"),
            (
                "close",
                "M9.857 9.858 24 24m0 0 14.142 14.142M24 24 38.142 9.858M24 24 9.857 38.142",
            ),
            ("down", "M39.6 17.443 24.043 33 8.487 17.443"),
            (
                "loading",
                "M42 24c0 9.941-8.059 18-18 18S6 33.941 6 24 14.059 6 24 6",
            ),
            (
                "check-circle-fill",
                "M24 44c11.046 0 20-8.954 20-20S35.046 4 24 4 4 12.954 4 24s8.954 20 20 20Zm10.207-24.379a1 1 0 0 0 0-1.414l-1.414-1.414a1 1 0 0 0-1.414 0L22 26.172l-4.878-4.88a1 1 0 0 0-1.415 0l-1.414 1.415a1 1 0 0 0 0 1.414l7 7a1 1 0 0 0 1.414 0l11.5-11.5Z",
            ),
            (
                "info-circle-fill",
                "M24 44c11.046 0 20-8.954 20-20S35.046 4 24 4 4 12.954 4 24s8.954 20 20 20Zm2-30a1 1 0 0 0-1-1h-2a1 1 0 0 0-1 1v2a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1v-2Zm0 17h1a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1h-6a1 1 0 0 1-1-1v-2a1 1 0 0 1 1-1h1v-8a1 1 0 0 1-1-1v-2a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v11Z",
            ),
        ];
        for (name, d) in cases {
            let segs = parse_svg_path(d).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!segs.is_empty(), "{name} 应有段");
            // 全部坐标有限且落在 viewBox 邻域(弧转换炸出 NaN/飞点在此现形)
            for s in &segs {
                let pts: Vec<f32> = match *s {
                    IconSeg::MoveTo(x, y) | IconSeg::LineTo(x, y) => vec![x, y],
                    IconSeg::CubicTo(a, b, c, d2, e, f) => vec![a, b, c, d2, e, f],
                    IconSeg::Close => vec![],
                };
                for v in pts {
                    assert!(
                        v.is_finite() && (-24.0..=72.0).contains(&v),
                        "{name} 飞点:{v}"
                    );
                }
            }
        }
    }

    /// 弧转贝塞尔的几何正确性:两段半圆弧拼整圆,包围盒应 ≈ 圆的包围盒
    #[test]
    fn arc_conversion_roundtrip_circle() {
        // M 4 24 a 20 20 0 1 0 40 0 a 20 20 0 1 0 -40 0 → 圆心(24,24) r=20
        let segs = parse_svg_path("M4 24a20 20 0 1 0 40 0a20 20 0 1 0-40 0").expect("应解析");
        let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        // 粗采样贝塞尔逼近包围盒
        let (mut px, mut py) = (0.0f32, 0.0f32);
        for s in &segs {
            match *s {
                IconSeg::MoveTo(x, y) | IconSeg::LineTo(x, y) => {
                    (px, py) = (x, y);
                    (minx, miny) = (minx.min(x), miny.min(y));
                    (maxx, maxy) = (maxx.max(x), maxy.max(y));
                }
                IconSeg::CubicTo(x1, y1, x2, y2, x, y) => {
                    for t in [0.25f32, 0.5, 0.75, 1.0] {
                        let u = 1.0 - t;
                        let bx = u * u * u * px
                            + 3.0 * u * u * t * x1
                            + 3.0 * u * t * t * x2
                            + t * t * t * x;
                        let by = u * u * u * py
                            + 3.0 * u * u * t * y1
                            + 3.0 * u * t * t * y2
                            + t * t * t * y;
                        (minx, miny) = (minx.min(bx), miny.min(by));
                        (maxx, maxy) = (maxx.max(bx), maxy.max(by));
                    }
                    (px, py) = (x, y);
                }
                IconSeg::Close => {}
            }
        }
        for (got, want) in [(minx, 4.0), (miny, 4.0), (maxx, 44.0), (maxy, 44.0)] {
            assert!(
                (got - want).abs() < 0.5,
                "圆包围盒偏差:got {got} want {want}"
            );
        }
    }

    /// 病态词法:负号分隔、`.5.5`、标志位与数字粘连
    #[test]
    fn cursed_number_lexing() {
        assert!(parse_svg_path("M1-2L-3-4").is_ok(), "负号分隔");
        assert!(parse_svg_path("M.5.5L1.5.5").is_ok(), "双小数点分隔");
        assert!(parse_svg_path("M0 0a1 1 0 011 1").is_ok(), "弧标志粘连");
        assert!(parse_svg_path("M0 0X9").is_err(), "未知命令应报错");
        assert!(
            parse_svg_path("L1 2").is_ok(),
            "非 M 开头(宽容:当前点起于原点)"
        );
        // 复核 #91:Z 后跟数字曾零消费死循环——必须**立即**报错
        assert!(
            parse_svg_path("M0 0Z5").is_err(),
            "Z 带参应报错(修前死循环)"
        );
        assert!(parse_svg_path("M0 0z-1z").is_err(), "z 带参同样");
        assert!(parse_svg_path("M0 0L1 2Z").is_ok(), "正常 Z 收尾不受影响");
        assert!(parse_svg_path("M0 0ZM1 1Z").is_ok(), "Z 后接新子路径合法");
    }
}
