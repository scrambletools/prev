//! A window without a screen, for tests that point, press and scroll as a
//! person would.

use iced::advanced::renderer::{Headless, Style};
use iced::advanced::widget::operation::Outcome;
use iced::futures::{StreamExt, executor::block_on, stream};
use iced::mouse::{self, Button, Cursor, ScrollDelta};
use iced::{Element, Event, Pixels, Point, Size, Task, keyboard, touch, window};
use iced_runtime::Action;
use iced_runtime::user_interface::{Cache, UserInterface};

/// What a test shows on a [`Stage`]: a window's own `view` and `update`.
pub trait Play {
    type Message: Send + 'static;

    fn view(&self) -> Element<'_, Self::Message>;
    fn update(&mut self, message: Self::Message) -> Task<Self::Message>;
}

pub struct Stage<P: Play> {
    pub play: P,
    size: Size,
    cache: Cache,
    renderer: iced::Renderer,
    pointer: Point,
}

pub fn wheel(x: f32, y: f32) -> Event {
    Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Pixels { x, y },
    })
}

pub fn down(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerPressed { id, position }
}

pub fn moved(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerMoved { id, position }
}

pub fn lifted(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerLifted { id, position }
}

impl<P: Play> Stage<P> {
    pub fn new(play: P, size: Size) -> Self {
        let renderer =
            <iced::Renderer as Headless>::new(iced::Font::DEFAULT, Pixels(16.0), Some("tiny-skia"));
        let mut stage = Self {
            play,
            size,
            cache: Cache::default(),
            renderer: block_on(renderer).expect("a renderer"),
            pointer: Point::new(-1.0, -1.0),
        };
        stage.redraw();
        stage
    }

    /// Gives the window events that reach it together, before it has
    /// answered any of them, and then lets it draw itself.
    pub fn send(&mut self, events: Vec<Event>) {
        self.deliver(events);
        self.redraw();
    }

    pub fn point_at(&mut self, x: f32, y: f32) {
        let event = self.to(x, y);
        self.send(vec![event]);
    }

    /// The pointer moving there, for `send`.
    pub fn to(&mut self, x: f32, y: f32) -> Event {
        self.pointer = Point::new(x, y);
        Event::Mouse(mouse::Event::CursorMoved {
            position: self.pointer,
        })
    }

    pub fn press(&mut self) {
        self.send(vec![Event::Mouse(mouse::Event::ButtonPressed(
            Button::Left,
        ))]);
    }

    pub fn release(&mut self) {
        self.send(vec![Event::Mouse(mouse::Event::ButtonReleased(
            Button::Left,
        ))]);
    }

    /// A finger that goes down there, moves there or leaves.
    pub fn finger(&mut self, event: impl Fn(touch::Finger, Point) -> touch::Event, x: f32, y: f32) {
        self.pointer = Point::new(x, y);
        let event = event(touch::Finger(1), self.pointer);
        self.send(vec![Event::Touch(event)]);
    }

    pub fn tap(&mut self, x: f32, y: f32) {
        self.pointer = Point::new(x, y);
        // Together, as a slow computer's pause between them would be a rest.
        let events = [down, lifted].map(|event| event(touch::Finger(1), self.pointer));
        self.send(events.map(Event::Touch).into());
    }

    pub fn hold(&mut self, modifiers: keyboard::Modifiers) {
        self.send(vec![Event::Keyboard(keyboard::Event::ModifiersChanged(
            modifiers,
        ))]);
    }

    /// Two draws: the first tells the window what it now shows.
    fn redraw(&mut self) {
        for _ in 0..2 {
            let now = std::time::Instant::now();
            self.deliver(vec![Event::Window(window::Event::RedrawRequested(now))]);
        }
    }

    fn deliver(&mut self, events: Vec<Event>) {
        // Each event goes with the pointer as it was then.
        let mut messages = Vec::new();
        let mut pointer = Cursor::Available(self.pointer);
        let mut interface = UserInterface::build(
            self.play.view(),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        for event in events {
            if let Event::Mouse(mouse::Event::CursorMoved { position }) = event {
                pointer = Cursor::Available(position);
            }
            let _ = interface.update(
                &[event],
                pointer,
                &mut self.renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
        }
        self.cache = interface.into_cache();
        let tasks = messages
            .into_iter()
            .map(|message| self.play.update(message))
            .collect();
        self.run(tasks);
    }

    /// Runs tasks, and those their answers lead to, until none are left.
    pub fn run(&mut self, tasks: Vec<Task<P::Message>>) {
        self.run_seen(tasks, |_| {});
    }

    /// As `run`, with a look at every state on the way.
    pub fn run_seen(&mut self, tasks: Vec<Task<P::Message>>, mut look: impl FnMut(&mut Self)) {
        look(self);
        let mut running = stream::SelectAll::new();
        running.extend(
            tasks
                .into_iter()
                .filter_map(iced_runtime::task::into_stream),
        );
        while let Some(action) = block_on(running.next()) {
            match action {
                Action::Output(message) => {
                    running.extend(iced_runtime::task::into_stream(self.play.update(message)));
                    look(self);
                }
                Action::Widget(mut operation) => {
                    let mut interface = UserInterface::build(
                        self.play.view(),
                        self.size,
                        std::mem::take(&mut self.cache),
                        &mut self.renderer,
                    );
                    loop {
                        interface.operate(&self.renderer, operation.as_mut());
                        match operation.finish() {
                            Outcome::Chain(next) => operation = next,
                            _ => break,
                        }
                    }
                    self.cache = interface.into_cache();
                }
                Action::Image(iced_runtime::image::Action::Allocate(handle, sender)) => {
                    use iced::advanced::image::Renderer as _;
                    let _ = sender.send(self.renderer.load_image(&handle));
                }
                _ => {}
            }
        }
    }

    /// The window as it looks, in RGBA at `scale` pixels a point.
    pub fn picture(&mut self, theme: &iced::Theme, scale: f32) -> image::RgbaImage {
        let size = Size::new(
            (self.size.width * scale) as u32,
            (self.size.height * scale) as u32,
        );
        let mut interface = UserInterface::build(
            self.play.view(),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let style = Style {
            text_color: iced::Color::BLACK,
        };
        interface.draw(
            &mut self.renderer,
            theme,
            &style,
            Cursor::Available(self.pointer),
        );
        self.cache = interface.into_cache();
        let pixels = self
            .renderer
            .screenshot(size, scale, iced::Color::from_rgb8(120, 120, 120));
        image::RgbaImage::from_raw(size.width, size.height, pixels).expect("its size")
    }
}
