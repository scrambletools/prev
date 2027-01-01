//! The tools prev offers agents. Each has a name, a kind, which the
//! approval switches go by, a description the model reads, an input
//! schema made from its input type, and a function that runs it against
//! a window. A tool answers through its [`Answer`], at once or once the
//! document thread or a render replies.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use iced::{Task, window};
use prev_pdf::geometry::Rect;
use prev_store::settings;
use schemars::JsonSchema;
use scramble_control::chat::ToolSpec;
use scramble_control::{Answer, Call, Caller, Error, Hints, Output, Request, code};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::image::window::{self as image_window, ImageWindow};
use crate::markdown::{self, MarkdownWindow};
use crate::pdf::viewer::editing::AgentEdit;
use crate::pdf::window::{self as pdf_window, PdfWindow};

/// Names a tab for as long as prev runs, in whatever window it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TabId(u64);

impl TabId {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// The number agents know it by.
    pub fn number(self) -> u64 {
        self.0
    }
}

/// What a tool does, which decides whether prev asks first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Read,
    View,
    Markup,
    Edit,
    Sign,
    Redact,
    Export,
    Print,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Read,
        Kind::View,
        Kind::Markup,
        Kind::Edit,
        Kind::Sign,
        Kind::Redact,
        Kind::Export,
        Kind::Print,
    ];

    /// Its switch in Settings: whether prev asks before a tool of this
    /// kind runs.
    pub fn asks(self, ask: &settings::AskBefore) -> bool {
        match self {
            Kind::Read => ask.reading,
            Kind::View => ask.viewing,
            Kind::Markup => ask.marking_up,
            Kind::Edit => ask.editing,
            Kind::Sign => ask.signing,
            Kind::Redact => ask.redacting,
            Kind::Export => ask.exporting,
            Kind::Print => ask.printing,
        }
    }

    pub fn set_asks(self, ask: &mut settings::AskBefore, asks: bool) {
        *match self {
            Kind::Read => &mut ask.reading,
            Kind::View => &mut ask.viewing,
            Kind::Markup => &mut ask.marking_up,
            Kind::Edit => &mut ask.editing,
            Kind::Sign => &mut ask.signing,
            Kind::Redact => &mut ask.redacting,
            Kind::Export => &mut ask.exporting,
            Kind::Print => &mut ask.printing,
        } = asks;
    }

    /// What MCP clients hear of a tool of this kind.
    fn hints(self) -> Hints {
        Hints {
            reads_only: self == Kind::Read,
            // Paper is spent when printing, though no file changes.
            is_final: self.is_final() && self != Kind::Print,
            reaches_out: self == Kind::Print,
        }
    }

    /// Whether Undo cannot take a tool of this kind back.
    pub fn is_final(self) -> bool {
        matches!(self, Kind::Sign | Kind::Redact | Kind::Export | Kind::Print)
    }
}

/// A tool, which acts on prev and may go on with a task.
pub type Tool<D> = scramble_control::Tool<D, Kind, Task<<D as Desk>::Message>>;

/// Answers with what `task` gives, once it finishes.
fn later<D: Desk>(answer: &Answer, task: Task<Result<Output, Error>>) -> Task<D::Message> {
    let answer = answer.clone();
    task.map(move |result| D::later(Later::Answer(answer.clone(), result)))
}

/// Tools that draw on an image's markup, which they open first.
const ON_IMAGE_MARKUP: [&str; 7] = [
    "add_note",
    "add_text_box",
    "add_shape",
    "edit_annotation",
    "delete_annotation",
    "place_image",
    "place_signature",
];

/// How often, and how many times, a tool waiting for an image's markup
/// to open looks again: up to ten seconds.
const MARKUP_WAIT: std::time::Duration = std::time::Duration::from_millis(200);
const MARKUP_TRIES: u32 = 50;

/// Runs `tool` on `arguments`; it answers through `answer`. A tool that
/// draws on an image opens the image's markup first, and runs once it is
/// open, after up to [`MARKUP_TRIES`] looks, of which it had `tries`.
pub fn start<D: Desk>(
    tool: &Tool<D>,
    app: &mut D,
    arguments: Value,
    answer: &Answer,
    tries: u32,
) -> Task<D::Message> {
    if ON_IMAGE_MARKUP.contains(&tool.name)
        && let Ok(id) = app.tool_window(arguments["window"].as_u64())
        && let Some(Showing::Image(images)) = app.showing(id)
        && images
            .agent_markup()
            .is_none_or(|(_, viewer, _)| viewer.is_none())
    {
        if tries >= MARKUP_TRIES {
            answer.send(Err(Error::new(
                code::INTERNAL_ERROR,
                "The image's markup did not open; it can be marked up only when it is not \
                 being edited, and not as an SVG drawing or animation.",
            )));
            return Task::none();
        }
        let opening = if images.agent_markup().is_none() && !images.markup_shown() {
            app.act(id, Act::Image(image_window::Message::ToggleMarkup))
        } else {
            Task::none()
        };
        let (name, answer) = (tool.name, answer.clone());
        let wait = Task::perform(
            crate::image::editor::spawn(|| std::thread::sleep(MARKUP_WAIT)),
            move |_| {
                D::later(Later::Deferred(
                    answer.clone(),
                    name,
                    arguments.clone(),
                    tries + 1,
                ))
            },
        );
        return Task::batch([opening, wait]);
    }
    // What a tool shows must be in view: its tab comes to the front.
    let shown = match tool.kind {
        Kind::View if tool.name != "close_window" => app
            .tool_window(arguments["window"].as_u64())
            .map_or_else(|_| Task::none(), |id| app.show(id)),
        _ => Task::none(),
    };
    let ran = tool.start(app, arguments, answer);
    Task::batch([shown, ran.unwrap_or_else(Task::none)])
}

mod edit;
mod finish;
mod markup;
mod read;
mod view;

use edit::Replacing;
pub use finish::Finishing;
use markup::Marking;
pub use markup::Route;
use view::Pointing;

/// Every tool, in the order agents see them.
pub fn all<D: Desk>() -> Vec<Tool<D>> {
    let mut tools = vec![
        Tool::new(
            "list_windows",
            "List windows",
            Kind::Read,
            "Lists prev's open windows: each one's number, title, kind (pdf, image, svg, \
             markdown, or start for a window with no file), file path, size in logical pixels, \
             and whether it is the one in front. Windows can share a frame as tabs: \
             tabs_with then lists the numbers in it, and shown says whether this one is the \
             tab in front. Other tools take the number as `window`.",
            |app: &mut D, _: Nothing, answer| {
                let windows: Vec<Value> =
                    app.windows().into_iter().map(|id| app.listed(id)).collect();
                answer.send(Ok(Output::Json(json!({ "windows": windows }))));
                Task::none()
            },
        ),
        Tool::new(
            "focus_window",
            "Focus a window",
            Kind::View,
            "Brings a prev window to the front and gives it the keyboard focus. Some \
             desktops, such as Wayland ones, only flag the window for the user instead.",
            |app: &mut D, on: On, answer| match app.tool_window(on.window) {
                Ok(id) => {
                    answer.send(Ok(Output::Text(format!(
                        "Asked to bring window {} to the front. Some desktops flag the \
                         window for the user instead.",
                        number(id)
                    ))));
                    app.bring_forward(id)
                }
                Err(error) => {
                    answer.send(Err(error));
                    Task::none()
                }
            },
        ),
    ];
    tools.extend(read::tools());
    tools.extend(view::tools());
    tools.extend(markup::tools());
    tools.extend(edit::tools());
    tools.extend(finish::tools());
    tools
}

/// The input of a tool that takes none.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Nothing {}

/// The input of a tool that acts on a window and takes nothing else.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct On {
    /// The window's number from list_windows; the one in front if left out.
    window: Option<u64>,
}

/// Answers `answer` with `result` at once.
fn reply<M>(answer: &Answer, result: Result<Output, Error>) -> Task<M> {
    answer.send(result);
    Task::none()
}

/// The tools as MCP lists them; those whose kind `ask` makes prev ask
/// about say so, so agents know a call may wait for the user.
pub fn list<D: Desk>(ask: &settings::AskBefore) -> Vec<Value> {
    D::tools().iter().map(|tool| listed(tool, ask)).collect()
}

fn listed<D: Desk>(tool: &Tool<D>, ask: &settings::AskBefore) -> Value {
    tool.listed(tool.kind.hints(), tool.kind.asks(ask).then_some("prev"))
}

/// The tools the assistant gets in window `id`: those that work on what
/// it shows, so a model reads fewer tool definitions on every turn, and
/// the window tools only when there are windows to choose between.
pub fn assistant_specs<D: Desk>(app: &D, id: TabId) -> Vec<ToolSpec> {
    let shows = read::shows(app, id);
    let several = app.windows().len() > 1;
    // Only printing asks the assistant first, so only its tool says so.
    let ask = settings::AskBefore {
        printing: app.ask_before().printing,
        ..settings::AskBefore::never()
    };
    D::tools()
        .iter()
        .filter(|tool| app.offers(tool.name) && fits(tool.name, shows, several))
        .map(|tool| {
            let mut tool = ToolSpec::of(&listed(tool, &ask));
            // With one window, the chat fills in its number itself.
            if !several && let Some(properties) = tool.schema["properties"].as_object_mut() {
                properties.remove("window");
            }
            tool
        })
        .collect()
}

/// Whether the tool named `name` works on a window showing `shows`.
fn fits(name: &str, shows: read::Shows, several: bool) -> bool {
    use read::Shows;
    // The window tools: always to open, close or size the user's window,
    // and to choose between windows when there are more than one.
    if matches!(name, "list_windows" | "focus_window") {
        return several;
    }
    let image_only = [
        "render_image",
        "get_image",
        "crop",
        "rotate",
        "resize",
        "adjust_color",
        "replace_image",
    ];
    let pdf_only = [
        "page_text",
        "search",
        "form_fields",
        "fill_field",
        "render_page",
        "highlight",
        "set_view_mode",
        "scroll_to",
        "apply_redactions",
        "rotate_pages",
        "delete_pages",
        "move_pages",
        "insert_blank_page",
        "crop_pages",
    ];
    let markdown = [
        "document_info",
        "page_text",
        "search",
        "current_view",
        "set_zoom",
        "point_at",
        "show_panel",
        "hide_panel",
        "export",
        "print",
        "list_printers",
        "open_file",
        "set_window",
        "close_window",
    ];
    match shows {
        // A window without a file yet may open any kind.
        Shows::Start => true,
        Shows::Pdf => !image_only.contains(&name),
        Shows::Image => !pdf_only.contains(&name),
        Shows::Markdown => markdown.contains(&name),
    }
}

/// What window `id` is, for the assistant's instructions: facts that stay
/// put while a chat goes on, so it need not ask for them first.
pub fn summary<D: Desk>(app: &D, id: TabId) -> Option<String> {
    read::summary(app, id)
}

/// What the user sees in window `id` as they write, sent with each of
/// their messages, as it changes while they read.
pub fn view_note<D: Desk>(app: &D, id: TabId) -> Option<String> {
    read::view_note(app, id)
}

/// The tool named `name`.
pub fn find<D: Desk>(name: &str) -> Option<&'static Tool<D>> {
    D::tools().iter().find(|tool| tool.name == name)
}

fn schema<D: Desk>(tool: &Tool<D>) -> Value {
    tool.listed(Hints::default(), None)["inputSchema"].take()
}

fn takes_window<D: Desk>(tool: &Tool<D>) -> bool {
    !schema(tool)["properties"]["window"].is_null()
}

/// The number agents know tab `id` by. To them each tab is a window, as a
/// document's window was before it could share one.
pub fn number(id: TabId) -> u64 {
    id.number()
}

/// What a window shows.
pub enum Showing<'a> {
    Start,
    Pdf(&'a PdfWindow),
    Image(&'a ImageWindow),
    Markdown(&'a MarkdownWindow),
    /// A file that could not be opened.
    Unopened(&'a Path),
}

/// What a tool has a window do.
#[derive(Debug, Clone)]
pub enum Act {
    Pdf(pdf_window::Message),
    Image(image_window::Message),
    Markdown(markdown::Message),
}

/// How a tool goes on once what it waited for is there.
#[derive(Debug, Clone)]
pub enum Later {
    Answer(Answer, Result<Output, Error>),
    Point(TabId, Answer, usize, f32, Result<Rect, Error>),
    /// A tool waiting for an image's markup to open looks again.
    Deferred(Answer, &'static str, Value, u32),
    /// apply_redactions counted the marks to apply, or found none.
    Redact(TabId, Answer, Result<usize, Error>),
    Replaced(TabId, Answer, Result<(u32, u32), Error>),
    /// A markup tool found the edits to make in a window.
    Markup(TabId, Route, Answer, Vec<AgentEdit>, Output),
}

/// The app whose windows the tools act on. What is given here fits an app
/// of one window.
pub trait Desk: Sized + 'static {
    type Message: Send + 'static;

    /// Every tool, as [`all`] makes them.
    fn tools() -> &'static [Tool<Self>];

    fn later(later: Later) -> Self::Message;

    /// Whether the assistant gets the tool named `name`.
    fn offers(&self, _name: &str) -> bool {
        true
    }

    fn windows(&self) -> Vec<TabId>;

    /// The window the user is at.
    fn in_front(&self) -> Option<TabId>;

    fn has_focus(&self, id: TabId) -> bool {
        self.in_front() == Some(id)
    }

    /// What window `id` shows, unless it closed.
    fn showing(&self, id: TabId) -> Option<Showing<'_>>;

    fn shown_path(&self, id: TabId) -> Option<PathBuf>;

    /// Window `id` as list_windows lists it.
    fn listed(&self, id: TabId) -> Value;

    fn act(&mut self, id: TabId, act: Act) -> Task<Self::Message>;

    fn show(&mut self, _id: TabId) -> Task<Self::Message> {
        Task::none()
    }

    fn bring_forward(&mut self, _id: TabId) -> Task<Self::Message> {
        Task::none()
    }

    fn close(&mut self, _id: TabId) -> Task<Self::Message> {
        Task::none()
    }

    /// The system's window that window `id` is in.
    fn frame(&self, _id: TabId) -> Option<window::Id> {
        None
    }

    fn set_fullscreen(&mut self, _id: TabId, _fullscreen: bool) -> Task<Self::Message> {
        Task::none()
    }

    /// Opens `path`, and tells in which window.
    fn open(&mut self, _path: PathBuf) -> (Task<Self::Message>, Option<TabId>) {
        (Task::none(), None)
    }

    fn ask_before(&self) -> &settings::AskBefore;

    fn signatures(&self) -> &Path;

    /// The exports of images that tools wait for.
    fn exports(&mut self) -> &mut Vec<(TabId, Answer)>;

    /// Runs `tool` on window `id` once the user allows it.
    fn ask_to_run(
        &mut self,
        id: TabId,
        tool: &'static Tool<Self>,
        request: Request,
    ) -> Task<Self::Message>;
}

pub trait Running: Desk {
    /// Goes on with a tool that waited.
    fn go_on(&mut self, later: Later) -> Task<Self::Message> {
        match later {
            Later::Answer(answer, result) => reply(&answer, result),
            Later::Point(id, answer, page, seconds, rect) => {
                self.point(id, &answer, page, seconds, rect)
            }
            Later::Deferred(answer, name, arguments, tries) => match find(name) {
                Some(tool) => start(tool, self, arguments, &answer, tries),
                None => Task::none(),
            },
            Later::Redact(id, answer, marks) => self.redact(id, &answer, marks),
            Later::Replaced(id, answer, result) => self.image_replaced(id, &answer, result),
            Later::Markup(id, route, answer, edits, output) => {
                self.agent_markup(id, route, &answer, edits, output)
            }
        }
    }

    /// Runs the tool `request` names, which answers it, once the user
    /// allows it when its kind asks first.
    fn run_tool(&mut self, request: Request) -> Task<Self::Message> {
        self.run_tool_asking(request, true)
    }

    /// Runs the tool for the assistant on tab `id`, unless its model named
    /// another window. It acts on what the user asks it in the chat: the
    /// switches for outside agents do not apply, but printing's, as paper
    /// is spent.
    fn run_tool_for_user(&mut self, id: TabId, call: Call, model: String) -> Task<Self::Message> {
        let mut request = Request::new(call, Caller::own(model));
        if let Some(tool) = find::<Self>(&request.tool)
            && takes_window(tool)
            && request.arguments["window"].is_null()
        {
            request.arguments["window"] = json!(number(id));
        }
        self.run_tool_asking(request, false)
    }

    fn run_tool_asking(&mut self, request: Request, outside: bool) -> Task<Self::Message> {
        let Some(tool) = find(&request.tool) else {
            request.unknown();
            return Task::none();
        };
        let asks = (outside || tool.kind == Kind::Print) && tool.kind.asks(self.ask_before());
        // A window that cannot be found is the tool's to report.
        match self.tool_window(request.arguments["window"].as_u64()) {
            Ok(id) if asks => self.ask_to_run(id, tool, request),
            _ => start(tool, self, request.arguments, &request.answer, 0),
        }
    }

    /// The window a tool acts on: the one numbered `window`, else the one
    /// in front.
    fn tool_window(&self, window: Option<u64>) -> Result<TabId, Error> {
        let found = match window {
            Some(wanted) => self.windows().into_iter().find(|id| number(*id) == wanted),
            None => self.in_front(),
        };
        found.ok_or_else(|| {
            Error::new(
                code::INVALID_PARAMS,
                match window {
                    Some(wanted) => format!("prev has no window {wanted}; see list_windows"),
                    None => "prev has no window open".to_owned(),
                },
            )
        })
    }
}

impl<D: Desk> Running for D {}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;

    static TOOLS: LazyLock<Vec<Tool<Nowhere>>> = LazyLock::new(all);

    struct Nowhere;

    impl Desk for Nowhere {
        type Message = Later;

        fn tools() -> &'static [Tool<Self>] {
            &TOOLS
        }

        fn later(later: Later) -> Later {
            later
        }

        fn windows(&self) -> Vec<TabId> {
            Vec::new()
        }

        fn in_front(&self) -> Option<TabId> {
            None
        }

        fn showing(&self, _: TabId) -> Option<Showing<'_>> {
            None
        }

        fn shown_path(&self, _: TabId) -> Option<PathBuf> {
            None
        }

        fn listed(&self, _: TabId) -> Value {
            Value::Null
        }

        fn act(&mut self, _: TabId, _: Act) -> Task<Later> {
            unreachable!()
        }

        fn ask_before(&self) -> &settings::AskBefore {
            unreachable!()
        }

        fn signatures(&self) -> &Path {
            unreachable!()
        }

        fn exports(&mut self) -> &mut Vec<(TabId, Answer)> {
            unreachable!()
        }

        fn ask_to_run(&mut self, _: TabId, _: &'static Tool<Self>, _: Request) -> Task<Later> {
            unreachable!()
        }
    }

    #[test]
    fn schemas_leave_out_what_only_a_validator_needs() {
        for tool in TOOLS.iter() {
            let text = schema(tool).to_string();
            for left_out in ["\"$defs\"", "\"$ref\"", "\"anyOf\"", "\"null\"", "\\n"] {
                assert!(
                    !text.contains(left_out),
                    "{}: {left_out} in {text}",
                    tool.name
                );
            }
        }
        // An optional enum keeps its choices where it is used.
        let highlight = schema(find::<Nowhere>("highlight").expect("highlight"));
        assert_eq!(highlight["properties"]["style"]["enum"][0], "highlight");
        assert_eq!(highlight["properties"]["page"]["type"], "integer");
    }

    #[test]
    fn each_window_gets_the_tools_for_its_file() {
        use read::Shows;
        let names: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
        let kept = |shows, several| -> Vec<&str> {
            names
                .iter()
                .copied()
                .filter(|name| fits(name, shows, several))
                .collect()
        };
        let pdf = kept(Shows::Pdf, false);
        assert!(pdf.contains(&"page_text") && pdf.contains(&"highlight"));
        assert!(!pdf.contains(&"adjust_color") && !pdf.contains(&"list_windows"));
        let image = kept(Shows::Image, false);
        assert!(image.contains(&"adjust_color") && image.contains(&"add_shape"));
        assert!(!image.contains(&"page_text") && !image.contains(&"delete_pages"));
        let markdown = kept(Shows::Markdown, false);
        assert!(markdown.contains(&"search") && !markdown.contains(&"add_shape"));
        // More windows bring the tools to choose between them.
        assert!(kept(Shows::Pdf, true).contains(&"list_windows"));
        // A window without a file yet keeps all but the window tools.
        assert_eq!(kept(Shows::Start, false).len(), names.len() - 2);
    }

    #[test]
    fn names_are_unique_and_snake_case() {
        let mut names: Vec<_> = TOOLS.iter().map(|tool| tool.name).collect();
        assert!(names.iter().all(|name| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        }));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), TOOLS.len());
    }

    #[test]
    fn every_schema_is_an_object() {
        for tool in TOOLS.iter() {
            let schema = schema(tool);
            assert_eq!(schema["type"], "object", "{}: {schema}", tool.name);
            assert!(schema["properties"].is_object(), "{}: {schema}", tool.name);
            assert!(schema.get("$schema").is_none(), "{}", tool.name);
        }
    }

    #[test]
    fn window_input_is_described() {
        let schema = schema(find::<Nowhere>("focus_window").unwrap());
        let window = &schema["properties"]["window"];
        assert!(
            window["description"]
                .as_str()
                .is_some_and(|text| text.contains("list_windows")),
            "{schema}"
        );
    }

    #[test]
    fn list_has_what_mcp_needs() {
        let list = list::<Nowhere>(&settings::AskBefore::default());
        for tool in &list {
            for field in ["name", "title", "description", "inputSchema", "annotations"] {
                assert!(tool.get(field).is_some(), "{field} in {tool}");
            }
        }
        assert_eq!(list[0]["annotations"]["readOnlyHint"], true);
        // Signing asks at first, so its description says the call waits.
        let described = |name: &str| {
            list.iter().find(|tool| tool["name"] == name).unwrap()["description"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert!(described("place_signature").contains("asks the user"));
        assert!(!described("list_windows").contains("asks the user"));
    }
}
