use crate::{
    InspectorMode, Phoenix, TOOLS,
    attention::Source,
    explorer::Explorer,
    panes::DividerGhost,
    review::Review,
    tabs::{Closing, Content, Tab},
    theme::*,
    workspace::{Entry, cached_region, folder_name, menu_entry, wash},
};
use gpui::{prelude::*, *};
use gpui_kit::component::{
    Icon, Sizable,
    button::{Button, ButtonVariants},
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

/// Official marks, in TOOLS order.
const TOOL_SVGS: [&str; TOOLS.len()] = [
    include_str!("../assets/icons/powershell.svg"),
    include_str!("../assets/icons/codex.svg"),
    include_str!("../assets/icons/claude.svg"),
    include_str!("../assets/icons/omp.svg"),
    include_str!("../assets/icons/opencode.svg"),
];
/// A provider mark that is not a chat tool.
const DEEPSEEK_SVG: &str = include_str!("../assets/icons/deepseek.svg");

const INSPECTOR_DIVIDER: f32 = 8.;
const INSPECTOR_CARD_BASIS: f32 = 240.;
const ACTIVITY_BUTTON: f32 = 34.;
const TAB_GAP: f32 = 2.;
/// Room for the button that lists the tabs the strip has no room for, with its count.
const TAB_OVERFLOW: f32 = 50.;

struct InspectorDividerDrag;

/// Which tabs fit in `space`, in the order they show. The rest go to the overflow menu,
/// except the active one, which takes the last place.
fn fitting_tabs(widths: &[Pixels], active: Option<usize>, space: Pixels) -> Vec<usize> {
    let gap = px(TAB_GAP);
    let prefix = |space: Pixels| {
        let mut end = px(0.);
        widths.iter().take_while(|&&width| {
            end += width + gap;
            end - gap <= space
        }).count()
    };
    if prefix(space) == widths.len() {
        return (0..widths.len()).collect();
    }
    let space = space - px(TAB_OVERFLOW) - gap;
    let count = prefix(space);
    match active.filter(|&active| active >= count) {
        Some(active) => (0..prefix(space - widths[active] - gap)).chain([active]).collect(),
        None => (0..count).collect(),
    }
}

fn inspector_split_share(height: Pixels, pointer_y: Pixels) -> Option<f32> {
    // Keep both cards usable; distribute only the space beyond their common basis.
    let extra = height - px(INSPECTOR_DIVIDER + 2. * INSPECTOR_CARD_BASIS);
    let leading = pointer_y - px(INSPECTOR_DIVIDER / 2. + INSPECTOR_CARD_BASIS);
    (extra > px(0.)).then(|| (leading / extra).clamp(0., 1.))
}

thread_local! {
    static TOOL_LOGOS: RefCell<HashMap<(&'static str, u32, Option<u32>), Arc<Image>>> = RefCell::default();
}

/// GPUI rasterizes an SVG image at its intrinsic size and samples it without mipmaps, so each
/// mark is rasterized at exactly the device pixels it covers instead of being scaled down.
fn logo_svg(source: &'static str, dimension: f32, scale: f32, ink: Option<(&str, u32)>) -> Img {
    let device = (dimension * scale).round() as u32;
    let image = TOOL_LOGOS.with_borrow_mut(|cache| {
        cache
            .entry((source, device, ink.map(|(_, color)| color)))
            .or_insert_with(|| {
                let svg = source.replacen(
                    "<svg ",
                    &format!("<svg width=\"{device}\" height=\"{device}\" "),
                    1,
                );
                let svg = match ink {
                    Some((source, color)) => svg.replace(source, &format!("#{color:06x}")),
                    None => svg,
                };
                Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
            })
            .clone()
    });
    img(image)
        .size(px(dimension))
        .flex_none()
        .object_fit(ObjectFit::Contain)
}

fn tool_logo(index: usize, dimension: f32, scale: f32, ink: Option<(&str, u32)>) -> Img {
    logo_svg(TOOL_SVGS[index], dimension, scale, ink)
}

pub(crate) fn deepseek_logo(dimension: f32, scale: f32) -> Img {
    logo_svg(DEEPSEEK_SVG, dimension, scale, None)
}

pub(crate) fn agent_logo(tool: &str, dimension: f32, scale: f32) -> Img {
    let index = TOOLS.iter().position(|&(name, _)| name == tool).expect("known session tool");
    // The supplied monochrome marks are white; on light surfaces they need dark ink.
    let p = palette();
    let ink = match (p.light, tool) {
        (true, "Codex") => Some(("#ffffff", p.text)),
        (true, "OpenCode") => Some(("#EEEEEE", p.text)),
        _ => None,
    };
    tool_logo(index, dimension, scale, ink)
}

fn icon(path: &'static str, color: u32, dimension: f32) -> Svg {
    svg()
        .path(path)
        .size(px(dimension))
        .flex_none()
        .text_color(rgb(color))
}

const ATTENTION_ICON: &str = "icons/bell.svg";

fn attention_pill() -> Div {
    let p = palette();
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(18.))
        .px(px(5.))
        .rounded(px(5.))
        .border_1()
        .border_color(rgb(p.warning_border))
        .bg(rgb(p.warning_fill))
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(p.warning))
        .child(icon(ATTENTION_ICON, p.warning, 11.))
}

pub(crate) fn attention_badge(label: impl Into<SharedString>) -> Div {
    attention_pill().child(label.into())
}

pub(crate) fn attention_summary(count: usize) -> SharedString {
    match count {
        0 => "Nenhuma sessão solicita atenção.".into(),
        1 => "1 sessão solicita atenção".into(),
        n => format!("{n} sessões solicitam atenção").into(),
    }
}

fn attention_source(source: Source) -> (&'static str, u64) {
    match source {
        Source::Chat(id) => ("Chat", id),
        Source::Terminal(id) => ("Terminal", id),
    }
}

pub(crate) const HEADER_BUTTON_HEIGHT: f32 = 28.;

/// The frame every header tool button shares: a compact square that lights up on hover.
pub(crate) fn tool_frame(id: &'static str, title: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(title)
        .tab_index(0)
        .size(px(HEADER_BUTTON_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|d| d.bg(wash(palette().text, 0.07)))
        .focus_visible(|d| d.bg(rgb(palette().focus)))
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
}

pub(crate) fn tool_button(
    id: &'static str,
    title: &'static str,
    path: &'static str,
    active: bool,
) -> Stateful<Div> {
    // Active reads by color alone: the accent against the faint idle glyphs.
    tool_frame(id, title)
        .tooltip(move |w, cx| Tooltip::new(title).build(w, cx))
        .child(icon(path, if active { palette().accent } else { palette().faint }, 15.))
}

/// An inspector view in the activity rail. The open view keeps a filled plate under the glyph.
fn activity_button(
    id: &'static str,
    label: &'static str,
    path: &'static str,
    active: bool,
    changes: usize,
) -> Stateful<Div> {
    let p = palette();
    let detail: SharedString = match changes {
        0 => label.into(),
        1 => format!("{label} · 1 alteração").into(),
        n => format!("{label} · {n} alterações").into(),
    };
    let tip = detail.clone();
    tool_frame(id, label)
        .aria_description(detail)
        .aria_selected(active)
        .relative()
        .size(px(ACTIVITY_BUTTON))
        .rounded(px(8.))
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
        .child(icon(path, if active { p.text } else { p.muted }, 18.))
        .when(changes > 0, |button| {
            let count: SharedString = if changes > 99 { "99+".into() } else { changes.to_string().into() };
            button.child(
                div()
                    .absolute()
                    // Past the corner, so the count leaves the glyph readable.
                    .right(px(-3.))
                    .bottom(px(-3.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(16.))
                    .min_w(px(16.))
                    .px(px(4.))
                    .rounded_full()
                    .bg(rgb(p.primary))
                    .text_color(rgb(p.button_text()))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(count),
            )
        })
}

/// Related header buttons, grouped by proximity alone.
pub(crate) fn toolbar() -> Div {
    div().flex_none().flex().items_center().gap(px(2.))
}

/// Keep the unsaved marker visible even when a long name is truncated.
pub(crate) fn document_title(title: SharedString, unsaved: bool) -> Div {
    div().min_w_0().flex().items_center()
        .when(unsaved, |d| d.font_weight(FontWeight::BOLD))
        .child(div().min_w_0().truncate().child(title))
        .when(unsaved, |d| d.child(div().flex_none().child("*")))
}

/// What a tab shows, both in the strip and in the overflow menu.
struct TabFace {
    label: String,
    tip: SharedString,
    unsaved: bool,
    body: Div,
}

fn tab_face(tab: &Tab, scale: f32, cx: &App) -> TabFace {
    let id = tab.id;
    let display_id = tab.as_terminal().map_or(id, |terminal| terminal.primary().id);
    let (title, label, mut tip, glyph, terminal, exited) = match &tab.content {
        Content::Browser(tab) => {
            let title = tab.0.as_ref().map_or_else(|_| "Navegador".into(), |browser| browser.title());
            let label = format!("Navegador: {title}");
            (title, label.clone(), label, icon("icons/globe.svg", palette().accent, 14.).into_any_element(), false, false)
        }
        Content::File { path, title, .. } => (
            title.clone(),
            format!("Arquivo: {title}"),
            path.display().to_string(),
            crate::file_icons::file(path, crate::file_icons::FilePlace::Tab, scale, cx),
            false,
            false,
        ),
        Content::Diff { title, path, .. } => (
            title.clone(),
            format!("Comparação: {title}"),
            path.clone(),
            icon("icons/git-compare.svg", palette().compare, 14.).into_any_element(),
            false,
            false,
        ),
        Content::Chat { tool, view, .. } => (
            SharedString::from(format!("{tool} · Chat")),
            format!("Chat {id}: {tool}"),
            format!("Conversa com {tool} #{id}"),
            agent_logo(tool, 14., scale).into_any_element(),
            true,
            !view.read(cx).running(),
        ),
        Content::Terminal(terminal) => {
            let primary = terminal.primary();
            let tool = &primary.tool;
            let (exited, state) = if terminal.split_count() == 1 {
                let exit = primary.session.exit.lock().unwrap();
                (exit.is_some(), exit.as_deref().unwrap_or("Em execução").to_owned())
            } else if terminal.panes().iter().any(|pane| pane.session.running()) {
                (false, "Em execução".into())
            } else {
                (true, "Todas as sessões encerradas".into())
            };
            (
                SharedString::from(*tool),
                format!("Sessão {display_id}: {tool}"),
                format!("{tool} #{display_id} · {state}"),
                if *tool == crate::run::TAB {
                    icon("icons/play.svg", palette().muted, 14.).into_any_element()
                } else {
                    agent_logo(tool, 14., scale).into_any_element()
                },
                true,
                exited,
            )
        }
    };
    let mut pending = 0;
    for (source, _, reason) in tab.attention(cx) {
        let (kind, id) = attention_source(source);
        let _ = write!(tip, "\n{kind} #{id}: {}", reason.label());
        pending += 1;
    }
    let tip: SharedString = tip.into();
    let unsaved = matches!(&tab.content, Content::File { view, .. } if view.read(cx).dirty());
    let body = div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(glyph)
        .child(document_title(title, unsaved))
        .when(exited, |d| {
            d.child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(palette().faint))
                    .child("encerrada"),
            )
        })
        .when(terminal, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(rgb(palette().faint))
                    .child(format!("#{display_id}")),
            )
        })
        .when(pending == 1, |d| d.child(attention_pill()))
        .when(pending > 1, |d| d.child(attention_badge(pending.to_string())));
    TabFace { label, tip, unsaved, body }
}

/// `(index, count)` places the tab in the strip, for the context menu.
fn workspace_tab(
    tab: &Tab,
    selected: bool,
    (index, count): (usize, usize),
    scale: f32,
    cx: &Context<Phoenix>,
) -> impl IntoElement + use<> {
    let id = tab.id;
    let TabFace { label, tip, unsaved, body } = tab_face(tab, scale, cx);
    let tab_radius = px(6.);
    div()
        .id(("tab", id))
        .h(px(32.))
        .max_w(px(220.))
        .flex_none()
        .flex()
        .items_center()
        .pr(px(4.))
        .rounded(tab_radius)
        .when(selected, |d| d.bg(rgb(palette().selected)))
        .when(!selected, |d| d.hover(|d| d.bg(rgb(palette().raised))))
        .child(
            div()
                .id(("select-tab", id))
                .role(Role::Button)
                .aria_label(label)
                .aria_description(if unsaved { format!("{tip} · Alterações não salvas").into() } else { tip.clone() })
                .aria_selected(selected)
                .tab_index(0)
                .h_full()
                .min_w_0()
                .flex()
                .items_center()
                .pl(px(10.))
                .pr(px(6.))
                .rounded_l(tab_radius)
                .cursor_pointer()
                .text_color(rgb(if selected { palette().text } else { palette().muted }))
                .focus_visible(|d| d.bg(rgb(palette().focus)))
                .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                .on_click(cx.listener(move |v, _, w, cx| v.activate_tab(id, w, cx)))
                .child(body),
        )
        .child(
            div()
                .id(("close-tab", id))
                .role(Role::Button)
                .aria_label(format!("Fechar aba {id}"))
                .tab_index(0)
                .size(px(20.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(palette().line)))
                .focus_visible(|d| d.bg(rgb(palette().focus)))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .tooltip(|w, cx| Tooltip::new("Fechar aba").build(w, cx))
                .on_click(cx.listener(move |v, _, w, cx| v.close_tab(id, w, cx)))
                .child(icon("icons/x.svg", if selected { palette().muted } else { palette().faint }, 12.)),
        )
        .context_menu({
            let this = cx.weak_entity();
            let terminal = matches!(tab.content, Content::Terminal(_));
            move |menu: PopupMenu, _, _| {
                let item = |label: &'static str, glyph: &'static str, which: Closing, enabled: bool| {
                    let this = this.clone();
                    let entry = if enabled { Entry::Normal } else { Entry::Disabled };
                    menu_entry(label, glyph, entry).on_click(move |_, w, cx| {
                        let _ = this.update(cx, |v, cx| v.close_tabs(id, which, w, cx));
                    })
                };
                let split = |label: &'static str, glyph: &'static str, axis: Axis| {
                    let this = this.clone();
                    menu_entry(label, glyph, Entry::Normal).on_click(move |_, w, cx| {
                        let _ = this.update(cx, |v, cx| {
                            v.activate_tab(id, w, cx);
                            v.split_terminal(axis, w, cx);
                        });
                    })
                };
                menu.min_w(px(220.))
                    .when(terminal, |menu| {
                        menu.item(split("Dividir à direita", "icons/columns-2.svg", Axis::Horizontal))
                            .item(split("Dividir abaixo", "icons/rows-2.svg", Axis::Vertical))
                            .separator()
                    })
                    .item(item("Fechar", "icons/x.svg", Closing::This, true))
                    .item(item("Fechar outras", "icons/copy-x.svg", Closing::Others, count > 1))
                    .item(item(
                        "Fechar à direita",
                        "icons/arrow-right-to-line.svg",
                        Closing::Right,
                        index + 1 < count,
                    ))
                    .separator()
                    .item(item("Fechar todas", "icons/square-x.svg", Closing::All, true))
            }
        })
}

/// Lists the tabs the strip has no room for; choosing one brings it into the strip.
fn tab_overflow(hidden: Vec<u64>, pending: bool, open: Entity<bool>, owner: WeakEntity<Phoenix>) -> AnyElement {
    let p = palette();
    let count = hidden.len();
    let label = if count == 1 { "Mais 1 aba".to_owned() } else { format!("Mais {count} abas") };
    let color = if pending { p.warning } else { p.muted };
    Button::new("tab-overflow")
        .ghost()
        .with_size(px(HEADER_BUTTON_HEIGHT))
        .h(px(HEADER_BUTTON_HEIGHT))
        .w(px(TAB_OVERFLOW))
        .rounded(px(4.))
        .accessibility_id("tab-overflow")
        .accessibility_label(if pending { format!("{label}, com pedido de atenção") } else { label.clone() })
        .tooltip(label)
        .cursor_pointer()
        .child(
            div().flex().items_center().gap(px(4.)).text_size(px(13.)).text_color(rgb(color))
                .child(icon("icons/chevron-down.svg", color, 14.))
                .child(count.to_string()),
        )
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
            let mut menu = menu.accessibility_label("Outras abas")
                .min_w(px(220.)).max_w(px(360.)).max_h(px(420.)).scrollable(true);
            let Some(phoenix) = owner.upgrade() else { return menu };
            for tab in phoenix.read(cx).tabs.iter().filter(|tab| hidden.contains(&tab.id)) {
                let id = tab.id;
                let label = tab_face(tab, 1., cx).label;
                let (shown, chosen) = (owner.clone(), owner.clone());
                menu = menu.item(PopupMenuItem::element(move |w, cx| {
                    let row = div().py(px(4.)).min_w_0().text_size(px(13.));
                    let Some(phoenix) = shown.upgrade() else { return row };
                    // It may have closed while the menu was open.
                    let tab = phoenix.read(cx).tabs.iter().find(|tab| tab.id == id);
                    row.children(tab.map(|tab| tab_face(tab, w.scale_factor(), cx).body))
                }).accessibility_label(label).on_click(move |_, w, cx| {
                    let _ = chosen.update(cx, |v, cx| v.activate_tab(id, w, cx));
                }));
            }
            menu
        })
        .on_open_change(move |visible, _, cx| {
            open.update(cx, |open, cx| {
                *open = *visible;
                cx.notify();
            });
        })
        .into_any_element()
}

impl Phoenix {

    fn attention_menu(&self, open: Entity<bool>, cx: &Context<Self>) -> impl IntoElement + use<> {
        let count = self.attention_items(cx).count();
        let summary = attention_summary(count);
        let owner = cx.weak_entity();
        Button::new("attention-menu")
            .ghost()
            .with_size(px(HEADER_BUTTON_HEIGHT))
            .h(px(HEADER_BUTTON_HEIGHT))
            .min_w(px(HEADER_BUTTON_HEIGHT))
            .rounded(px(6.))
            .accessibility_id("attention-menu")
            .accessibility_label(format!("Notificações: {summary}"))
            .tooltip(summary)
            .cursor_pointer()
            .when(count == 0, |button| button.child(icon(ATTENTION_ICON, palette().faint, 15.)))
            .when(count != 0, |button| button.child(attention_badge(count.to_string())))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                let mut menu = menu.accessibility_label("Notificações")
                    .label("Notificações")
                    .min_w(px(330.))
                    .max_w(px(390.))
                    .max_h(px(320.))
                    .scrollable(true);
                let Some(entity) = owner.upgrade() else { return menu };
                let phoenix = entity.read(cx);
                let mut pending = phoenix.attention_items(cx).peekable();
                if pending.peek().is_none() {
                    return menu.label(attention_summary(0));
                }
                menu = menu.separator();
                for (folder, source, tool, reason) in pending {
                    let (kind, id) = attention_source(source);
                    let title: SharedString = format!("{tool} · {kind} #{id}").into();
                    let project = phoenix.prefs.project_name(&phoenix.project_of(folder));
                    let context: SharedString = format!("Projeto: {project}").into();
                    let path: SharedString = folder.display().to_string().into();
                    let reason = reason.label();
                    let accessible = format!("{title}: {reason}. {context}. {path}");
                    let owner = owner.clone();
                    menu = menu.item(PopupMenuItem::element(move |_, _| {
                        div().flex().flex_col().min_w_0().max_w(px(358.)).gap(px(2.)).py(px(5.))
                            .child(div().flex().items_center().gap(px(8.))
                                .child(div().flex_1().min_w_0().truncate()
                                    .text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(title.clone()))
                                .child(attention_badge(reason)))
                            .child(div().truncate().text_size(px(11.)).text_color(rgb(palette().muted))
                                .child(context.clone()))
                            .child(div().id("attention-path").truncate()
                                .text_size(px(11.)).text_color(rgb(palette().faint))
                                .child(path.clone()).tooltip({
                                    let path = path.clone();
                                    move |w, cx| Tooltip::new(path.clone()).build(w, cx)
                                }))
                    }).accessibility_label(accessible).on_click(move |_, w, cx| {
                        let _ = owner.update(cx, |v, cx| v.open_attention(source, w, cx));
                    }));
                }
                menu
            })
            .on_open_change(move |visible, _, cx| {
                open.update(cx, |open, cx| {
                    *open = *visible;
                    cx.notify();
                });
            })
    }

    fn new_tab_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let owner = cx.weak_entity();
        Button::new("new-tab").ghost().small().icon(Icon::empty().path("icons/plus.svg"))
            .accessibility_label("Nova aba").tooltip("Nova aba").cursor_pointer()
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                let mut menu = menu.min_w(px(200.));
                for (i, &(name, _)) in TOOLS.iter().enumerate() {
                    let owner = owner.clone();
                    if i == 1 { menu = menu.separator(); }
                    menu = menu.item(PopupMenuItem::element(move |w, _| {
                        div().flex().items_center().gap_2().py_1()
                            .child(tool_logo(i, 16., w.scale_factor(), None)).child(name)
                    }).accessibility_label(name).on_click(move |_, w, cx| {
                        let _ = owner.update(cx, |v, cx| v.launch(i, w, cx));
                    }));
                }
                let owner = owner.clone();
                menu.separator().item(menu_entry("Navegador", "icons/globe.svg", Entry::Normal)
                    .on_click(move |_, w, cx| { let _ = owner.update(cx, |v, cx| v.open_browser(w, cx)); }))
            })
    }

    /// Whether the session chooser takes the central area: asked for, or for lack of tabs.
    pub(crate) fn showing_launcher(&self) -> bool {
        self.launcher_open || self.tabs.is_empty()
    }

    /// Open the session chooser, or go back from it to the tab it covers.
    pub(crate) fn toggle_launcher(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.launcher_open && self.active != 0 {
            self.activate_tab(self.active, w, cx);
        } else {
            self.launcher_open = true;
            self.settings = None;
            w.focus(&self.workspace_focus, cx);
            cx.notify();
        }
    }

    fn launchpad(&self, scale: f32, cx: &Context<Self>) -> Div {
        let title = if self.prefs.folders.is_empty() {
            "Nova sessão".to_owned()
        } else {
            format!("O que vamos criar em {}?", self.prefs.project_name(&self.project_of(&self.directory)))
        };
        let mut list = div()
            .flex()
            .flex_col()
            .w_full()
            .p(px(6.))
            .gap(px(2.))
            .rounded(px(16.))
            .bg(rgb(palette().raised));
        for (i, (name, bin)) in TOOLS.iter().enumerate() {
            list = list.child(
                div()
                    .id(("launch", i))
                    .role(Role::Button)
                    .aria_label(format!("Abrir {name}"))
                    .tab_index(0)
                    .h(px(44.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(palette().selected)))
                    .focus_visible(|d| d.bg(rgb(palette().focus)))
                    .on_click(cx.listener(move |v, _, w, cx| v.launch(i, w, cx)))
                    .child(agent_logo(name, 18., scale))
                    .child(div().flex_none().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(*name))
                    .child(
                        div().flex_1().min_w_0().truncate().text_size(px(13.))
                            .text_color(rgb(palette().faint)).child(*bin),
                    )
                    .child(
                        div().flex_none().text_size(px(13.)).text_color(rgb(palette().muted))
                            .child(format!("Ctrl+{}", i + 1)),
                    ),
            );
        }
        div()
            .absolute()
            .inset_0()
            .bg(rgb(palette().panel))
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(
                div()
                    .w_full()
                    .max_w(px(560.))
                    .flex()
                    .flex_col()
                    .gap(px(28.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .text_center()
                            .gap(px(8.))
                            .child(crate::art::mark(px(36.), None))
                            .child(
                                div()
                                    .w_full()
                                    .mt(px(8.))
                                    .text_size(px(26.))
                                    .line_height(px(34.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_size(px(14.))
                                    .text_color(rgb(palette().muted))
                                    .child(if self.prefs.agent_chat {
                                        "Os agentes abrem no Chat. O PowerShell abre no terminal."
                                    } else {
                                        "Escolha o terminal ou agente."
                                    }),
                            ),
                    )
                    .child(list),
            )
    }

    /// `room` is the card's width: as it narrows, the limits' values and then the name of
    /// the resources button give way to the folder and the branch.
    fn workspace_status(&self, room: f32, cx: &Context<Self>) -> Stateful<Div> {
        let directory = self.directory.clone();
        let parent = directory.parent().and_then(|p| p.file_name());
        let folder = div().id("footer-path").min_w_0().flex().items_center().gap(px(5.))
            .child(icon("icons/folder.svg", palette().muted, 14.))
            .when_some(parent, |d, parent| d
                .child(div().min_w_0().max_w(px(94.)).truncate().text_color(rgb(palette().muted))
                    .child(parent.to_string_lossy().into_owned()))
                .child(icon("icons/chevron-right.svg", palette().faint, 11.)))
            .child(div().min_w_0().truncate()
                .text_color(rgb(palette().muted)).child(folder_name(&directory)))
            .tooltip(move |w, cx| Tooltip::new(directory.display().to_string()).build(w, cx));
        let repo = self.review.as_ref().and_then(|review| review.read(cx).repo.as_ref());
        div().id("workspace-status").role(Role::Group).aria_label("Status do projeto")
            .flex_none().flex().items_center().h(px(34.)).px(px(9.)).gap(px(10.))
            // GPUI clips to the card's box, not its curve: follow the inside of its 12 px border.
            .rounded_b(px(11.))
            .bg(rgb(palette().panel)).text_size(px(13.))
            .child(div().flex_1().min_w_0().flex().items_center().gap(px(9.)).overflow_hidden()
                .child(folder)
                .when_some(repo, |d, repo| {
                    let branch = SharedString::from(repo.branch.clone());
                    d.child(div().id("footer-branch").min_w_0().max_w(px(208.)).h(px(21.))
                        .flex().items_center().gap(px(5.))
                        .text_color(rgb(palette().muted))
                        .child(icon("icons/git-branch.svg", palette().muted, 13.))
                        .child(div().min_w_0().truncate().child(branch.clone()))
                        .tooltip(move |w, cx| Tooltip::new(branch.clone()).build(w, cx)))
                }))
            .when(self.browser.as_ref().is_some_and(|b| b.showing_copy_toast()), |footer| {
                footer.child(div().id("browser-copy-toast").role(Role::Status).aria_label("Elemento copiado")
                    .flex_none().flex().items_center().gap_1().px_2().rounded(px(5.))
                    .bg(rgb(palette().accent_soft)).text_color(rgb(palette().text))
                    .child(icon("icons/check.svg", palette().accent, 14.)).child("Elemento copiado"))
            })
            .children(self.limits_button(room >= 680., cx))
            .child(div().id("resources").role(Role::Button).aria_label("Gerenciador de recursos")
                .tab_index(0).cursor_pointer().flex_none().flex().items_center()
                .gap(px(6.)).h(px(25.)).px(px(6.)).rounded(px(6.))
                .text_color(rgb(palette().muted))
                .hover(|d| d.bg(rgb(palette().selected))).focus_visible(|d| d.bg(rgb(palette().focus)))
                .on_click(cx.listener(|v, _, w, cx| v.open_resources(w, cx)))
                .child(icon("icons/activity.svg", palette().muted, 14.))
                .when(room >= 440., |d| d.child("Recursos"))
                .child(icon("icons/chevron-up.svg", palette().muted, 11.)))
    }

    /// Subfolders of a checkout share an index. Once Git identifies the checkout,
    /// reattach its existing executor before exposing actions in this project.
    pub(crate) fn adopt_parked_review(&mut self, folder: &std::path::Path, root: &std::path::Path, cx: &mut Context<Self>) {
        if self.directory != folder { return; }
        let previous = self.parked_reviews.iter().find_map(|(path, review)| {
            review.read(cx).repo.as_ref().filter(|repo| repo.root == root).map(|_| path.clone())
        });
        if let Some(previous) = previous && let Some(review) = self.parked_reviews.remove(&previous) {
            review.update(cx, |r, cx| {
                r.folder = folder.to_owned();
                r.set_visible(true, cx);
            });
            self.review = Some(review);
            cx.notify();
        }
    }

    pub(crate) fn release_parked_review(&mut self, folder: &std::path::Path, cx: &App) {
        if self.parked_reviews.get(folder).is_some_and(|r| !r.read(cx).has_pending_writes())
            && let Some(review) = self.parked_reviews.remove(folder)
        {
            let message = &review.read(cx).info;
            if !message.is_empty() {
                self.git_results.insert(folder.to_owned(), message.clone());
            }
        }
    }

    pub(crate) fn render_workspace(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let width = f32::from(w.viewport_size().width);
        let compact = width < 780.;
        // A split terminal needs a usable viewport even if both rails were pinned
        // while the window was wider. Do not overwrite either visibility preference.
        let split_terminal = !self.launcher_open
            && self.current_terminal().is_some_and(|terminal| terminal.split_count() > 1);
        let room_for_rail = !split_terminal || width >= 480.;
        let nav = self.show_nav.unwrap_or(!compact) && room_for_rail;
        if self.context_folder.as_ref() != Some(&self.directory) {
            let previous = self.context_folder.replace(self.directory.clone());
            if let (Some(previous), Some(review)) = (previous, self.review.take()) {
                review.update(cx, |r, cx| r.set_visible(false, cx));
                if review.read(cx).has_pending_writes() {
                    self.parked_reviews.insert(previous, review);
                }
            }
            self.review = self.parked_reviews.remove(&self.directory);
            self.explorer = None;
        }
        let inspect = self.show_inspector.unwrap_or(width >= 1000.) && room_for_rail
            && (!split_terminal || !compact || !nav);
        // Without projects the open folder is only a fallback, such as the user's home, and
        // nothing in it is the user's to browse. A folder in the rail (a project's, or one
        // open outside them with tabs, while projects exist) is.
        let browsable = self.prefs.folders.contains(&self.project_of(&self.directory))
            || (!self.prefs.folders.is_empty() && !self.tabs.is_empty());
        let mode = self.prefs.inspector_mode;
        let show_files = inspect && browsable && matches!(mode, InspectorMode::Files | InspectorMode::Split);
        let show_git = inspect && browsable && matches!(mode, InspectorMode::Git | InspectorMode::Split);
        let show_tasks = inspect && browsable && mode == InspectorMode::Tasks;
        if show_tasks {
            self.sync_tasks(cx);
        }
        let diff = self.active_diff().cloned();
        // The file tree colors files by Git status, so it observes the repository too.
        // The activity rail counts its changes even while the inspector is closed.
        let git_observed = browsable && (room_for_rail || (diff.is_some() && !self.launcher_open));
        if !browsable {
            // A project removed while open leaves no tree watching its folder.
            self.explorer = None;
        }
        if git_observed && self.review.is_none() {
            let owner = cx.weak_entity();
            let result = self.git_results.remove(&self.directory);
            self.review = Some(cx.new(|cx| {
                let mut review = Review::new(self.directory.clone(), owner, w, cx);
                if let Some(result) = result { review.info = result; }
                review
            }));
        }
        if let Some(review) = &self.review {
            review.update(cx, |r, cx| r.set_visible(git_observed, cx));
        }
        if show_files && self.explorer.is_none() {
            let owner = cx.weak_entity();
            let explorer = cx.new(|cx| Explorer::new(self.directory.clone(), owner, w, cx));
            if let Some(repo) = self.review.as_ref().and_then(|r| r.read(cx).repo.clone()) {
                explorer.update(cx, |e, cx| e.sync_git(&repo, cx));
            }
            self.explorer = Some(explorer);
        }
        // tests/window-timing.ps1 clicks and samples pixels at these rail widths.
        let rail_width = if width < 1100. { 270. } else { 302. };
        let gaps = 8.;
        // The sidebar is a surface of its own, flush with the window's edges.
        let sidebar = nav.then_some(rail_width + 2. * gaps);
        // The header shares the caption's row, or tops the content when that row is too narrow.
        #[cfg(windows)]
        let caption_room = crate::title_bar::header_room(width, sidebar);
        #[cfg(not(windows))]
        let caption_room: Option<f32> = None;
        let inspector_width = (width * 0.25).clamp(275., 355.);
        // From the line beside the inspector to the window's right edge.
        let inspector_column = ACTIVITY_BUTTON + 2. * gaps + inspector_width + gaps / 2.;
        // In the caption, that line splits the header: tabs before it, tools after it.
        #[cfg(windows)]
        let tools_width = (caption_room.is_some() && inspect)
            .then_some(inspector_column - crate::title_bar::CONTROLS_WIDTH);
        #[cfg(not(windows))]
        let tools_width: Option<f32> = None;
        let name_run = match (caption_room, tools_width) {
            (Some(room), Some(tools)) => room - tools >= 380.,
            (Some(room), None) => room >= 480.,
            (None, _) => width >= 1000. || (width >= 700. && !(nav && inspect)),
        };
        let document = self.active_document();
        let launchpad = self.showing_launcher();
        let session = self.session();
        let showing_terminal = !launchpad && session.is_some();
        // The native browser child sits above GPUI popovers, not behind them.
        let attention_open = w.use_keyed_state("attention-menu-open", cx, |_, _| false);
        let overflow_open = w.use_keyed_state("tab-overflow-open", cx, |_, _| false);
        let active = self.tabs.iter().position(|tab| tab.id == self.active);
        let mut tabs: Vec<(u64, bool, AnyElement)> = self.tabs.iter().enumerate().map(|(index, tab)| {
            let place = (index, self.tabs.len());
            // Occludes the caption's drag area, from outside the tab's own context menu.
            let element = div().flex_none().occlude()
                .child(workspace_tab(tab, active == Some(index), place, w.scale_factor(), cx));
            (tab.id, tab.attention(cx).next().is_some(), element.into_any_element())
        }).collect();
        // Measure every tab against the room this frame gives the strip, then place the ones
        // that fit. Deciding from the previous frame would flash the wrong tabs on a resize.
        let strip = canvas(
            {
                let (owner, open) = (cx.weak_entity(), overflow_open.clone());
                move |bounds, w, cx| {
                    let room = size(AvailableSpace::MaxContent, AvailableSpace::Definite(bounds.size.height));
                    let sizes: Vec<_> = tabs.iter_mut().map(|(_, _, tab)| tab.layout_as_root(room, w, cx)).collect();
                    let widths: Vec<_> = sizes.iter().map(|size| size.width).collect();
                    let shown = fitting_tabs(&widths, active, bounds.size.width);
                    let mut placed = Vec::with_capacity(shown.len() + 1);
                    let (mut hidden, mut pending) = (Vec::new(), false);
                    let mut x = bounds.left();
                    for (index, (id, attention, mut tab)) in tabs.into_iter().enumerate() {
                        if !shown.contains(&index) {
                            hidden.push(id);
                            pending |= attention;
                            continue;
                        }
                        let y = bounds.top() + (bounds.size.height - sizes[index].height) / 2.;
                        tab.prepaint_at(point(x, y), w, cx);
                        x += widths[index] + px(TAB_GAP);
                        placed.push(tab);
                    }
                    if !hidden.is_empty() {
                        let mut more = div().occlude().child(tab_overflow(hidden, pending, open, owner)).into_any_element();
                        let y = bounds.top() + (bounds.size.height - px(HEADER_BUTTON_HEIGHT)) / 2.;
                        // Against the right edge, so it stays put while tabs change places.
                        let x = bounds.right() - px(TAB_OVERFLOW);
                        more.prepaint_as_root(point(x, y), size(px(TAB_OVERFLOW), px(HEADER_BUTTON_HEIGHT)).into(), w, cx);
                        placed.push(more);
                    }
                    placed
                }
            },
            |_, placed, w, cx| {
                for mut element in placed { element.paint(w, cx); }
            },
        ).size_full();
        let header = div()
            .flex()
            .tab_group()
            .items_center()
            .map(|d| if caption_room.is_some() { d.size_full() } else { d.h(px(48.)).flex_none() })
            .gap_1()
            .px_2()
            .child(
                toolbar().occlude().child(
                    tool_button(
                        "side-nav",
                        "Alternar navegação",
                        "icons/panel-left.svg",
                        nav,
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.show_nav = Some(!nav);
                        if compact && !nav {
                            v.show_inspector = Some(false)
                        }
                        cx.notify()
                    })),
                ),
            )
            .child(
                div()
                    .id("workspace-tabs")
                    .role(Role::Group)
                    .aria_label("Abas do projeto")
                    .h_full()
                    .min_w_0()
                    .flex_1()
                    .mr(px(10.))
                    .overflow_hidden()
                    .child(strip),
            )
            .child(
                toolbar()
                    .occlude()
                    .child(self.new_tab_menu(cx))
                    .child(self.run_button(name_run, cx)),
            )
            .child(
                // The header's own right padding is the last 8 px of the column.
                div().flex_none().flex().justify_end()
                    .when_some(tools_width, |d, width| d.w(px(width - 8.)))
                    .child(toolbar()
                    .occlude()
                    .child(self.attention_menu(attention_open.clone(), cx))
                    // The rail offers both while it is open.
                    .when(!nav, |bar| bar
                        .child(tool_button("header-search", "Pesquisar", "icons/search.svg", false)
                            .aria_description("Atalho: F3")
                            .on_click(cx.listener(|v, _, w, cx| v.open_search(w, cx))))
                        .child(tool_button("header-session-chooser", "Nova sessão", "icons/square-pen.svg",
                            launchpad)
                            .aria_description("Escolher PowerShell, Codex, Claude Code, Oh My Pi ou OpenCode")
                            .on_click(cx.listener(|v, _, w, cx| v.toggle_launcher(w, cx)))))
                    .child(tool_button("browser", "Navegador do projeto", "icons/globe.svg",
                        self.browser_tab().is_some() && !launchpad)
                        .on_click(cx.listener(|v, _, w, cx| v.open_browser(w, cx))))
                    .child(
                        tool_button(
                            "inspector",
                            "Inspetor de arquivos e Git",
                            "icons/panel-right.svg",
                            inspect,
                        )
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.show_inspector = Some(!inspect);
                            if compact && !inspect {
                                v.show_nav = Some(false)
                            }
                            cx.notify()
                        })),
                    )),
            );
        let body = div()
            .id(if showing_terminal {
                "console-area"
            } else if self.browser_tab().is_some() && !launchpad {
                "project-browser"
            } else {
                "workspace-content"
            })
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .bg(rgb(palette().panel))
            .overflow_hidden();
        let update_notice = self.render_update_notice(cx);
        let obscured = crate::modal::is_open(cx) || self.settings.is_some() || self.creator.is_some() || self.footer_popover.is_some()
            || update_notice.is_some() || *attention_open.read(cx) || *overflow_open.read(cx)
            || (nav && self.browser.is_some() && self.project_palette_open(cx));
        if let Some(browser) = &self.browser {
            if launchpad {
                browser.hide();
            } else if obscured {
                browser.cancel_selection();
            }
        }
        let body = if launchpad {
            body.child(self.launchpad(w.scale_factor(), cx))
        } else if let Some(tab) = self.browser_tab() {
            let body = body.role(Role::Group).aria_label("Navegador");
            match &tab.0 {
                Ok(browser) => {
                    let body = body.child(browser.toolbar(cx));
                    if browser.ready() {
                        body.child(div().relative().flex_1().min_h_0().child(browser.surface(obscured)))
                    } else {
                        body.child(div().id("browser-loading").p_3().role(Role::Status).child("Iniciando navegador…"))
                    }
                }
                Err(failure) => body.child(div().id("webview-error").p_3().flex().flex_col().items_start().gap_2()
                    .child(div().id("browser-start-error").role(Role::Status)
                        .aria_label(failure.message.clone()).child(failure.message.clone()))
                    .child(tool_frame("retry-webview", "Tentar novamente").w_auto().px_2().child("Tentar novamente")
                        .on_click(cx.listener(|v, _, w, cx| v.retry_browser(w, cx))))
                    .child(tool_frame("get-webview", "Obter WebView2 da Microsoft").w_auto().px_2()
                        .child("Obter WebView2 da Microsoft")
                        .on_click(|_, _, cx| cx.open_url("https://developer.microsoft.com/microsoft-edge/webview2/#download")))),
            }
        } else if let Some(chat) = self.active_chat() {
            body.child(chat.clone())
        } else if let Some(doc) = document {
            body.child(doc)
        } else if let Some(diff) = diff {
            body.child(diff)
        } else {
            body.role(Role::Group)
                .aria_label("Área do terminal")
                .p_2()
                .child(crate::workspace::WorkspacePart::element(&self.terminal_surface, w))
        };
        let room = width - 2. * gaps
            - if nav { rail_width + gaps } else { 0. }
            - if inspect { inspector_width + gaps } else { 0. }
            - if room_for_rail { ACTIVITY_BUTTON + gaps } else { 0. };
        let (caption_header, content_header) = if caption_room.is_some() {
            (Some(header), None)
        } else {
            (None, Some(header))
        };
        let center = div()
            .h_full()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .border_1()
            .border_color(palette().edge())
            .bg(rgb(palette().panel))
            .overflow_hidden()
            .children(content_header)
            // The preferences show it themselves while they cover this.
            .when(!self.notice.is_empty() && self.settings.is_none(), |d| {
                d.child(
                    div()
                        .id("workspace-notice")
                        .role(Role::Status)
                        .aria_label(self.notice.clone())
                        .px(px(14.))
                        .py(px(6.))
                        .bg(rgb(palette().warning_fill))
                        .border_b_1()
                        .border_color(rgb(palette().warning_border))
                        .text_color(rgb(palette().warning))
                        .child(self.notice.clone()),
                )
            })
            .when(showing_terminal && !self.composing.text.is_empty(), |d| {
                d.child(div().px_3().child(self.composing.text.clone()))
            })
            .child(body)
            .child(self.workspace_status(room, cx));
        let mut layout = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .overflow_hidden();
        if let Some(sidebar) = sidebar {
            layout = layout.child(
                div()
                    .w(px(sidebar))
                    .flex_none()
                    .h_full()
                    .px(px(gaps))
                    .pb(px(gaps))
                    .bg(rgb(palette().frame))
                    .border_r_1()
                    .border_color(palette().soft_line())
                    .overflow_hidden()
                    .child(crate::workspace::WorkspacePart::element(&self.workspace_rail, w)),
            );
        }
        // Content, inspector and activity rail share the window's surface.
        let mut content = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .gap(px(gaps))
            .pr(px(gaps))
            .pb(px(gaps))
            .when(!nav, |d| d.pl(px(gaps)))
            .child(center);
        if inspect {
            let section = || div().flex().flex_col().flex_1().min_h_0().overflow_hidden();
            let card = || {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .bg(rgb(palette().panel))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(palette().edge())
                    .overflow_hidden()
            };
            // Cached: terminal output re-renders the window every frame, and these
            // panels only change when they notify themselves.
            let files = show_files.then(|| {
                section().child(cached_region(self.explorer.as_ref().unwrap(), w))
            });
            let git = show_git.then(|| {
                section().child(cached_region(self.review.as_ref().unwrap(), w))
            });
            // Split mode stacks Files and Git as two cards.
            let pane = div()
                .flex()
                .flex_col()
                .h_full()
                .w(px(inspector_width))
                .flex_none();
            let pane = match (files, git) {
                (Some(files), Some(git)) => {
                    let share = self.inspector_files_share;
                    let sized_card = |share| card().flex_basis(px(INSPECTOR_CARD_BASIS)).flex_grow(share);
                    let divider = div()
                        .id("inspector-divider")
                        .role(Role::Group)
                        .aria_label("Redimensionar Arquivos e Git")
                        .h(px(INSPECTOR_DIVIDER))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::ResizeUpDown)
                        .bg(rgb(palette().line))
                        .on_drag(InspectorDividerDrag, |_, _, _, cx| cx.new(|_| DividerGhost))
                        .child(div().w(px(32.)).h(px(4.)).rounded_full().bg(rgb(palette().faint)));
                    pane.on_drag_move(cx.listener(|v, e: &DragMoveEvent<InspectorDividerDrag>, _, cx| {
                        if let Some(share) = inspector_split_share(e.bounds.size.height, e.event.position.y - e.bounds.origin.y)
                            && share != v.inspector_files_share
                        {
                            v.inspector_files_share = share;
                            cx.notify();
                        }
                    }))
                    .child(sized_card(share).child(files))
                    .child(divider)
                    .child(sized_card(1. - share).child(git))
                }
                (files, git) => pane.child(card().children(files).children(git).when(show_tasks, |card| {
                    card.child(section().child(crate::workspace::WorkspacePart::element(&self.tasks_view, w)))
                }).when(!browsable, |card| {
                    card.child(
                        div()
                            .id("inspector-empty")
                            .role(Role::Status)
                            .flex_1()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(8.))
                            .p(px(24.))
                            .text_center()
                            .child(icon("icons/folder-plus.svg", palette().faint, 22.))
                            .child(div().text_size(px(13.)).text_color(rgb(palette().muted)).child("Nenhum projeto aberto"))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(palette().faint))
                                    .child("Adicione um projeto para ver os arquivos, o Git e as tarefas."),
                            ),
                    )
                })),
            };
            content = content.child(pane);
        }
        if room_for_rail {
            let changes = self.review.as_ref()
                .and_then(|review| review.read(cx).repo.as_ref())
                .map_or(0, |repo| repo.files.len());
            let mut rail = div()
                .id("activity-rail")
                .role(Role::Group)
                .aria_label("Painéis laterais")
                .tab_group()
                .flex_none()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .pt(px(4.))
                .w(px(ACTIVITY_BUTTON));
            for (mode, id, label, glyph, count) in [
                (InspectorMode::Files, "activity-files", "Arquivos", "icons/folder-tree.svg", 0),
                (InspectorMode::Git, "activity-git", "Git", "icons/git-branch.svg", changes),
                (InspectorMode::Tasks, "activity-tasks", "Tarefas", "icons/list-video.svg", 0),
                (InspectorMode::Split, "activity-split", "Split", "icons/rows-2.svg", 0),
            ] {
                let on = inspect && mode == self.prefs.inspector_mode;
                rail = rail.child(
                    // The plate is a layer below, so hover and focus tint the button above it.
                    div().rounded(px(8.)).when(on, |d| d.bg(rgb(palette().selected))).child(
                        activity_button(id, label, glyph, on, count).on_click(cx.listener(move |v, _, _, cx| {
                            v.show_inspector = Some(!on);
                            if compact && !on {
                                v.show_nav = Some(false);
                            }
                            if v.prefs.inspector_mode != mode {
                                v.prefs.inspector_mode = mode;
                                v.persist();
                            }
                            cx.notify();
                        })),
                    ),
                );
            }
            if show_files && show_git {
                rail = rail.child(
                    activity_button("inspector-reset-split", "Restaurar divisão padrão", "icons/rotate-ccw.svg", false, 0)
                        .on_click(cx.listener(|v, _, _, cx| {
                            if v.inspector_files_share != 0.5 {
                                v.inspector_files_share = 0.5;
                                cx.notify();
                            }
                        })),
                );
            }
            content = content.child(rail);
        }
        let frame = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette().panel))
            .text_color(rgb(palette().text))
            .text_size(px(14.))
            .overflow_hidden()
            // Centered in the gap before the inspector and continued through the caption.
            // First, so the caption's scrim and the overlays cover it.
            .when(inspect, |d| d.child(
                div()
                    .absolute()
                    .top(px(5.))
                    .bottom(px(5.))
                    .right(px(inspector_column - 1.))
                    .w(px(1.))
                    .bg(rgb(palette().line)),
            ));
        #[cfg(windows)]
        let frame = frame.child(self.title_bar(
            w,
            self.settings.is_some() || self.footer_popover.is_some() || self.creator.is_some()
                || crate::modal::is_open(cx),
            sidebar,
            caption_header,
        ));
        #[cfg(not(windows))]
        let frame = frame.children(caption_header);
        frame.child(
            layout
                .child(content)
                .relative()
                // Below the update notice, which reports an update started from the preferences.
                .children(self.settings_overlay(w, cx))
                .children(update_notice)
                .children(self.footer_overlay(w, cx))
                .children(self.creator_overlay(w, cx))
                .children(crate::modal::overlay(cx)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{fitting_tabs, inspector_split_share, px};

    #[test]
    fn tabs_without_room_leave_the_strip_but_never_the_active_one() {
        let fit = |widths: &[f32], active, space| {
            fitting_tabs(&widths.iter().map(|&w| px(w)).collect::<Vec<_>>(), active, px(space))
        };
        // 3 tabs and 2 gaps take 304 exactly, without room reserved for the menu.
        assert_eq!(fit(&[100.; 3], Some(0), 304.), [0, 1, 2]);
        assert_eq!(fit(&[100.; 3], Some(0), 303.), [0, 1]);
        assert_eq!(fit(&[100.; 5], None, 303.), [0, 1]);
        // A hidden active tab takes the last place, even if it needs more than one.
        assert_eq!(fit(&[100.; 5], Some(4), 303.), [0, 4]);
        assert_eq!(fit(&[60., 60., 60., 150.], Some(3), 303.), [0, 3]);
        assert_eq!(fit(&[100.; 3], Some(2), 40.), [2]);
        assert_eq!(fit(&[], None, 0.), [0; 0]);
    }

    #[test]
    fn inspector_split_stops_before_either_card_loses_its_reserved_height() {
        let height = px(888.);
        assert_eq!(inspector_split_share(height, px(100.)), Some(0.));
        assert_eq!(inspector_split_share(height, px(344.)), Some(0.25));
        assert_eq!(inspector_split_share(height, px(544.)), Some(0.75));
        assert_eq!(inspector_split_share(height, px(800.)), Some(1.));
    }

    #[test]
    fn inspector_split_has_no_drag_range_when_there_is_only_room_for_the_cards() {
        assert_eq!(inspector_split_share(px(488.), px(244.)), None);
        assert_eq!(inspector_split_share(px(400.), px(200.)), None);
    }
}
