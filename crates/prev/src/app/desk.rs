//! prev's windows, as its tools act on them.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use iced::{Task, window};
use prev::filetype::FileKind;
use prev::tools::{self, Act, Desk, Later, Showing, TabId, Tool};
use prev_store::settings::AskBefore;
use scramble_control::{Answer, Request};
use serde_json::{Value, json};

use super::{Content, Document, Message, Prev};

impl Desk for Prev {
    type Message = Message;

    fn tools() -> &'static [Tool<Self>] {
        static TOOLS: LazyLock<Vec<Tool<Prev>>> = LazyLock::new(tools::all);
        &TOOLS
    }

    fn later(later: Later) -> Message {
        Message::Tool(later)
    }

    fn offers(&self, name: &str) -> bool {
        !(self.one_window && super::laptop::LEFT_OUT.contains(&name))
    }

    fn windows(&self) -> Vec<TabId> {
        self.tabs.keys().copied().collect()
    }

    fn in_front(&self) -> Option<TabId> {
        self.focused_tab()
    }

    fn has_focus(&self, id: TabId) -> bool {
        Self::has_focus(self, id)
    }

    fn showing(&self, id: TabId) -> Option<Showing<'_>> {
        let Content::Document(document) = &self.tabs.get(&id)?.content else {
            return Some(Showing::Start);
        };
        Some(if let Some(pdf) = &document.pdf {
            Showing::Pdf(pdf)
        } else if let Some(images) = &document.images {
            Showing::Image(images)
        } else if let Some(markdown) = &document.markdown {
            Showing::Markdown(markdown)
        } else {
            Showing::Unopened(&document.path)
        })
    }

    fn shown_path(&self, id: TabId) -> Option<PathBuf> {
        match &self.tabs.get(&id)?.content {
            Content::Document(document) => Some(document.images.as_ref().map_or_else(
                || document.path.clone(),
                |images| images.current_path().into(),
            )),
            Content::Start => None,
        }
    }

    fn listed(&self, id: TabId) -> Value {
        let Some(tab) = self.tabs.get(&id) else {
            return Value::Null;
        };
        let (kind, file) = match &tab.content {
            Content::Start => ("start", None),
            Content::Document(Document {
                images: Some(images),
                ..
            }) => {
                let svg = matches!(
                    images.shown_image().map(|image| image.pixels),
                    Some(prev::image::window::Pixels::Svg(_))
                );
                let kind = if svg { "svg" } else { "image" };
                (kind, Some(images.current_path().display().to_string()))
            }
            Content::Document(document) => {
                let kind = match &document.kind {
                    Ok(Some(FileKind::Pdf)) => "pdf",
                    Ok(Some(FileKind::Image(_))) => "image",
                    Ok(Some(FileKind::Svg)) => "svg",
                    Ok(Some(FileKind::Markdown)) => "markdown",
                    Ok(Some(FileKind::Text)) => "text",
                    Ok(None) | Err(_) => "unreadable",
                };
                let path = document
                    .images
                    .as_ref()
                    .map_or(document.path.as_path(), |images| images.current_path());
                (kind, Some(path.display().to_string()))
            }
        };
        let mut listed = json!({
            "window": tools::number(id),
            "title": self.base_title(id),
            "kind": kind,
            "file": file,
            "focused": self.has_focus(id),
        });
        if let Some(window) = self.windows.get(&tab.window) {
            listed["size"] = json!([window.size.width.round(), window.size.height.round()]);
            if window.has_strip() {
                let others: Vec<u64> = window.tabs.iter().copied().map(tools::number).collect();
                listed["tabs_with"] = json!(others);
                listed["shown"] = json!(window.shown().contains(&id));
            }
        }
        listed
    }

    fn act(&mut self, id: TabId, act: Act) -> Task<Message> {
        self.update(match act {
            Act::Pdf(message) => Message::Pdf(id, message),
            Act::Image(message) => Message::Image(id, message),
            Act::Markdown(message) => Message::Markdown(id, message),
        })
    }

    fn show(&mut self, id: TabId) -> Task<Message> {
        Self::show(self, id)
    }

    fn bring_forward(&mut self, id: TabId) -> Task<Message> {
        Self::bring_forward(self, id)
    }

    fn close(&mut self, id: TabId) -> Task<Message> {
        self.close_tab(id)
    }

    fn frame(&self, id: TabId) -> Option<window::Id> {
        self.window_of(id)
    }

    fn set_fullscreen(&mut self, id: TabId, fullscreen: bool) -> Task<Message> {
        Self::set_fullscreen(self, id, Some(fullscreen))
    }

    fn open(&mut self, path: PathBuf) -> (Task<Message>, Option<TabId>) {
        let task = self.open_paths(vec![path.clone()]);
        (task, self.tab_showing(&path))
    }

    fn ask_before(&self) -> &AskBefore {
        &self.settings.ask_before
    }

    fn signatures(&self) -> &Path {
        &self.settings.signatures
    }

    fn exports(&mut self) -> &mut Vec<(TabId, Answer)> {
        &mut self.agent_exports
    }

    fn ask_to_run(
        &mut self,
        id: TabId,
        tool: &'static Tool<Self>,
        request: Request,
    ) -> Task<Message> {
        Self::ask_to_run(self, id, tool, request)
    }
}
