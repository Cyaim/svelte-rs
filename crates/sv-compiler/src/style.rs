//! 样式语言 → Style 字段赋值代码(**C1 批次:真 CSS 语法封闭子集**,ADR-8)。
//!
//! - 规则:`.类`(scoped)、元素类型(view/text/button/checkbox)、`:root { --x }` 变量;
//!   伪类 `:hover`/`:active`/`:focus`(独立规则或 CSS 嵌套 `& :pseudo` 形态)
//! - 声明:标准属性名 + 本地简名;padding/margin 1–4 值简写与 `-left` 系长手;
//!   `border: 1px solid <color>` 与 `border: none`;`cursor`
//! - 单位:px / rem(编译期 ×16)/ 裸数;em/%/vw/vh 报错引导(P2/C2)
//! - 颜色:#hex(3/4/6/8)、rgb()/rgba()(逗号与现代空格斜杠语法)、hsl()/hwb()、
//!   常用命名色、transparent、currentColor(→ 继承)
//! - `var(--x)`(含 fallback)编译期文本代入
//!
//! 一切在编译期折叠成 `Style` 字段赋值,零运行时解析。

use std::collections::HashMap;

use proc_macro2::TokenStream;
use quote::quote;

use crate::CompileError;

/// 一个样式规则组:基础 + 伪类变体
#[derive(Clone, Default)]
pub struct ClassStyle {
    pub base: TokenStream,
    pub hover: Option<TokenStream>,
    pub active: Option<TokenStream>,
    /// `:focus`(R1 档 B):走焦点链,不是指针状态 —— 键盘用户唯一的
    /// 位置反馈,缺了它纯键盘操作就是盲飞
    pub focus: Option<TokenStream>,
    /// `:disabled`(A2 Phase 2 清账):跟随 disabled 属性的响应式镜像信号,
    /// 不是指针/焦点状态
    pub disabled: Option<TokenStream>,
}

/// `<style>` 块编译产物
#[derive(Default)]
pub struct StyleSheet {
    /// `.name` 规则(scoped 类)
    pub classes: HashMap<String, ClassStyle>,
    /// 元素类型规则(`text { }` 作用于组件内全部该类元素)
    pub elements: HashMap<String, ClassStyle>,
}

const ELEMENT_NAMES: &[&str] = &[
    "view",
    "text",
    "button",
    "checkbox",
    "input",
    "textarea",
    "animation",
];
const REM: f32 = 16.0;

struct BlockParser<'a> {
    source: &'a str,
    block: &'a str,
    offset: usize,
    pos: usize,
}

impl<'a> BlockParser<'a> {
    fn err(&self, rel: usize, msg: impl Into<String>) -> CompileError {
        CompileError::at_offset(self.source, self.offset + rel, msg)
    }

    fn skip_trivia(&mut self) -> Result<(), CompileError> {
        loop {
            let rest = &self.block[self.pos..];
            if let Some(c) = rest.chars().next()
                && c.is_whitespace()
            {
                self.pos += c.len_utf8();
                continue;
            }
            if rest.starts_with("/*") {
                match rest.find("*/") {
                    Some(end) => {
                        self.pos += end + 2;
                        continue;
                    }
                    None => return Err(self.err(self.pos, "style 注释未闭合")),
                }
            }
            return Ok(());
        }
    }

    fn read_ident(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.block[self.pos..].chars().next() {
            if c.is_alphanumeric() || c == '_' || c == '-' {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        self.block[start..self.pos].to_string()
    }

    /// 读平衡花括号体(支持一层嵌套规则),返回内文
    fn read_braced(&mut self) -> Result<&'a str, CompileError> {
        assert!(self.block[self.pos..].starts_with('{'));
        self.pos += 1;
        let start = self.pos;
        let mut depth = 1usize;
        while let Some(c) = self.block[self.pos..].chars().next() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        let body = &self.block[start..self.pos];
                        self.pos += 1;
                        return Ok(body);
                    }
                }
                _ => {}
            }
            self.pos += c.len_utf8();
        }
        Err(self.err(start, "style 规则花括号未闭合"))
    }
}

/// 解析 `<style>` 块
pub fn parse_style_block(
    source: &str,
    block: &str,
    offset: usize,
) -> Result<StyleSheet, CompileError> {
    let mut sheet = StyleSheet::default();
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut p = BlockParser {
        source,
        block,
        offset,
        pos: 0,
    };

    // 第一遍:提取 :root { --x: v } 变量(可写在任意位置,先收齐再解析规则)
    {
        let mut q = BlockParser {
            source,
            block,
            offset,
            pos: 0,
        };
        loop {
            q.skip_trivia()?;
            if q.pos >= block.len() {
                break;
            }
            if block[q.pos..].starts_with(":root") {
                q.pos += ":root".len();
                q.skip_trivia()?;
                if !block[q.pos..].starts_with('{') {
                    return Err(q.err(q.pos, ":root 后应为 `{ --变量: 值; }`"));
                }
                let body = q.read_braced()?;
                for decl in body.split(';') {
                    let decl = decl.trim();
                    if decl.is_empty() {
                        continue;
                    }
                    let Some((k, v)) = decl.split_once(':') else {
                        return Err(q.err(q.pos, format!("`{decl}` 不是 `--变量: 值`")));
                    };
                    let k = k.trim();
                    if !k.starts_with("--") {
                        return Err(
                            q.err(q.pos, ":root 里只放 --自定义属性(普通样式写到类/元素规则)")
                        );
                    }
                    vars.insert(k.to_string(), v.trim().to_string());
                }
            } else {
                // 跳过一条完整规则
                while let Some(c) = block[q.pos..].chars().next() {
                    if c == '{' {
                        break;
                    }
                    q.pos += c.len_utf8();
                }
                if q.pos < block.len() {
                    q.read_braced()?;
                } else {
                    break;
                }
            }
        }
    }

    // 第二遍:规则
    loop {
        p.skip_trivia()?;
        if p.pos >= block.len() {
            break;
        }
        if block[p.pos..].starts_with(":root") {
            // 已在第一遍处理,跳过
            p.pos += ":root".len();
            p.skip_trivia()?;
            p.read_braced()?;
            continue;
        }
        let (is_class, name, name_rel) = if block[p.pos..].starts_with('.') {
            p.pos += 1;
            let rel = p.pos;
            (true, p.read_ident(), rel)
        } else {
            let rel = p.pos;
            (false, p.read_ident(), rel)
        };
        if name.is_empty() {
            return Err(p.err(p.pos, "应为 `.类名`、元素名或 :root 规则"));
        }
        if !is_class && !ELEMENT_NAMES.contains(&name.as_str()) {
            return Err(p.err(
                name_rel,
                format!(
                    "未知元素选择器 `{name}`(支持 {}; 类选择器加 `.` 前缀)",
                    ELEMENT_NAMES.join("/")
                ),
            ));
        }
        // 可选伪类(规则头形态 `.btn:hover`)
        let mut pseudo: Option<&str> = None;
        if block[p.pos..].starts_with(':') {
            p.pos += 1;
            let rel = p.pos;
            let ps = p.read_ident();
            pseudo = Some(match ps.as_str() {
                "hover" => "hover",
                "active" => "active",
                "focus" => "focus",
                "disabled" => "disabled",
                other => {
                    return Err(p.err(
                        rel,
                        format!("暂支持 :hover/:active/:focus/:disabled,收到 `:{other}`"),
                    ));
                }
            });
        }
        p.skip_trivia()?;
        if !block[p.pos..].starts_with('{') {
            return Err(p.err(p.pos, format!("`{name}` 后应为 `{{ 声明 }}`")));
        }
        let body_rel = p.pos + 1;
        let body = p.read_braced()?;

        // 解析规则体:声明 + 嵌套 `&:pseudo { }`
        let (base, mut hover, mut active, mut focus, mut disabled) =
            parse_rule_body(source, body, offset + body_rel, &vars)?;
        let entry = if is_class {
            sheet.classes.entry(name.clone()).or_default()
        } else {
            sheet.elements.entry(name.clone()).or_default()
        };
        // 伪类规则头里不许再嵌套伪类(`.x:active { &:hover {} }` 会把 hover
        // 悄悄并进类的 hover 槽——语义混乱,四个头统一拒绝;复核 #91 把
        // 原本只装在 hover 头上的这道防线补齐到全部)
        if pseudo.is_some()
            && (hover.is_some() || active.is_some() || focus.is_some() || disabled.is_some())
        {
            return Err(p.err(body_rel, "伪类规则里不能再嵌套伪类"));
        }
        let (base_slot, msg) = match pseudo {
            Some("hover") => {
                hover = Some(base.clone());
                (None, "hover")
            }
            Some("active") => {
                active = Some(base.clone());
                (None, "active")
            }
            Some("focus") => {
                focus = Some(base.clone());
                (None, "focus")
            }
            Some("disabled") => {
                disabled = Some(base.clone());
                (None, "disabled")
            }
            _ => (Some(base), "base"),
        };
        if let Some(b) = base_slot {
            if !entry.base.is_empty() {
                return Err(p.err(name_rel, format!("`{name}` 重复定义")));
            }
            entry.base = b;
        }
        if let Some(h) = hover {
            if entry.hover.is_some() {
                return Err(p.err(name_rel, format!("`{name}:hover` 重复定义")));
            }
            entry.hover = Some(h);
        }
        if let Some(a) = active {
            if entry.active.is_some() {
                return Err(p.err(name_rel, format!("`{name}:active` 重复定义")));
            }
            entry.active = Some(a);
        }
        if let Some(f) = focus {
            if entry.focus.is_some() {
                return Err(p.err(name_rel, format!("`{name}:focus` 重复定义")));
            }
            entry.focus = Some(f);
        }
        if let Some(d) = disabled {
            if entry.disabled.is_some() {
                return Err(p.err(name_rel, format!("`{name}:disabled` 重复定义")));
            }
            entry.disabled = Some(d);
        }
        let _ = msg;
    }
    Ok(sheet)
}

/// 规则体:声明序列 + CSS 嵌套 `&:hover` / `&:active` / `&:focus`
type RuleBody = (
    TokenStream,
    Option<TokenStream>,
    Option<TokenStream>,
    Option<TokenStream>,
    Option<TokenStream>,
);

fn parse_rule_body(
    source: &str,
    body: &str,
    offset: usize,
    vars: &HashMap<String, String>,
) -> Result<RuleBody, CompileError> {
    let mut decls = String::new();
    let mut hover = None;
    let mut active = None;
    let mut focus = None;
    let mut disabled = None;
    let mut p = BlockParser {
        source,
        block: body,
        offset,
        pos: 0,
    };
    loop {
        p.skip_trivia()?;
        if p.pos >= body.len() {
            break;
        }
        if body[p.pos..].starts_with('&') {
            p.pos += 1;
            p.skip_trivia()?;
            if !body[p.pos..].starts_with(':') {
                return Err(p.err(
                    p.pos,
                    "嵌套规则 v0 支持 `&:hover` / `&:active` / `&:focus` / `&:disabled`",
                ));
            }
            p.pos += 1;
            let rel = p.pos;
            let ps = p.read_ident();
            p.skip_trivia()?;
            if !body[p.pos..].starts_with('{') {
                return Err(p.err(p.pos, "嵌套伪类后应为 `{ 声明 }`"));
            }
            let nested_rel = p.pos + 1;
            let nested = p.read_braced()?;
            let setters = parse_style_with_vars(source, nested, offset + nested_rel, vars)?;
            match ps.as_str() {
                "hover" => hover = Some(setters),
                "active" => active = Some(setters),
                "focus" => focus = Some(setters),
                "disabled" => disabled = Some(setters),
                other => {
                    return Err(p.err(
                        rel,
                        format!("嵌套伪类支持 hover/active/focus/disabled,收到 `{other}`"),
                    ));
                }
            }
        } else {
            // 声明:读到 ';' 或体尾
            let start = p.pos;
            while let Some(c) = body[p.pos..].chars().next() {
                if c == ';' {
                    break;
                }
                if c == '{' {
                    return Err(p.err(p.pos, "此处不应出现 `{`(嵌套规则要以 `&` 开头)"));
                }
                p.pos += c.len_utf8();
            }
            decls.push_str(&body[start..p.pos]);
            decls.push(';');
            if p.pos < body.len() {
                p.pos += 1; // ';'
            }
        }
    }
    let base = parse_style_with_vars(source, &decls, offset, vars)?;
    Ok((base, hover, active, focus, disabled))
}

/// 解析声明串(内联 style="" 与简写属性也走这里;无变量环境)
pub fn parse_style(
    source: &str,
    style_str: &str,
    offset: usize,
) -> Result<TokenStream, CompileError> {
    parse_style_with_vars(source, style_str, offset, &HashMap::new())
}

fn substitute_vars(value: &str, vars: &HashMap<String, String>) -> Result<String, String> {
    let mut out = value.to_string();
    for _ in 0..8 {
        let Some(pos) = out.find("var(") else {
            return Ok(out);
        };
        let after = &out[pos + 4..];
        let Some(close) = after.find(')') else {
            return Err("var( 未闭合".into());
        };
        let inner = &after[..close];
        let (name, fallback) = match inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner.trim(), None),
        };
        let replacement = match vars.get(name) {
            Some(v) => v.clone(),
            None => match fallback {
                Some(f) => f.to_string(),
                None => {
                    return Err(format!(
                        "未定义的变量 `{name}`(在 :root 里声明,或给 fallback)"
                    ));
                }
            },
        };
        out = format!(
            "{}{}{}",
            &out[..pos],
            replacement,
            &out[pos + 4 + close + 1..]
        );
    }
    Ok(out)
}

fn parse_style_with_vars(
    source: &str,
    style_str: &str,
    offset: usize,
    vars: &HashMap<String, String>,
) -> Result<TokenStream, CompileError> {
    let mut setters = TokenStream::new();
    let mut cursor_pos = 0usize;
    for decl in style_str.split(';') {
        let decl_offset = offset + cursor_pos;
        cursor_pos += decl.len() + 1;
        let decl = decl.trim();
        if decl.is_empty() {
            continue;
        }
        let Some((key, raw_value)) = decl.split_once(':') else {
            return Err(CompileError::at_offset(
                source,
                decl_offset,
                format!("样式项 `{decl}` 缺少冒号(应为 `键:值`)"),
            ));
        };
        let key = key.trim();
        let err = |msg: String| CompileError::at_offset(source, decl_offset, msg);
        let value = substitute_vars(raw_value.trim(), vars).map_err(err)?;
        let value = value.trim();

        let num = |v: &str| -> Result<f32, CompileError> { parse_length(key, v).map_err(err) };
        let nums = || -> Result<Vec<f32>, CompileError> {
            value
                .split_whitespace()
                .map(|v| parse_length(key, v).map_err(err))
                .collect()
        };

        let stmt = match key {
            // ---- 盒模型 ----
            "padding" | "margin" => {
                let vs = nums()?;
                let (t, r, b, l) = expand_shorthand(&vs)
                    .ok_or_else(|| err(format!("`{key}` 接受 1–4 个长度值,收到 {}", vs.len())))?;
                let field = quote::format_ident!("{key}");
                quote! { s.#field = ::sv_ui::Edges { top: #t, right: #r, bottom: #b, left: #l }; }
            }
            k if k.starts_with("padding-") || k.starts_with("margin-") => {
                let (field, side) = k.split_once('-').unwrap();
                let field = quote::format_ident!("{field}");
                let v = num(value)?;
                let side = match side {
                    "top" => quote! { top },
                    "right" => quote! { right },
                    "bottom" => quote! { bottom },
                    "left" => quote! { left },
                    _ => return Err(err(format!("未知方向 `{k}`"))),
                };
                quote! { s.#field.#side = #v; }
            }
            "border" => {
                if value == "none" {
                    quote! { s.border = None; }
                } else {
                    // `[solid] <宽度> [solid] [<颜色>]`(颜色可含空格,如 rgb(1, 2, 3);
                    // dashed/dotted P2,v0 仅实线):按顺序剥离
                    for bad in ["dashed", "dotted", "double"] {
                        if value.split_whitespace().any(|t| t == bad) {
                            return Err(err(format!("边框样式 `{bad}` 暂不支持(P2),v0 仅实线")));
                        }
                    }
                    let mut rest = value.trim();
                    if let Some(r) = rest.strip_prefix("solid") {
                        rest = r.trim_start();
                    }
                    let (w_tok, after) = match rest.find(char::is_whitespace) {
                        Some(i) => (&rest[..i], rest[i..].trim_start()),
                        None => (rest, ""),
                    };
                    let w = parse_length("border", w_tok).map_err(err)?;
                    let mut rest = after;
                    if let Some(r) = rest.strip_prefix("solid") {
                        rest = r.trim_start();
                    }
                    let c = color(if rest.is_empty() { "black" } else { rest }).map_err(err)?;
                    quote! { s.border = Some(::sv_ui::Border { width: #w, color: #c }); }
                }
            }
            "gap" | "row-gap" | "column-gap" => {
                let v = num(value)?;
                quote! { s.gap = #v; }
            }
            "font-size" | "font_size" => {
                let v = num(value)?;
                quote! { s.font_size = #v; }
            }
            "radius" | "corner-radius" | "border-radius" => {
                let v = num(value)?;
                quote! { s.corner_radius = #v; }
            }
            "opacity" => {
                let v: f32 = value
                    .parse()
                    .map_err(|_| err(format!("opacity `{value}` 不是数字")))?;
                quote! { s.opacity = #v; }
            }
            "width" => {
                let v = num(value)?;
                quote! { s.width = Some(#v); }
            }
            "height" => {
                let v = num(value)?;
                quote! { s.height = Some(#v); }
            }
            "direction" | "flex-direction" => match value {
                "row" => quote! { s.direction = ::sv_ui::Direction::Row; },
                "column" => quote! { s.direction = ::sv_ui::Direction::Column; },
                _ => return Err(err(format!("{key} 只能是 row|column,收到 `{value}`"))),
            },
            "cursor" => {
                let c = match value {
                    "pointer" => quote! { ::sv_ui::Cursor::Pointer },
                    "default" => quote! { ::sv_ui::Cursor::Default },
                    "text" => quote! { ::sv_ui::Cursor::Text },
                    "grab" => quote! { ::sv_ui::Cursor::Grab },
                    "not-allowed" => quote! { ::sv_ui::Cursor::NotAllowed },
                    _ => {
                        return Err(err(format!(
                            "cursor 支持 pointer/default/text/grab/not-allowed,收到 `{value}`"
                        )));
                    }
                };
                quote! { s.cursor = Some(#c); }
            }
            "justify-content" => {
                let v = match value {
                    "flex-start" | "start" => quote! { ::sv_ui::JustifyContent::Start },
                    "center" => quote! { ::sv_ui::JustifyContent::Center },
                    "flex-end" | "end" => quote! { ::sv_ui::JustifyContent::End },
                    "space-between" => quote! { ::sv_ui::JustifyContent::SpaceBetween },
                    "space-around" => quote! { ::sv_ui::JustifyContent::SpaceAround },
                    "space-evenly" => quote! { ::sv_ui::JustifyContent::SpaceEvenly },
                    _ => {
                        return Err(err(format!(
                            "justify-content 支持 start/center/end/space-between/space-around/space-evenly,收到 `{value}`"
                        )));
                    }
                };
                quote! { s.justify_content = #v; }
            }
            "align-items" | "align-self" => {
                let v = match value {
                    "flex-start" | "start" => quote! { ::sv_ui::AlignItems::Start },
                    "center" => quote! { ::sv_ui::AlignItems::Center },
                    "flex-end" | "end" => quote! { ::sv_ui::AlignItems::End },
                    "stretch" => quote! { ::sv_ui::AlignItems::Stretch },
                    _ => {
                        return Err(err(format!(
                            "{key} 支持 start/center/end/stretch,收到 `{value}`"
                        )));
                    }
                };
                if key == "align-items" {
                    quote! { s.align_items = #v; }
                } else {
                    quote! { s.align_self = Some(#v); }
                }
            }
            "flex-grow" => {
                let v = num(value)?;
                quote! { s.flex_grow = #v; }
            }
            "flex-shrink" => {
                let v = num(value)?;
                quote! { s.flex_shrink = #v; }
            }
            "flex-wrap" => match value {
                "nowrap" => quote! { s.flex_wrap = ::sv_ui::FlexWrap::NoWrap; },
                "wrap" => quote! { s.flex_wrap = ::sv_ui::FlexWrap::Wrap; },
                _ => return Err(err(format!("flex-wrap 支持 nowrap|wrap,收到 `{value}`"))),
            },
            // box-shadow(A3):`<dx> <dy> <blur> <颜色>`(px 可省;颜色支持
            // 全部既有形态,rgba 内含空格没关系——前三个空白段是长度,余下
            // 整体交颜色解析器)。无 spread/inset(arco 令牌全是这四段形态);
            // `none` 清除
            "box-shadow" => {
                if value == "none" {
                    quote! { s.shadow = None; }
                } else {
                    let mut parts = value.split_whitespace();
                    let mut px = |what: &str| -> Result<f32, String> {
                        let t = parts
                            .next()
                            .ok_or_else(|| format!("box-shadow 缺 {what}(形态:x y blur 颜色)"))?;
                        t.trim_end_matches("px")
                            .parse::<f32>()
                            .map_err(|_| format!("box-shadow 的 {what} `{t}` 不是长度"))
                    };
                    let dx = px("x 偏移").map_err(err)?;
                    let dy = px("y 偏移").map_err(err)?;
                    let blur = px("blur").map_err(err)?;
                    let rest = parts.collect::<Vec<_>>().join(" ");
                    if rest.is_empty() {
                        return Err(err("box-shadow 缺颜色(形态:x y blur 颜色)".into()));
                    }
                    let c = color(&rest).map_err(err)?;
                    quote! {
                        s.shadow = Some(Box::new(::sv_ui::BoxShadow {
                            dx: #dx, dy: #dy, blur: #blur, color: #c,
                        }));
                    }
                }
            }
            "min-width" => {
                let v = num(value)?;
                quote! { s.min_width = Some(#v); }
            }
            "min-height" => {
                let v = num(value)?;
                quote! { s.min_height = Some(#v); }
            }
            "max-width" => {
                let v = num(value)?;
                quote! { s.max_width = Some(#v); }
            }
            "max-height" => {
                let v = num(value)?;
                quote! { s.max_height = Some(#v); }
            }
            "white-space" => match value {
                "normal" => quote! { s.text_wrap = ::sv_ui::TextWrap::Wrap; },
                "nowrap" => quote! { s.text_wrap = ::sv_ui::TextWrap::NoWrap; },
                _ => {
                    return Err(err(format!(
                        "white-space 支持 normal|nowrap,收到 `{value}`"
                    )));
                }
            },
            "text-align" => match value {
                "left" => quote! { s.text_align = ::sv_ui::TextAlign::Left; },
                "center" => quote! { s.text_align = ::sv_ui::TextAlign::Center; },
                "right" => quote! { s.text_align = ::sv_ui::TextAlign::Right; },
                _ => {
                    return Err(err(format!(
                        "text-align 支持 left|center|right(justify 永不做,见 CSS-SUPPORT),收到 `{value}`"
                    )));
                }
            },
            // overflow 简写写两轴;overflow-x/-y 各写一轴(CSS 同款)
            "overflow" | "overflow-x" | "overflow-y" => {
                let variant = match value {
                    "visible" => quote! { ::sv_ui::Overflow::Visible },
                    "hidden" => quote! { ::sv_ui::Overflow::Hidden },
                    "scroll" | "auto" => quote! { ::sv_ui::Overflow::Scroll },
                    _ => {
                        return Err(CompileError::at_offset(
                            source,
                            offset,
                            format!("{key} 支持 visible/hidden/scroll/auto,收到 `{value}`"),
                        ));
                    }
                };
                match key {
                    "overflow-x" => quote! { s.overflow_x = #variant; },
                    "overflow-y" => quote! { s.overflow = #variant; },
                    _ => quote! { s.overflow = #variant; s.overflow_x = #variant; },
                }
            }
            "bg" | "background" | "background-color" => {
                let c = color(value).map_err(err)?;
                quote! { s.bg = Some(#c); }
            }
            "fg" | "color" => {
                if value == "currentColor" || value == "inherit" {
                    // 继承语义:清除自身值,渲染时沿父链解析
                    quote! { s.fg = None; }
                } else {
                    let c = color(value).map_err(err)?;
                    quote! { s.fg = Some(#c); }
                }
            }
            _ => {
                return Err(err(format!(
                    "未知样式键 `{key}`(支持盒模型 padding/margin/border(-radius)、gap、font-size、\
                     opacity、width/height/min-max、flex 系(direction/grow/shrink/wrap/justify-content/\
                     align-items/align-self)、background(-color)、color、cursor、\
                     overflow(-x/-y)、\
                     white-space、text-align;其余见 CSS-SUPPORT 矩阵)"
                )));
            }
        };
        setters.extend(stmt);
    }
    Ok(setters)
}

/// CSS 1–4 值简写展开(上 右 下 左)
fn expand_shorthand(vs: &[f32]) -> Option<(f32, f32, f32, f32)> {
    match vs {
        [a] => Some((*a, *a, *a, *a)),
        [v, h] => Some((*v, *h, *v, *h)),
        [t, h, b] => Some((*t, *h, *b, *h)),
        [t, r, b, l] => Some((*t, *r, *b, *l)),
        _ => None,
    }
}

/// 长度值:px / rem(×16 编译期折叠)/ 裸数;其它单位给引导
fn parse_length(key: &str, v: &str) -> Result<f32, String> {
    let v = v.trim();
    if let Some(n) = v.strip_suffix("rem") {
        return n
            .trim()
            .parse::<f32>()
            .map(|x| x * REM)
            .map_err(|_| format!("`{v}` 不是数字"));
    }
    if let Some(n) = v.strip_suffix("px") {
        return n
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("`{v}` 不是数字"));
    }
    for bad in ["em", "%", "vw", "vh", "vmin", "vmax", "pt", "ch"] {
        if v.ends_with(bad) && v[..v.len() - bad.len()].trim().parse::<f32>().is_ok() {
            let why = match bad {
                "em" => "需要动态字号基准(随继承管线 P2)",
                "%" | "vw" | "vh" => "需要布局系统(taffy,C2)",
                _ => "长尾单位,见 CSS-SUPPORT 矩阵",
            };
            return Err(format!(
                "单位 `{bad}` 暂不支持——{why};请用 px/rem/裸数(`{key}: 8px`)"
            ));
        }
    }
    v.parse::<f32>()
        .map_err(|_| format!("样式 `{key}` 的值 `{v}` 不是长度"))
}

// ---------------------------------------------------------------------------
// 颜色
// ---------------------------------------------------------------------------

fn named_color(name: &str) -> Option<(u8, u8, u8, u8)> {
    Some(match name {
        "white" => (255, 255, 255, 255),
        "black" => (0, 0, 0, 255),
        "red" => (255, 0, 0, 255),
        "green" => (0, 128, 0, 255),
        "blue" => (0, 0, 255, 255),
        "gray" | "grey" => (128, 128, 128, 255),
        "orange" => (255, 165, 0, 255),
        "transparent" => (0, 0, 0, 0),
        "yellow" => (255, 255, 0, 255),
        "lime" => (0, 255, 0, 255),
        "aqua" | "cyan" => (0, 255, 255, 255),
        "fuchsia" | "magenta" => (255, 0, 255, 255),
        "silver" => (192, 192, 192, 255),
        "maroon" => (128, 0, 0, 255),
        "olive" => (128, 128, 0, 255),
        "teal" => (0, 128, 128, 255),
        "navy" => (0, 0, 128, 255),
        "purple" => (128, 0, 128, 255),
        "rebeccapurple" => (102, 51, 153, 255),
        "pink" => (255, 192, 203, 255),
        "hotpink" => (255, 105, 180, 255),
        "crimson" => (220, 20, 60, 255),
        "coral" => (255, 127, 80, 255),
        "tomato" => (255, 99, 71, 255),
        "orangered" => (255, 69, 0, 255),
        "gold" => (255, 215, 0, 255),
        "khaki" => (240, 230, 140, 255),
        "indigo" => (75, 0, 130, 255),
        "violet" => (238, 130, 238, 255),
        "plum" => (221, 160, 221, 255),
        "orchid" => (218, 112, 214, 255),
        "salmon" => (250, 128, 114, 255),
        "brown" => (165, 42, 42, 255),
        "chocolate" => (210, 105, 30, 255),
        "tan" => (210, 180, 140, 255),
        "beige" => (245, 245, 220, 255),
        "ivory" => (255, 255, 240, 255),
        "snow" => (255, 250, 250, 255),
        "whitesmoke" => (245, 245, 245, 255),
        "gainsboro" => (220, 220, 220, 255),
        "lightgray" | "lightgrey" => (211, 211, 211, 255),
        "darkgray" | "darkgrey" => (169, 169, 169, 255),
        "dimgray" | "dimgrey" => (105, 105, 105, 255),
        "slategray" | "slategrey" => (112, 128, 144, 255),
        "skyblue" => (135, 206, 235, 255),
        "lightblue" => (173, 216, 230, 255),
        "steelblue" => (70, 130, 180, 255),
        "royalblue" => (65, 105, 225, 255),
        "dodgerblue" => (30, 144, 255, 255),
        "slateblue" => (106, 90, 205, 255),
        "midnightblue" => (25, 25, 112, 255),
        "turquoise" => (64, 224, 208, 255),
        "aquamarine" => (127, 255, 212, 255),
        "seagreen" => (46, 139, 87, 255),
        "forestgreen" => (34, 139, 34, 255),
        "darkgreen" => (0, 100, 0, 255),
        "springgreen" => (0, 255, 127, 255),
        "lightgreen" => (144, 238, 144, 255),
        "yellowgreen" => (154, 205, 50, 255),
        "goldenrod" => (218, 165, 32, 255),
        "darkorange" => (255, 140, 0, 255),
        "wheat" => (245, 222, 179, 255),
        "lavender" => (230, 230, 250, 255),
        "thistle" => (216, 191, 216, 255),
        _ => return None,
    })
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0) / 360.0;
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    if s == 0.0 {
        let v = (l * 255.0).round() as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round() as u8
    };
    (f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}

/// 函数式颜色参数:支持逗号语法与现代空格 + `/ alpha` 语法
fn color_args(inner: &str) -> (Vec<String>, Option<String>) {
    let (main, alpha) = match inner.split_once('/') {
        Some((m, a)) => (m, Some(a.trim().to_string())),
        None => (inner, None),
    };
    let parts: Vec<String> = if main.contains(',') {
        main.split(',').map(|s| s.trim().to_string()).collect()
    } else {
        main.split_whitespace().map(|s| s.to_string()).collect()
    };
    if alpha.is_none() && parts.len() == 4 {
        let mut p = parts;
        let a = p.pop();
        return (p, a);
    }
    (parts, alpha)
}

fn parse_alpha(a: Option<String>) -> Result<u8, String> {
    match a {
        None => Ok(255),
        Some(s) => {
            let s = s.trim();
            let f = if let Some(pct) = s.strip_suffix('%') {
                pct.trim()
                    .parse::<f32>()
                    .map_err(|_| format!("alpha `{s}` 不是数字"))?
                    / 100.0
            } else {
                s.parse::<f32>()
                    .map_err(|_| format!("alpha `{s}` 不是数字"))?
            };
            Ok((f.clamp(0.0, 1.0) * 255.0).round() as u8)
        }
    }
}

fn color(value: &str) -> Result<TokenStream, String> {
    let value = value.trim();
    if let Some((r, g, b, a)) = named_color(&value.to_ascii_lowercase()) {
        return Ok(quote! { ::sv_ui::Color::rgba(#r, #g, #b, #a) });
    }
    // rgb()/rgba()
    if let Some(inner) = value
        .strip_prefix("rgba(")
        .or_else(|| value.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let (parts, alpha) = color_args(inner);
        if parts.len() != 3 {
            return Err(format!(
                "颜色 `{value}` 应为 rgb(r g b [/ a]) 或 rgb(r, g, b[, a])"
            ));
        }
        let ch = |s: &str| {
            s.trim()
                .parse::<u8>()
                .map_err(|_| format!("颜色分量 `{s}` 不是 0-255"))
        };
        let (r, g, b) = (ch(&parts[0])?, ch(&parts[1])?, ch(&parts[2])?);
        let a = parse_alpha(alpha)?;
        return Ok(quote! { ::sv_ui::Color::rgba(#r, #g, #b, #a) });
    }
    // hsl()/hsla()
    if let Some(inner) = value
        .strip_prefix("hsla(")
        .or_else(|| value.strip_prefix("hsl("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let (parts, alpha) = color_args(inner);
        if parts.len() != 3 {
            return Err(format!("颜色 `{value}` 应为 hsl(h s% l% [/ a])"));
        }
        let h = parts[0]
            .trim_end_matches("deg")
            .parse::<f32>()
            .map_err(|_| format!("色相 `{}` 不是角度", parts[0]))?;
        let pct = |s: &str| {
            s.trim()
                .strip_suffix('%')
                .ok_or_else(|| format!("`{s}` 应为百分比"))?
                .parse::<f32>()
                .map(|v| v / 100.0)
                .map_err(|_| format!("`{s}` 不是数字"))
        };
        let (r, g, b) = hsl_to_rgb(h, pct(&parts[1])?, pct(&parts[2])?);
        let a = parse_alpha(alpha)?;
        return Ok(quote! { ::sv_ui::Color::rgba(#r, #g, #b, #a) });
    }
    // hwb()
    if let Some(inner) = value.strip_prefix("hwb(").and_then(|s| s.strip_suffix(')')) {
        let (parts, alpha) = color_args(inner);
        if parts.len() != 3 {
            return Err(format!("颜色 `{value}` 应为 hwb(h w% b%)"));
        }
        let h = parts[0]
            .trim_end_matches("deg")
            .parse::<f32>()
            .map_err(|_| format!("色相 `{}` 不是角度", parts[0]))?;
        let pct = |s: &str| {
            s.trim()
                .strip_suffix('%')
                .ok_or_else(|| format!("`{s}` 应为百分比"))?
                .parse::<f32>()
                .map(|v| (v / 100.0).clamp(0.0, 1.0))
                .map_err(|_| format!("`{s}` 不是数字"))
        };
        let (w, bl) = (pct(&parts[1])?, pct(&parts[2])?);
        let (r0, g0, b0) = hsl_to_rgb(h, 1.0, 0.5);
        let mix = |c: u8| ((c as f32 / 255.0) * (1.0 - w - bl) + w).clamp(0.0, 1.0);
        let (r, g, b) = (
            (mix(r0) * 255.0).round() as u8,
            (mix(g0) * 255.0).round() as u8,
            (mix(b0) * 255.0).round() as u8,
        );
        let a = parse_alpha(alpha)?;
        return Ok(quote! { ::sv_ui::Color::rgba(#r, #g, #b, #a) });
    }
    // 十六进制:3/4/6/8 位
    let hex = value
        .strip_prefix('#')
        .ok_or_else(|| format!("颜色 `{value}` 应为 #hex、rgb()/hsl()/hwb() 或颜色名"))?;
    let expand =
        |s: &str| u8::from_str_radix(s, 16).map_err(|_| format!("颜色 `{value}` 不是合法十六进制"));
    let (r, g, b, a) = match hex.len() {
        3 | 4 => {
            let d = |i: usize| expand(&hex[i..i + 1]).map(|v| v * 17);
            (
                d(0)?,
                d(1)?,
                d(2)?,
                if hex.len() == 4 { d(3)? } else { 255 },
            )
        }
        6 | 8 => (
            expand(&hex[0..2])?,
            expand(&hex[2..4])?,
            expand(&hex[4..6])?,
            if hex.len() == 8 {
                expand(&hex[6..8])?
            } else {
                255
            },
        ),
        _ => return Err(format!("颜色 `{value}` 应为 3/4/6/8 位十六进制")),
    };
    Ok(quote! { ::sv_ui::Color::rgba(#r, #g, #b, #a) })
}
