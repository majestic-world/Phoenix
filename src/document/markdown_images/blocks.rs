use super::{Resolver, sampling};
use gpui::{prelude::*, *};
use gpui_kit::component::text::{
    MarkdownNode, MarkdownParseContext, MarkdownPlugin, TextView, markdown_ast::Node,
};
use html5ever::{QualName, local_name, namespace_url, ns, parse_fragment, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};

struct Picture {
    uri: SharedUri,
    alt: SharedString,
    width: Option<DefiniteLength>,
    height: Option<f32>,
}

enum Block {
    CenteredHtml(SharedString),
    Pictures { centered: bool, items: Vec<Picture> },
}

impl MarkdownPlugin for Resolver {
    fn name(&self) -> &str {
        "document-layout"
    }

    fn is_block(&self) -> bool {
        true
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let (block, text) = match node {
            Node::Html(html) => html_block(&html.value)?,
            Node::Paragraph(paragraph) => {
                let [Node::Image(image)] = paragraph.children.as_slice() else {
                    return None;
                };
                let picture = Picture {
                    uri: image.url.clone().into(),
                    alt: image.alt.clone().into(),
                    width: None,
                    height: None,
                };
                let text = picture.alt.clone();
                (
                    Block::Pictures {
                        centered: false,
                        items: vec![picture],
                    },
                    text,
                )
            }
            _ => return None,
        };
        let source = match &block {
            Block::CenteredHtml(html) => html.clone(),
            Block::Pictures { .. } => cx.node_source(node)?.to_owned().into(),
        };
        Some(
            MarkdownNode::new(self.name(), block)
                .text(text)
                .markdown(source),
        )
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = (
            "markdown-block",
            node.source_range()
                .expect("parsed block has a source position")
                .start,
        );
        let container = div().id(id).w_full();
        match node.data::<Block>().expect("document layout block") {
            Block::CenteredHtml(html) => {
                // Keep native HTML typography, line breaks, links and selection.
                let resolver = self.clone();
                container.text_center().child(
                    TextView::html("centered-html", html.clone())
                        .image_source(move |uri| resolver.source(uri))
                        .w_full(),
                )
            }
            Block::Pictures { centered, items } => container
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.))
                .when(*centered, |row| row.justify_center())
                .children(items.iter().enumerate().map(|(index, picture)| {
                    let frame = div()
                        .id(index)
                        .role(Role::Image)
                        .aria_label(picture.alt.clone());
                    match self.get(&picture.uri, window, cx) {
                        Some(Ok(image)) => {
                            let size = image.size(0);
                            let ratio = size.width.0 as f32 / size.height.0 as f32;
                            let width = picture.width.unwrap_or_else(|| {
                                px(picture.height.map_or(size.width.0 as f32, |h| h * ratio)).into()
                            });
                            // Img otherwise reserves the full bitmap height for percentage
                            // widths, leaving blank space above and below the fitted image.
                            frame
                                .flex_none()
                                .w(width)
                                .max_w_full()
                                .aspect_ratio(ratio)
                                .child(sampling::picture(image))
                        }
                        Some(Err(_)) => frame.child(picture.alt.clone()),
                        None => frame.h(px(20.)),
                    }
                })),
        }
    }
}

fn attribute(node: &Handle, key: &str) -> Option<String> {
    let NodeData::Element { attrs, .. } = &node.data else {
        return None;
    };
    attrs
        .borrow()
        .iter()
        .find(|a| a.name.local.as_ref() == key)
        .map(|a| a.value.to_string())
}

fn dimension(value: &str) -> Option<f32> {
    let n = value.trim().trim_end_matches("px").parse::<f32>().ok()?;
    (n.is_finite() && n > 0.).then_some(n)
}

fn picture(node: &Handle) -> Option<Picture> {
    if !matches!(&node.data, NodeData::Element { name, .. } if name.local == local_name!("img")) {
        return None;
    }
    let style = attribute(node, "style");
    let length = |key| {
        attribute(node, key).or_else(|| {
            style.as_deref()?.split(';').find_map(|pair| {
                let (name, value) = pair.split_once(':')?;
                name.trim()
                    .eq_ignore_ascii_case(key)
                    .then(|| value.trim().to_owned())
            })
        })
    };
    let width = length("width").and_then(|value| {
        if let Some(percent) = value.trim().strip_suffix('%') {
            dimension(percent).map(|n| relative(n.min(100.) / 100.))
        } else {
            dimension(&value).map(|n| px(n).into())
        }
    });
    Some(Picture {
        uri: attribute(node, "src")?.into(),
        alt: attribute(node, "alt").unwrap_or_default().into(),
        width,
        height: length("height").as_deref().and_then(dimension),
    })
}

fn visible(node: &&Handle) -> bool {
    match &node.data {
        NodeData::Text { contents } => !contents.borrow().trim().is_empty(),
        NodeData::Comment { .. } => false,
        _ => true,
    }
}

fn html_block(source: &str) -> Option<(Block, SharedString)> {
    let dom = parse_fragment(
        RcDom::default(),
        Default::default(),
        QualName::new(None, ns!(html), local_name!("body")),
        vec![],
    )
    .one(source);
    let document = dom.document.children.borrow();
    let roots = document.first()?.children.borrow();
    let mut elements = roots.iter().filter(visible);
    let root = elements.next()?;
    let NodeData::Element { name, .. } = &root.data else {
        return None;
    };
    let centered =
        attribute(root, "align").is_some_and(|s| s.trim().eq_ignore_ascii_case("center"));
    let children = root.children.borrow();
    let content = match name.local.as_ref() {
        "img" => &roots,
        "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if elements.next().is_none() => {
            &children
        }
        _ => return None,
    };
    if let Some(items) = content
        .iter()
        .filter(visible)
        .map(picture)
        .collect::<Option<Vec<_>>>()
        && !items.is_empty()
    {
        let mut text = String::new();
        for item in &items {
            if !text.is_empty() && !item.alt.is_empty() {
                text.push(' ');
            }
            text.push_str(&item.alt);
        }
        return Some((Block::Pictures { centered, items }, text.into()));
    }
    if !centered {
        return None;
    }
    let mut text = String::new();
    let mut stack = vec![root.clone()];
    while let Some(node) = stack.pop() {
        match &node.data {
            NodeData::Text { contents } => text.push_str(&contents.borrow()),
            NodeData::Element { name, .. } if name.local == local_name!("br") => text.push('\n'),
            _ => stack.extend(node.children.borrow().iter().rev().cloned()),
        }
    }
    Some((
        Block::CenteredHtml(source.to_owned().into()),
        text.trim().to_owned().into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::{Block, html_block, relative};

    #[test]
    fn centered_badges_share_a_row_without_losing_entities_or_order() {
        let html =
            "<P ALIGN='Center'>\n <img alt='A' src='one?a=1&amp;b=2'>\n <img src=two alt=B>\n</P>";
        let (Block::Pictures { centered, items }, text) = html_block(html).unwrap() else {
            panic!()
        };
        assert!(centered);
        assert_eq!(text.as_ref(), "A B");
        assert_eq!(items[0].uri.as_ref(), "one?a=1&b=2");
        assert_eq!(items[1].uri.as_ref(), "two");
    }

    #[test]
    fn percentage_width_stays_relative_and_does_not_center_other_blocks() {
        let (Block::Pictures { centered, items }, _) =
            html_block("<p align=center><img src=x width='90%'></p>").unwrap()
        else {
            panic!()
        };
        assert!(centered);
        assert_eq!(items[0].width, Some(relative(0.9)));
        assert!(html_block("<p align=center>First</p><p>Next</p>").is_none());
        assert!(html_block("<p>Ordinary text</p>").is_none());
    }

    #[test]
    fn centered_headings_and_formatted_text_preserve_their_content() {
        for (html, expected) in [
            ("<h1 align=center>Title</h1>", "Title"),
            (
                "<p align=center><strong>One</strong><br><a href='url'>Two</a></p>",
                "One\nTwo",
            ),
        ] {
            let (Block::CenteredHtml(_), text) = html_block(html).unwrap() else {
                panic!()
            };
            assert_eq!(text.as_ref(), expected);
        }
    }
}
