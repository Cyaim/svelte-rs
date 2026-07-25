//! arco 图标(A3 图标管线的组件库侧)。
//!
//! `d` 原文 vendored 自 @arco-design/web-react 2.66.16 的
//! `icon/react-icon/Icon*/index.js`(经 npmmirror,与 token 同版本 pin);
//! viewBox 全家 48、线性系 stroke-width 4 圆帽圆角、填充系 fillRule
//! evenodd——与上游 SVG 属性逐一对应。解析走 [`sv_ui::parse_svg_path`]
//! (弧转贝塞尔在彼处有 arco 全集契约测试);每次调用现解(几十段,µs 级,
//! 图标节点本就低频创建,不值得为它上缓存)。
//!
//! 用法(`.svelte` 里经 `{@attach}`,Rust 侧直接调):
//! ```ignore
//! let ic = doc.create_icon(sv_arco::icons::check());
//! doc.append(parent, ic); // 颜色吃 fg(继承),尺寸缺省 1em
//! ```

use sv_ui::IconData;

fn stroke(d: &str) -> IconData {
    IconData {
        segs: sv_ui::parse_svg_path(d).expect("vendored 图标应可解析"),
        viewbox: 48.0,
        stroke_width: 4.0,
        even_odd: false,
    }
}

fn fill(d: &str) -> IconData {
    IconData {
        segs: sv_ui::parse_svg_path(d).expect("vendored 图标应可解析"),
        viewbox: 48.0,
        stroke_width: 0.0,
        even_odd: true,
    }
}

/// ✓ 对勾(线性)
pub fn check() -> IconData {
    stroke("M41.678 11.05 19.05 33.678 6.322 20.95")
}

/// ✕ 关闭(线性)
pub fn close() -> IconData {
    stroke("M9.857 9.858 24 24m0 0 14.142 14.142M24 24 38.142 9.858M24 24 9.857 38.142")
}

/// ▾ 向下(线性)
pub fn down() -> IconData {
    stroke("M39.6 17.443 24.043 33 8.487 17.443")
}

/// 加载圈(线性开口圆;旋转动画待 transition,静态呈现)
pub fn loading() -> IconData {
    stroke("M42 24c0 9.941-8.059 18-18 18S6 33.941 6 24 14.059 6 24 6")
}

/// ✓ 实心圆(success)
pub fn check_circle_fill() -> IconData {
    fill(
        "M24 44c11.046 0 20-8.954 20-20S35.046 4 24 4 4 12.954 4 24s8.954 20 20 20Zm10.207-24.379a1 1 0 0 0 0-1.414l-1.414-1.414a1 1 0 0 0-1.414 0L22 26.172l-4.878-4.88a1 1 0 0 0-1.415 0l-1.414 1.415a1 1 0 0 0 0 1.414l7 7a1 1 0 0 0 1.414 0l11.5-11.5Z",
    )
}

/// ✕ 实心圆(error)
pub fn close_circle_fill() -> IconData {
    fill(
        "M24 44c11.046 0 20-8.954 20-20S35.046 4 24 4 4 12.954 4 24s8.954 20 20 20Zm4.955-27.771-4.95 4.95-4.95-4.95a1 1 0 0 0-1.414 0l-1.414 1.414a1 1 0 0 0 0 1.414l4.95 4.95-4.95 4.95a1 1 0 0 0 0 1.414l1.414 1.414a1 1 0 0 0 1.414 0l4.95-4.95 4.95 4.95a1 1 0 0 0 1.414 0l1.414-1.414a1 1 0 0 0 0-1.414l-4.95-4.95 4.95-4.95a1 1 0 0 0 0-1.414l-1.414-1.414a1 1 0 0 0-1.414 0Z",
    )
}

/// ! 实心圆(warning)
pub fn exclamation_circle_fill() -> IconData {
    fill(
        "M24 44c11.046 0 20-8.954 20-20S35.046 4 24 4 4 12.954 4 24s8.954 20 20 20Zm-2-11a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1h-2a1 1 0 0 0-1 1v2Zm4-18a1 1 0 0 0-1-1h-2a1 1 0 0 0-1 1v12a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1V15Z",
    )
}

/// i 实心圆(info)
pub fn info_circle_fill() -> IconData {
    fill(
        "M24 44c11.046 0 20-8.954 20-20S35.046 4 24 4 4 12.954 4 24s8.954 20 20 20Zm2-30a1 1 0 0 0-1-1h-2a1 1 0 0 0-1 1v2a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1v-2Zm0 17h1a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1h-6a1 1 0 0 1-1-1v-2a1 1 0 0 1 1-1h1v-8a1 1 0 0 1-1-1v-2a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v11Z",
    )
}

/// 便捷挂载:建图标、定尺寸、进父节点(`.svelte` 的 `{@attach}` 一行用)
pub fn mount_icon(doc: &sv_ui::Doc, parent: sv_ui::ViewId, data: IconData, size: f32) {
    let ic = doc.create_icon(data);
    doc.append(parent, ic);
    doc.update_style(ic, |s| {
        s.width = Some(size);
        s.height = Some(size);
    });
}
