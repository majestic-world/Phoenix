use super::{Body, Document, EditorState, Language, RunMake, TabSize, language};
use crate::{run::make_rules, theme::palette, workspace::{Entry, menu_entry}};
use gpui::{prelude::*, *};
use gpui_kit::component::{
    Icon, Sizable,
    button::{Button, ButtonVariants},
    input::Editor,
    menu::DropdownMenu,
};
use std::{rc::Rc, time::Duration};

pub(super) const TABS: TabSize = TabSize { tab_size: 4, hard_tabs: true };
const PLAY: &str = "icons/play.svg";
const WIDTH: f32 = 26.;
const BUTTON: f32 = 20.;

struct Rule {
    row: usize,
    targets: Vec<String>,
    run_label: SharedString,
    save_label: SharedString,
}

pub(super) struct Gutter {
    rules: Rc<Vec<Rule>>,
    _parse: Task<()>,
}

impl Document {
    /// Dropping the previous gutter cancels its parse and invalidates any open target menu.
    pub(super) fn refresh_make_gutter(&mut self, cx: &mut Context<Self>) {
        let previous = self.make_gutter.take();
        let Body::Edit { state, .. } = &self.body else { return };
        if language(&self.path) != Language::Make { return; }
        let text = state.read(cx).text().clone();
        let debounce = previous.is_some();
        let parse = cx.spawn(async move |this, cx| {
            if debounce {
                cx.background_executor().timer(Duration::from_millis(100)).await;
            }
            let rules = cx.background_spawn(async move {
                make_rules(&text.to_string()).into_iter().map(|(row, targets)| {
                    let names = targets.join(", ");
                    Rule {
                        row, targets,
                        run_label: format!("Executar {names}").into(),
                        save_label: format!("Salvar e executar {names}").into(),
                    }
                }).collect()
            }).await;
            let _ = this.update(cx, |doc, cx| {
                if let Some(gutter) = &mut doc.make_gutter {
                    gutter.rules = Rc::new(rules);
                    cx.notify();
                }
            });
        });
        self.make_gutter = Some(Gutter { rules: Rc::default(), _parse: parse });
    }

    fn run_rule(&mut self, rules: &Rc<Vec<Rule>>, target: &str, cx: &mut Context<Self>) {
        if !self.make_gutter.as_ref().is_some_and(|g| Rc::ptr_eq(&g.rules, rules))
            || self.conflict.is_some() || self.saving
        {
            return;
        }
        if self.dirty() {
            self.save_then(false, Some(target.to_owned()), cx);
        } else {
            cx.emit(RunMake { path: self.path.clone(), target: target.to_owned() });
        }
    }
}

impl Gutter {
    /// Lay out only visible buttons, after the editor has measured this frame's
    /// buffer rows. This keeps the hit targets aligned across scrolling, wrapping and folds.
    pub(super) fn with_editor(
        &self,
        editor: Editor,
        state: &Entity<EditorState>,
        dirty: bool,
        cx: &Context<Document>,
    ) -> AnyElement {
        let owner = cx.weak_entity();
        let state = state.clone();
        let rules = self.rules.clone();
        let gutter = canvas(
            move |bounds, window, cx| {
                let mut buttons = Vec::new();
                let Some(visible) = state.read(cx).visible_row_range() else { return buttons };
                let first = rules.partition_point(|rule| rule.row < visible.start);
                for (index, rule) in rules.iter().enumerate().skip(first) {
                    if rule.row >= visible.end { break; }
                    let Some(line) = state.read(cx).row_bounds(rule.row) else { continue };
                    let position = point(bounds.left() + px((WIDTH - BUTTON) / 2.), line.top());
                    let mut button = run_button(owner.clone(), rules.clone(), index, dirty);
                    button.prepaint_as_root(position, size(px(BUTTON), px(BUTTON)).into(), window, cx);
                    buttons.push(button);
                }
                buttons
            },
            |_, buttons, window, cx| {
                for mut button in buttons { button.paint(window, cx); }
            },
        ).absolute().left_0().top_0().w(px(WIDTH)).h_full();
        div().relative().size_full().pl(px(WIDTH)).overflow_hidden()
            .child(editor).child(gutter).into_any_element()
    }
}

fn run_button(owner: WeakEntity<Document>, rules: Rc<Vec<Rule>>, index: usize, dirty: bool) -> AnyElement {
    let rule = &rules[index];
    let action = if dirty { "Salvar e executar" } else { "Executar" };
    let label = if dirty { &rule.save_label } else { &rule.run_label };
    let button = Button::new(("make-run", rule.row)).ghost().with_size(px(BUTTON))
        .icon(Icon::empty().path(PLAY).text_color(rgb(palette().git_added)))
        .accessibility_label(label.clone()).tooltip(label.clone()).cursor_pointer();
    if rule.targets.len() == 1 {
        button.on_click(move |_, _, cx| {
            let _ = owner.update(cx, |doc, cx| doc.run_rule(&rules, &rules[index].targets[0], cx));
        }).into_any_element()
    } else {
        button.dropdown_menu(move |mut menu, _, _| {
            for (i, target) in rules[index].targets.iter().enumerate() {
                let owner = owner.clone();
                let rules = rules.clone();
                menu = menu.item(menu_entry(format!("{action} {target}"), PLAY, Entry::Normal)
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |doc, cx| doc.run_rule(&rules, &rules[index].targets[i], cx));
                    }));
            }
            menu
        }).into_any_element()
    }
}
