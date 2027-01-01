use super::{ChatView, timeline::Message, tools};
use crate::{chat::Kind, theme::*};
use gpui::{prelude::*, *};
use gpui_kit::component::{
    ActiveTheme,
    clipboard::Clipboard,
    text::{TextView, TextViewState, TextViewStyle},
};

/// Code stays aligned whatever font the interface uses.
const MONO: &str = "JetBrains Mono";

fn glyph(path: &'static str, color: u32, size: f32) -> Svg {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

fn chevron(expanded: bool) -> Svg {
    glyph(
        if expanded {
            "icons/chevron-down.svg"
        } else {
            "icons/chevron-right.svg"
        },
        palette().muted,
        12.,
    )
}

fn disclosure(
    row: Stateful<Div>,
    id: usize,
    expanded: bool,
    cx: &mut Context<ChatView>,
) -> Stateful<Div> {
    row.role(Role::Button)
        .aria_expanded(expanded)
        .tab_index(0)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(palette().raised)).text_color(rgb(palette().text)))
        .focus_visible(|s| s.bg(rgb(palette().focus)).text_color(rgb(palette().text)))
        .on_click(cx.listener(move |view, _, _, cx| {
            view.timeline.toggle(id);
            cx.notify();
        }))
}

/// Markdown the agent wrote: selectable, with code to copy and links that open.
fn markdown(
    view: &Entity<TextViewState>,
    id: usize,
    part: usize,
    (from_above, goes_below): (bool, bool),
    chat: WeakEntity<ChatView>,
) -> TextView {
    let p = palette();
    let links = chat.clone();
    let code_fill = rgb(blend(p.panel, p.raised, 55));
    let mut code = StyleRefinement::default()
        .bg(code_fill)
        .border_0()
        .rounded(px(10.))
        .font_family(MONO)
        .text_size(px(13.));
    // Code longer than a row meets its next piece without a seam.
    if from_above {
        code = code.rounded_t(px(0.)).pt(px(0.));
    }
    if goes_below {
        code = code.rounded_b(px(0.)).pb(px(0.));
    }
    TextView::new(view)
        .selectable(true)
        .style(
            TextViewStyle::default()
                .heading_font_size(|level, _| px(match level { 1 => 20., 2 => 18., 3 => 16., _ => 15. }))
                .code_block(code)
                .table({
                    let mut table = StyleRefinement::default().bg(rgb(p.panel));
                    table.overflow.x = Some(Overflow::Scroll);
                    table
                })
                .table_head(StyleRefinement::default().bg(code_fill).text_color(rgb(p.muted))),
        )
        .inline_code_style(
            StyleRefinement::default()
                .font_family(MONO)
                .text_size(px(13.))
                .bg(code_fill)
                .rounded(px(5.))
                .px(px(4.)),
        )
        .code_block_actions(move |block, _, _| {
            let code = block.code();
            let chat = chat.clone();
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .when_some(block.lang().filter(|lang| !lang.is_empty()), |d, lang| {
                    d.child(div().text_size(px(13.)).text_color(rgb(palette().muted)).child(lang))
                })
                .child(
                    Clipboard::new("copy-code")
                        .tooltip("Copiar código")
                        .accessibility_label("Copiar código")
                        // A long block spans several rows; copy all of it from any of them.
                        .value_fn(move |_, cx| {
                            chat.read_with(cx, |v, _| v.timeline.whole_fence(id, part, &code))
                                .ok()
                                .flatten()
                                .map_or_else(|| code.clone(), Into::into)
                        }),
                )
        })
        .on_link_click(move |url, _, _, cx| {
            let _ = links.update(cx, |v, cx| v.open_link(url, cx));
        })
}

/// Selectable text shown exactly as written.
fn literal(view: &Entity<TextViewState>, font: SharedString, size: f32, color: u32) -> TextView {
    TextView::new(view).selectable(true).style(
        TextViewStyle::default().code_block(
            StyleRefinement::default()
                .bg(transparent_black())
                .border_0()
                .rounded(px(0.))
                .p_0()
                .font_family(font)
                .text_color(rgb(color))
                .text_size(px(size))
                .line_height(px(size + 8.)),
        ),
    )
}

fn work_summary(message: &mut Message, id: usize, cx: &mut Context<ChatView>) -> Div {
    let label = message.part(0);
    let row = div()
        .id(("chat-work", id))
        .role(Role::Group)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(5.))
        .py(px(4.))
        .rounded(px(5.))
        .text_color(rgb(palette().muted))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .when(message.has_activity, |d| {
            disclosure(d, id, message.expanded, cx).child(chevron(message.expanded))
        })
        .child(label);
    div().pt(px(12.)).flex().child(row)
}

fn activity(
    message: &mut Message,
    id: usize,
    part: usize,
    view: Option<Entity<TextViewState>>,
    in_progress: bool,
    cx: &mut Context<ChatView>,
) -> Div {
    let tool = message.kind == Kind::Tool;
    let expanded = message.expanded;
    let mut column = div().min_w_0().flex().flex_col();
    if part == 0 {
        let (title, status, icon) = if tool {
            let text = message.part(0);
            let header = tools::header(text.lines().next().unwrap_or_default());
            (header.title, header.status.filter(|s| in_progress || !s.open), header.icon)
        } else {
            (message.preview().into(), None, "icons/brain.svg")
        };
        let label = if tool { "Ferramenta" } else { "Raciocínio" };
        let description = status.as_ref().map_or_else(
            || title.clone(),
            |status| format!("{title}, {}", status.label).into(),
        );
        let row = div()
            .id(("chat-fold", id))
            .aria_label(format!(
                "{} {label}: {description}",
                if expanded { "Recolher" } else { "Expandir" }
            ))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(6.))
            .py(px(4.))
            .rounded(px(6.))
            .text_color(rgb(palette().muted));
        let primary = if (!tool && expanded) || title.is_empty() {
            label.into()
        } else {
            title
        };
        column = column.child(
            disclosure(row, id, expanded, cx)
                .child(glyph(icon, palette().muted, 14.))
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .truncate()
                        .child(primary),
                )
                .when(!tool && message.is_live(), |d| {
                    d.child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .text_color(rgb(palette().accent))
                            .child("Ao vivo"),
                    )
                })
                // Success is the norm: only work in progress and failures need words.
                .when_some(status.filter(|s| !s.done), |d, status| {
                    d.child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .text_color(rgb(status.color))
                            .child(status.label),
                    )
                })
                .child(chevron(expanded)),
        );
    }
    let Some(view) = view else { return column };
    let body = div()
        .min_w_0()
        .ml(px(12.))
        .pl(px(15.))
        .border_l_1()
        .border_color(rgb(palette().line))
        .text_color(rgb(palette().muted))
        .text_size(px(13.))
        .line_height(px(20.))
        .when(message.gap_after(part), |d| d.pb(px(12.)));
    column.child(if tool {
        body.child(literal(&view, MONO.into(), 13., palette().muted))
    } else {
        body.child(markdown(&view, id, part, message.code_continues(part), cx.weak_entity()))
    })
}

fn patch(message: &mut Message, id: usize, part: usize, cx: &mut Context<ChatView>) -> Div {
    let last = message.last_part(part) || !message.expanded;
    let fill = rgb(blend(palette().panel, palette().raised, 55));
    let mut panel = div()
        .min_w_0()
        .overflow_hidden()
        .bg(fill)
        .when(part == 0, |d| d.mt(px(4.)).rounded_t(px(10.)))
        .when(last, |d| d.mb(px(4.)).pb(px(6.)).rounded_b(px(10.)));
    if part == 0 {
        let path = message
            .code_path
            .clone()
            .unwrap_or_else(|| "Alteração de código".into());
        let expanded = message.expanded;
        let row = div()
            .id(("chat-code", id))
            .aria_label(format!(
                "{} alteração: {path}",
                if expanded { "Recolher" } else { "Expandir" }
            ))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .py(px(6.))
            .text_size(px(13.))
            .text_color(rgb(palette().text));
        panel = panel.child(
            disclosure(row, id, expanded, cx)
                .child(glyph("icons/file-text.svg", palette().muted, 13.))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(path),
                )
                .when(message.is_live(), |d| {
                    d.child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .text_color(rgb(palette().accent))
                            .child("Ao vivo"),
                    )
                })
                .child(chevron(expanded)),
        );
    }
    let compact = !message.expanded;
    let continuation = message.code_continuation(part);
    let block = message.part(part);
    // A fast tool can start and finish in the same paint. Leave a few real
    // lines visible, not just a filename. Inspect only this bounded block.
    let start = if compact {
        block
            .lines()
            .position(|s| {
                (s.starts_with('+') || s.starts_with('-'))
                    && !s.starts_with("--- ")
                    && !s.starts_with("+++ ")
            })
            .unwrap_or(0)
    } else {
        0
    };
    let lines = block
        .lines()
        .enumerate()
        .skip(start)
        .take(if compact { 3 } else { usize::MAX })
        .map(|(i, line)| {
            let carried = if i == 0 { continuation } else { None };
            let sign = carried.or_else(|| line.chars().next());
            let (marker, color) = match sign {
                Some('+') => ("+", palette().git_added),
                Some('-') => ("−", palette().git_deleted),
                _ => ("", palette().muted),
            };
            let code = if carried.is_none() && matches!(sign, Some('+' | '-' | ' ')) {
                &line[1..]
            } else {
                line
            };
            div()
                .flex()
                .items_start()
                .min_w_0()
                .when(!marker.is_empty(), |d| d.bg(rgba((color << 8) | 14)))
                .child(
                    div()
                        .w(px(25.))
                        .flex_none()
                        .text_center()
                        .text_color(rgb(color))
                        .child(if carried.is_none() { marker } else { "" }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pr(px(6.))
                        .when(compact, |d| d.truncate())
                        .text_color(rgb(if line.starts_with("@@") && carried.is_none() {
                            palette().accent
                        } else {
                            palette().text
                        }))
                        .child(SharedString::from(code)),
                )
        });
    panel.child(
        div()
            .font_family(MONO)
            .text_size(px(13.))
            .line_height(px(20.))
            .children(lines),
    )
}

fn copy_surface(
    surface: Div,
    label: &'static str,
    area: &'static str,
    id: usize,
    row: usize,
    top: f32,
    cx: &mut Context<ChatView>,
) -> Stateful<Div> {
    const GROUP: &str = "chat-copy-surface";
    let chat = cx.weak_entity();
    surface
        .id(("chat-copy-area", row))
        .role(Role::Group)
        .aria_label(area)
        .relative()
        .group(GROUP)
        .pr(px(32.))
        .child(
            div()
                .absolute()
                .right(px(4.))
                .top(px(top))
                .invisible()
                .group_hover(GROUP, |s| s.visible())
                .child(
                    Clipboard::new(("chat-copy", row))
                        .accessibility_label(label)
                        .tooltip(label)
                        .value_fn(move |_, cx| {
                            chat.read_with(cx, |v, _| v.timeline.copy_message(id))
                                .ok()
                                .flatten()
                                .unwrap_or_default()
                                .into()
                        }),
                ),
        )
}

impl ChatView {
    pub(super) fn row(&mut self, row: usize, cx: &mut Context<Self>) -> AnyElement {
        let (id, part, message) = self.timeline.row(row);
        let drawn_as_text = match message.kind {
            Kind::Thought | Kind::Tool => message.expanded,
            Kind::User | Kind::Assistant | Kind::Info | Kind::Error => true,
            Kind::Work | Kind::Code | Kind::Usage => false,
        };
        let view = drawn_as_text.then(|| self.timeline.view(id, part, cx));
        let in_progress = self.timeline.in_progress(id);
        let font = cx.theme().font_family.clone();
        let (_, _, message) = self.timeline.row(row);
        let first = part == 0;
        let last = message.last_part(part);
        let col = div().min_w_0().w_full().max_w(px(super::COLUMN));
        let content = match message.kind {
            Kind::User => {
                // Short prompts size to their words. Multi-part bubbles keep one trailing edge
                // and one width, even if a subsequent virtual fragment contains just one word.
                let bubble =
                    div()
                        .min_w_0()
                        .max_w(relative(0.82))
                        .when(!first || !last, |d| d.w(relative(0.82)))
                        .px(px(14.))
                        .bg(rgb(palette().raised))
                        .when(first, |d| d.pt(px(9.)).rounded_t(px(16.)))
                        .when(last, |d| d.pb(px(9.)).rounded_b(px(16.)))
                        .when(first && !message.images.is_empty(), |bubble| {
                            bubble.flex().flex_col().min_w(px(110.)).child(
                                crate::chat_image::strip(
                                    message.images.iter().map(|(id, image)| (*id, image)),
                                    None,
                                ),
                            )
                        })
                        .children(view.map(|view| literal(&view, font, 14., palette().text)));
                col.flex()
                    .items_center()
                    .justify_end()
                    .when(first, |d| d.pt(px(24.)))
                    .child(copy_surface(
                        bubble,
                        "Copiar prompt",
                        "Sua mensagem",
                        id,
                        row,
                        4.,
                        cx,
                    ))
                    .into_any_element()
            }
            Kind::Assistant => {
                let answer = col
                    .text_size(px(14.))
                    .line_height(px(23.))
                    .when(first, |d| d.pt(px(12.)))
                    .when(message.gap_after(part), |d| d.pb(px(12.)))
                    .children(view.map(|view| {
                        markdown(&view, id, part, message.code_continues(part), cx.weak_entity())
                    }));
                if message.can_copy() {
                    copy_surface(
                        answer,
                        "Copiar resposta final",
                        "Resposta final",
                        id,
                        row,
                        if first { 10. } else { 0. },
                        cx,
                    )
                    .into_any_element()
                } else {
                    answer
                        .id(("chat-reply", row))
                        .role(Role::Group)
                        .aria_label("Mensagem do agente")
                        .into_any_element()
                }
            }
            Kind::Work => col.child(work_summary(message, id, cx)).into_any_element(),
            Kind::Code => col.child(patch(message, id, part, cx)).into_any_element(),
            Kind::Thought | Kind::Tool => col
                .child(activity(message, id, part, view, in_progress, cx))
                .into_any_element(),
            Kind::Usage => col
                .id(("chat-usage", row))
                .role(Role::Group)
                .aria_label("Uso de tokens")
                .pt(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_color(rgb(palette().muted))
                .text_size(px(13.))
                .line_height(px(18.))
                .child(glyph("icons/activity.svg", palette().muted, 12.))
                .child(div().min_w_0().child(message.part(part)))
                .into_any_element(),
            Kind::Info | Kind::Error => {
                let error = message.kind == Kind::Error;
                let text = message.part(part);
                col.id(("chat-notice", row))
                    .role(Role::Group)
                    .aria_label(text.clone())
                    .flex()
                    .items_start()
                    .gap(px(7.))
                    .when(first, |d| {
                        let icon = if error {
                            "icons/triangle-alert.svg"
                        } else {
                            "icons/info.svg"
                        };
                        d.pt(px(11.)).child(div().pt(px(3.)).child(glyph(
                            icon,
                            if error { palette().git_deleted } else { palette().muted },
                            13.,
                        )))
                    })
                    .when(!first, |d| d.pl(px(20.)))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .children(view.map(|view| {
                                literal(&view, font, 13., if error { palette().git_deleted } else { palette().muted })
                            })),
                    )
                    .into_any_element()
            }
        };
        div()
            .id(("chat-row", row))
            .w_full()
            .px(px(16.))
            .flex()
            .justify_center()
            .child(content)
            .into_any_element()
    }
}
