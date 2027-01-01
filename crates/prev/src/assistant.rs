//! What the assistant is told about prev and the window it is beside.

use scramble_control::chat::ToolSpec;
use scramble_system::secrets::Secrets;

use crate::tools::{self, Desk, TabId};
use crate::ui::assistant::{self, App, Host};

/// What the model is told about prev and the panel.
const INSTRUCTIONS: &str = "You are the assistant in prev, a PDF, image and Markdown viewer, \
chatting with the user in a panel beside their file. Use the tools to look at the file and act on \
it; they act on the user's window unless you give another window's number, so you need \
list_windows only when the user speaks of other windows. You get only what you \
ask for, so read the file with page_text, search or render_page before you answer about it. \
Positions on PDF pages are in points from the page's top-left corner, with y growing down; on an \
image's markup, in image pixels. Every change saves to the file by itself, as edits in prev do, \
and is one step of the user's Undo; there is nothing to save. Signing and applying redactions \
cannot be undone, so do them only when the user asks for them. Never repeat in your answers what \
you mark for redaction or redact; say where it was instead. Answer briefly, in the user's \
language; you may use Markdown.";

const PRODUCTION: bool = prev_store::APP.is_production();

pub const APP: App = App {
    name: "prev",
    secrets: Secrets {
        service: assistant::keychain_service(PRODUCTION),
        key: "prev",
        file: "keys",
    },
    // prev kept its keys here before the apps shared them.
    old_secrets: Some(Secrets {
        service: if PRODUCTION { "prev" } else { "prev-dev" },
        key: "prev",
        file: "keys",
    }),
};

/// The window a panel is beside.
pub struct Beside<'a, D> {
    pub desk: &'a D,
    pub id: TabId,
}

impl<D: Desk> Host for Beside<'_, D> {
    fn instructions(&self) -> String {
        format!("{INSTRUCTIONS} {}", context(self.desk, self.id))
    }

    fn tools(&self) -> Vec<ToolSpec> {
        tools::assistant_specs(self.desk, self.id)
    }

    fn title(&self, tool: &str) -> String {
        tools::find::<D>(tool)
            .map_or(tool, |tool| tool.title)
            .to_owned()
    }

    fn before_them(&self) -> Option<String> {
        tools::view_note(self.desk, self.id)
    }
}

/// The window's number and the file it shows, so the model does not have
/// to ask.
fn context<D: Desk>(desk: &D, id: TabId) -> String {
    let number = id.number();
    let listed = desk.listed(id);
    let kind = match listed["kind"].as_str() {
        Some("pdf") => "a PDF",
        Some("image" | "svg") => "an image",
        Some("markdown") => "a Markdown document",
        Some("text") => "a text file",
        _ => "a file",
    };
    let name = desk
        .shown_path(id)
        .and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
    let Some(name) = name else {
        return format!("The user's window is number {number}, with no file open yet.");
    };
    let summary = tools::summary(desk, id)
        .map(|summary| format!(" {summary}"))
        .unwrap_or_default();
    format!(
        "The user's window is number {number} and shows {name}, {kind}; the user means it unless \
         they say otherwise.{summary} A message from the user may start with what they see, in \
         brackets."
    )
}
