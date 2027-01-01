//! Outside control: the calls programs make over the control channel,
//! mostly AI agents through `prev --mcp`. prev asks the user before an
//! agent it has not seen gets to act, and before a tool runs whose kind
//! Settings asks about.

use iced::window;
use iced::{Element, Task};
use prev::tools::{self, Running, Tool};
use prev::ui::button::Kind;
use prev::ui::{self, Icon, component};
use scramble_control::{Call, Error, Heard, READY, Request, Rules, code};
use serde_json::json;

use super::{Message, Prev, TabId};

/// What agents read first about prev's tools.
pub(crate) const INSTRUCTIONS: &str = "Controls prev, the PDF, image and Markdown viewer, on the user's \
desktop, where the user may be watching. list_windows gives the windows; other tools take a \
window number, or act on the window in front. Positions on PDF pages are in points from the \
page's top-left corner, with y growing down; on an image's markup, in image pixels. Every \
change saves to the file by itself, as edits in prev do, and is one step of the user's Undo; \
there is nothing to save. The user's settings may make prev ask them before a tool runs.";

/// Who the user let control prev, and what waits for their answer.
pub(super) type Consent = scramble_control::Consent<TabId, &'static Tool<Prev>>;

pub(super) fn consent() -> Consent {
    Consent::new(
        "prev",
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "build": env!("PREV_COMMIT"),
            "development": !prev_store::APP.is_production(),
        }),
    )
}

impl Prev {
    pub(super) fn control(&mut self, call: Call) -> Task<Message> {
        let rules = Rules {
            on: self.settings.outside_control,
            allowed: &self.settings.allowed_agents,
        };
        match self.consent.hear(call, rules) {
            Heard::Ask => return self.prompt_shown(),
            Heard::List(call) => {
                let tools = tools::list::<Self>(&self.settings.ask_before);
                call.reply(Ok(json!({ "tools": tools })));
            }
            Heard::Run(request) => return self.run_tool(request),
            Heard::Other(call) => call.unknown(),
            Heard::Nothing => {}
        }
        Task::none()
    }

    /// A prompt came up first: its buttons wait a moment, and the window
    /// asks for attention until the user comes to it, as prev may be
    /// behind other windows.
    fn prompt_shown(&mut self) -> Task<Message> {
        match self.focused_window() {
            Some(id) => notice_prompt(id),
            None => Task::none(),
        }
    }

    /// Holds `tool` on window `id` until the user allows it.
    pub(super) fn ask_to_run(
        &mut self,
        id: TabId,
        tool: &'static Tool<Prev>,
        request: Request,
    ) -> Task<Message> {
        let place = format!("window {}, \"{}\"", tools::number(id), self.base_title(id));
        if self.consent.hold(id, &place, tool.title, tool, request) {
            self.ask_in(id)
        } else {
            Task::none()
        }
    }

    /// The user answered the tool call shown over window `id`.
    pub(super) fn run_answered(&mut self, id: TabId, allow: bool) -> Task<Message> {
        let Some(released) = self.consent.release(id, allow) else {
            return Task::none();
        };
        let ran = released.run.map_or_else(Task::none, |(tool, request)| {
            tools::start(tool, self, request.arguments, &request.answer, 0)
        });
        let asked = if released.asks {
            self.ask_in(id)
        } else {
            Task::none()
        };
        Task::batch([ran, asked])
    }

    /// Window `id` closed: the calls waiting on it hear so.
    pub(super) fn tab_gone(&mut self, id: TabId) {
        self.agent_exports.retain(|(window, answer)| {
            if *window == id {
                answer.send(Err(Error::new(code::INVALID_PARAMS, "The window closed.")));
            }
            *window != id
        });
        self.consent.closed(id);
    }

    /// The user answered the first prompt.
    pub(super) fn agent_answered(&mut self, allow: bool) -> Task<Message> {
        let Some(answered) = self.consent.answer(allow) else {
            return Task::none();
        };
        if answered.allowed {
            self.settings.allowed_agents.push(answered.caller.name);
            self.save_settings();
        }
        let mut tasks: Vec<_> = answered
            .run
            .into_iter()
            .map(|request| self.run_tool(request))
            .collect();
        if answered.asks {
            tasks.push(self.prompt_shown());
        }
        Task::batch(tasks)
    }

    /// Shows tab `id` with the call waiting on it, and has its window ask
    /// for attention.
    fn ask_in(&mut self, id: TabId) -> Task<Message> {
        let notice = self.window_of(id).map_or_else(Task::none, notice_prompt);
        Task::batch([self.show(id), notice])
    }

    /// Whether window `id` shows an agent's prompt to connect.
    fn shows_connect_prompt(&self, id: TabId) -> bool {
        self.consent.asks_about().is_some() && self.focused_tab() == Some(id)
    }

    /// Answers the prompt over window `id`, if it shows one, as Escape
    /// does with Don't Allow.
    pub(super) fn answer_prompt(&mut self, id: TabId, allow: bool) -> Option<Task<Message>> {
        if self.shows_connect_prompt(id) {
            Some(self.agent_answered(allow))
        } else if self.consent.held(id).is_some() {
            Some(self.run_answered(id, allow))
        } else {
            None
        }
    }

    /// The prompt over window `id`, if it shows one: an agent asking to
    /// connect, else the first tool call waiting on the window.
    pub(super) fn agent_prompt(&self, id: TabId) -> Option<Element<'_, Message>> {
        if !self.shows_connect_prompt(id) {
            return self.run_prompt(id);
        }
        let (caller, ready) = self.consent.asks_about()?;
        let agent = caller.shown.as_str();
        Some(component::dialog(
            iced::widget::space().width(iced::Fill).height(iced::Fill),
            Some(Icon::Lock),
            prev::fl!("agent-prompt-title", agent = agent),
            prev::fl!("agent-prompt-body", agent = agent),
            vec![
                ui::button(Kind::Text, prev::fl!("agent-prompt-deny"))
                    .on_press_maybe(ready.then_some(Message::AgentAnswered(false)))
                    .into(),
                ui::button(Kind::Filled, prev::fl!("agent-prompt-allow"))
                    .on_press_maybe(ready.then_some(Message::AgentAnswered(true)))
                    .into(),
            ],
        ))
    }
}

impl Prev {
    fn run_prompt(&self, id: TabId) -> Option<Element<'_, Message>> {
        let asked = self.consent.held(id)?;
        let agent = asked.request.answer.caller().shown.as_str();
        let title = match asked.tool.kind {
            tools::Kind::Read => prev::fl!("agent-ask-read", agent = agent),
            tools::Kind::View => prev::fl!("agent-ask-view", agent = agent),
            tools::Kind::Markup => prev::fl!("agent-ask-markup", agent = agent),
            tools::Kind::Edit => prev::fl!("agent-ask-edit", agent = agent),
            tools::Kind::Sign => prev::fl!("agent-ask-sign", agent = agent),
            tools::Kind::Redact => prev::fl!("agent-ask-redact", agent = agent),
            tools::Kind::Export => prev::fl!("agent-ask-export", agent = agent),
            tools::Kind::Print => prev::fl!("agent-ask-print", agent = agent),
        };
        let mut body = prev::fl!("agent-ask-body", agent = agent, tool = asked.title.as_str());
        if asked.tool.kind.is_final() {
            body = format!("{body} {}", prev::fl!("agent-ask-final"));
        }
        let ready = asked.is_ready();
        Some(component::dialog(
            iced::widget::space().width(iced::Fill).height(iced::Fill),
            Some(Icon::Lock),
            title,
            body,
            vec![
                ui::button(Kind::Text, prev::fl!("agent-prompt-deny"))
                    .on_press_maybe(ready.then_some(Message::RunAnswered(id, false)))
                    .into(),
                ui::button(Kind::Filled, prev::fl!("agent-prompt-allow"))
                    .on_press_maybe(ready.then_some(Message::RunAnswered(id, true)))
                    .into(),
            ],
        ))
    }
}

/// A prompt came up over window `id`: its buttons take clicks after a
/// moment, and the window asks for attention until the user comes to it,
/// as prev may be behind other windows.
fn notice_prompt(id: window::Id) -> Task<Message> {
    Task::batch([
        Task::perform(
            prev::image::editor::spawn(|| std::thread::sleep(READY)),
            |_| Message::AgentPromptReady,
        ),
        window::request_user_attention(id, Some(window::UserAttention::Critical)),
    ])
}
