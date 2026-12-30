//! A window and what happens to it.
//!
//! Places are pixels of the window from its left upper corner. An application draws only when it
//! asked to, so a screen where nothing moves costs nothing.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle};
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy,
};
use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};
use winit::window::{Fullscreen, WindowId};

use crate::input::{Button, Pointer, PointerKind, Raw};
use crate::reader::{Ask, Reader, Told};

/// The mouse is always this pointer; fingers have other kinds.
const MOUSE: Pointer = Pointer {
    id: 0,
    kind: PointerKind::Mouse,
};

/// A touchpad tells pixels; so many of them, on a screen of normal density, are one line.
const LINE: f64 = 40.0;

/// How a window starts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowSettings {
    /// What the system knows the program by. Linux finds its icon and its name in the menu so.
    pub id: String,
    /// The picture for its title bar and for the list of windows: width and height, and then red,
    /// green, blue and how solid it is for each pixel.
    pub icon: Option<([u32; 2], Vec<u8>)>,
    /// Shown in its title bar.
    pub title: String,
    /// Width and height as they would be on a screen of normal density.
    pub size: [f64; 2],
    /// Whether it fills the screen.
    pub fullscreen: bool,
}

/// What happens to a window.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowInput {
    /// It has another size or density; ask the window for them.
    Resized,
    /// A finger or the mouse, for [`Gestures`](crate::input::Gestures).
    Pointer(Raw),
    /// The mouse is not over the window any more.
    MouseLeft,
    /// A key goes down or up.
    Key(Key),
    /// It gets the keyboard or loses it.
    Focused(bool),
    /// The player wants to close it. Nothing happens unless the application ends.
    Close,
    /// The player lets a file go over it.
    Dropped(PathBuf),
    /// A program that reads the screen aloud wants something.
    Asked(Ask),
}

/// What comes to the window from elsewhere. Android has no controllers here, and a browser never
/// tells whether somebody listens.
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Sent {
    /// A button of a game controller.
    Key(Key),
    /// See [`WindowInput::Asked`].
    Ask(Ask),
    /// Somebody wants to know what there is; only to wake up.
    Look,
}

/// A key that goes down or up.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    /// Its place on the keyboard, named as in the web standard (`KeyA`, `Enter`, `ArrowLeft`):
    /// the same place on every layout, so the keys of a game can be written down.
    pub code: String,
    /// Whether it goes down.
    pub down: bool,
    /// It is held, and this is one of its repetitions.
    pub repeat: bool,
    /// What it writes in the layout of the player.
    pub text: Option<String>,
}

/// When an application wants to be asked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// When something happens.
    Wait,
    /// After this time, or when something happens.
    After(Duration),
    /// Never: the window closes.
    End,
}

/// What lives in a window. Times count from the start of the program.
pub trait WindowApp {
    /// There is a window to draw on: at the start, and each time the system gives it back.
    fn opened(&mut self, window: &Window);
    /// The window goes away, as when a phone shows another program. Everything that was made
    /// from it has to be dropped here.
    fn closed(&mut self);
    /// Something happened.
    fn input(&mut self, window: &Window, now: Duration, input: WindowInput);
    /// Time went on. Ask for [`Window::redraw`] when something looks different now.
    fn update(&mut self, window: &Window, now: Duration) -> Next;
    /// Draw.
    fn draw(&mut self, window: &Window);
    /// What there is, for a program that reads the screen aloud. Only asked while there is one,
    /// after each [`WindowApp::update`].
    fn told(&mut self, window: &Window) -> Told;
}

/// Why there is no window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowError(String);

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no window could be opened: {}", self.0)
    }
}

impl std::error::Error for WindowError {}

/// An open window.
pub struct Window(Arc<winit::window::Window>);

impl Window {
    /// Its width and height in pixels.
    pub fn size(&self) -> [u32; 2] {
        self.0.inner_size().into()
    }

    /// Pixels per length unit: 1 on a screen of normal density.
    pub fn scale(&self) -> f64 {
        self.0.scale_factor()
    }

    /// Asks for one call of [`WindowApp::draw`].
    pub fn redraw(&self) {
        self.0.request_redraw();
    }

    /// To be called right before a drawn picture is shown, so that the system can pace them.
    pub fn before_show(&self) {
        self.0.pre_present_notify();
    }

    /// Changes the text of the title bar.
    pub fn set_title(&self, title: &str) {
        self.0.set_title(title);
    }

    /// Fills the screen, or stops to.
    pub fn set_fullscreen(&self, on: bool) {
        self.0
            .set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
    }

    /// Whether it fills the screen.
    pub fn fullscreen(&self) -> bool {
        self.0.fullscreen().is_some()
    }

    /// For whoever draws on it. It keeps the window alive.
    pub fn handle(&self) -> WindowHandle {
        WindowHandle(Arc::clone(&self.0))
    }
}

/// A window as graphics libraries want it.
#[derive(Clone, Debug)]
pub struct WindowHandle(Arc<winit::window::Window>);

impl WindowHandle {
    /// The same as [`Window::redraw`], for work that ends later.
    pub fn redraw(&self) {
        self.0.request_redraw();
    }
}

impl HasWindowHandle for WindowHandle {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for WindowHandle {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

/// Opens a window and runs the application until it ends. Only for the main thread, and only
/// once in a program; in a browser it comes back at once, and the application runs on.
pub fn run(settings: WindowSettings, app: impl WindowApp + 'static) -> Result<(), WindowError> {
    run_with(EventLoop::with_user_event(), settings, app)
}

/// Like [`run`], for the program that the system gave to `android_main`.
#[cfg(target_os = "android")]
pub fn run_android(
    android: crate::android::AndroidApp,
    settings: WindowSettings,
    app: impl WindowApp + 'static,
) -> Result<(), WindowError> {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let mut events = EventLoop::with_user_event();
    events.with_android_app(android);
    run_with(events, settings, app)
}

fn run_with(
    mut events: EventLoopBuilder<Sent>,
    settings: WindowSettings,
    app: impl WindowApp + 'static,
) -> Result<(), WindowError> {
    let error = |error: winit::error::EventLoopError| WindowError(error.to_string());
    let events = events.build().map_err(error)?;
    #[cfg(not(target_os = "android"))]
    {
        let door = events.create_proxy();
        crate::pad::listen(move |key| door.send_event(Sent::Key(key)).is_ok());
    }
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut runner = Runner {
        door: events.create_proxy(),
        reader: None,
        settings,
        app,
        window: None,
        started: Instant::now(),
        inputs: Inputs::default(),
        failed: None,
    };
    #[cfg(target_arch = "wasm32")]
    {
        winit::platform::web::EventLoopExtWebSys::spawn_app(events, runner);
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        events.run_app(&mut runner).map_err(error)?;
        runner.failed.map_or(Ok(()), Err)
    }
}

struct Runner<A> {
    door: EventLoopProxy<Sent>,
    /// It has to go before the window does.
    reader: Option<Reader>,
    settings: WindowSettings,
    app: A,
    window: Option<Window>,
    started: Instant,
    inputs: Inputs,
    failed: Option<WindowError>,
}

impl<A: WindowApp> Runner<A> {
    fn close(&mut self) {
        if let Some(window) = self.window.take() {
            let now = self.started.elapsed();
            let lost = WindowInput::Pointer(Raw::FocusLost);
            self.app.input(&window, now, lost);
            self.app.closed();
            // On a phone it belongs to the activity, which stays.
            if !cfg!(target_os = "android") {
                self.reader = None;
            }
        }
    }
}

impl<A: WindowApp> ApplicationHandler<Sent> for Runner<A> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = winit::window::Window::default_attributes()
            .with_title(&self.settings.title)
            // Whoever reads it aloud has to be told before it is there.
            .with_visible(false)
            .with_fullscreen(
                self.settings
                    .fullscreen
                    .then_some(Fullscreen::Borderless(None)),
            );
        // The page says how large it is there.
        #[cfg(target_arch = "wasm32")]
        let attributes =
            winit::platform::web::WindowAttributesExtWebSys::with_append(attributes, true);
        #[cfg(not(target_arch = "wasm32"))]
        let attributes = {
            let [width, height] = self.settings.size;
            let icon = self
                .settings
                .icon
                .take()
                .and_then(|([width, height], pixels)| {
                    winit::window::Icon::from_rgba(pixels, width, height)
                        .inspect_err(|error| tracing::warn!("the icon cannot be used: {error}"))
                        .ok()
                });
            attributes
                .with_window_icon(icon)
                .with_inner_size(winit::dpi::LogicalSize::new(width, height))
        };
        #[cfg(target_os = "linux")]
        let attributes = {
            use winit::platform::wayland::WindowAttributesExtWayland;
            // It is the same for X11.
            attributes.with_name(&self.settings.id, "")
        };
        match events.create_window(attributes) {
            Ok(window) => {
                if self.reader.is_none() {
                    self.reader = Reader::open(events, &window, &self.door);
                }
                window.set_visible(true);
                let window = self.window.insert(Window(Arc::new(window)));
                self.app.opened(window);
                window.redraw();
            }
            Err(error) => {
                self.failed = Some(WindowError(error.to_string()));
                events.exit();
            }
        }
    }

    /// A button of a game controller. Those come to every program, whatever the player looks at.
    fn user_event(&mut self, _: &ActiveEventLoop, sent: Sent) {
        let Some(window) = &self.window else {
            return;
        };
        let input = match sent {
            Sent::Key(key) if window.0.has_focus() || !key.down => WindowInput::Key(key),
            Sent::Ask(ask) => WindowInput::Asked(ask),
            Sent::Key(_) | Sent::Look => return,
        };
        self.app.input(window, self.started.elapsed(), input);
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.close();
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.close();
    }

    #[cfg_attr(not(target_os = "android"), allow(unused_variables))]
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        #[cfg(target_os = "android")]
        if event == WindowEvent::Focused(true) {
            use winit::platform::android::ActiveEventLoopExtAndroid;
            crate::android::whole_screen(events.android_app());
        }
        let Some(window) = &self.window else {
            return;
        };
        if let Some(reader) = &mut self.reader {
            reader.see(&window.0, &event);
        }
        if event == WindowEvent::RedrawRequested {
            self.app.draw(window);
            return;
        }
        if event == WindowEvent::Occluded(false) {
            // Nothing was drawn while nobody could see it.
            window.redraw();
        }
        let now = self.started.elapsed();
        for input in self.inputs.translate(event, window.scale()) {
            self.app.input(window, now, input);
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(window) = &self.window else {
            events.set_control_flow(ControlFlow::Wait);
            return;
        };
        let next = self.app.update(window, self.started.elapsed());
        if let Some(reader) = &mut self.reader {
            reader.tell(|| self.app.told(window));
        }
        match next {
            Next::Wait => events.set_control_flow(ControlFlow::Wait),
            Next::After(time) => events.set_control_flow(ControlFlow::wait_duration(time)),
            Next::End => events.exit(),
        }
    }
}

/// Makes our events of those of the window library.
#[derive(Debug, Default)]
struct Inputs {
    /// Where the mouse was seen last; its buttons do not tell.
    mouse: [f32; 2],
}

fn place(at: PhysicalPosition<f64>) -> [f32; 2] {
    [at.x as f32, at.y as f32]
}

impl Inputs {
    fn translate(&mut self, event: WindowEvent, scale: f64) -> Vec<WindowInput> {
        let pointer = match event {
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                return vec![WindowInput::Resized];
            }
            WindowEvent::CloseRequested => return vec![WindowInput::Close],
            WindowEvent::DroppedFile(file) => return vec![WindowInput::Dropped(file)],
            WindowEvent::CursorLeft { .. } => return vec![WindowInput::MouseLeft],
            WindowEvent::Focused(true) => return vec![WindowInput::Focused(true)],
            WindowEvent::Focused(false) => {
                let lost = WindowInput::Pointer(Raw::FocusLost);
                return vec![lost, WindowInput::Focused(false)];
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let key = key_name(event.physical_key).map(|code| Key {
                    code,
                    down: event.state == ElementState::Pressed,
                    repeat: event.repeat,
                    text: event.text.map(|text| text.to_string()),
                });
                return key.map(WindowInput::Key).into_iter().collect();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = place(position);
                Raw::Move {
                    pointer: MOUSE,
                    at: self.mouse,
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => Button::Main,
                    MouseButton::Right => Button::Second,
                    MouseButton::Middle => Button::Middle,
                    _ => return Vec::new(),
                };
                let (pointer, at) = (MOUSE, self.mouse);
                match state {
                    ElementState::Pressed => Raw::Down {
                        pointer,
                        button,
                        at,
                    },
                    ElementState::Released => Raw::Up {
                        pointer,
                        button,
                        at,
                    },
                }
            }
            WindowEvent::MouseWheel { delta, .. } => Raw::Wheel {
                at: self.mouse,
                lines: match delta {
                    MouseScrollDelta::LineDelta(x, y) => [x, y],
                    MouseScrollDelta::PixelDelta(by) => place(PhysicalPosition::new(
                        by.x / LINE / scale,
                        by.y / LINE / scale,
                    )),
                },
            },
            WindowEvent::Touch(touch) => {
                let pointer = Pointer {
                    id: touch.id,
                    kind: PointerKind::Touch,
                };
                let (button, at) = (Button::Main, place(touch.location));
                match touch.phase {
                    TouchPhase::Started => Raw::Down {
                        pointer,
                        button,
                        at,
                    },
                    TouchPhase::Moved => Raw::Move { pointer, at },
                    TouchPhase::Ended => Raw::Up {
                        pointer,
                        button,
                        at,
                    },
                    TouchPhase::Cancelled => Raw::Cancel { pointer },
                }
            }
            _ => return Vec::new(),
        };
        vec![WindowInput::Pointer(pointer)]
    }
}

/// The numbers Android has for the key that goes back (`AKEYCODE_BACK`), and for the buttons of a
/// game controller (`AKEYCODE_BUTTON_A` and so on). Its cross has those of the arrow keys.
const ANDROID: [(u32, &str); 11] = [
    (4, "BrowserBack"),
    (96, "GamepadSouth"),
    (97, "GamepadEast"),
    (99, "GamepadWest"),
    (100, "GamepadNorth"),
    (102, "GamepadLeftShoulder"),
    (103, "GamepadRightShoulder"),
    (104, "GamepadLeftTrigger"),
    (105, "GamepadRightTrigger"),
    (108, "GamepadStart"),
    (109, "GamepadSelect"),
];

/// The name of a key in the web standard. The library has the same names but for two, and none for
/// the key of a phone that goes back.
fn key_name(key: PhysicalKey) -> Option<String> {
    match key {
        PhysicalKey::Code(KeyCode::SuperLeft) => Some("MetaLeft".to_owned()),
        PhysicalKey::Code(KeyCode::SuperRight) => Some("MetaRight".to_owned()),
        PhysicalKey::Code(code) => Some(format!("{code:?}")),
        PhysicalKey::Unidentified(NativeKeyCode::Android(code)) => {
            let known = ANDROID.iter().find(|(known, _)| *known == code);
            known.map(|(_, name)| (*name).to_owned())
        }
        PhysicalKey::Unidentified(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use winit::event::{DeviceId, Touch};

    use super::*;

    const DEVICE: DeviceId = DeviceId::dummy();

    fn at(x: f64, y: f64) -> PhysicalPosition<f64> {
        PhysicalPosition::new(x, y)
    }

    fn pointer(inputs: &mut Inputs, event: WindowEvent) -> Option<Raw> {
        match &inputs.translate(event, 2.0)[..] {
            [] => None,
            [WindowInput::Pointer(raw)] => Some(*raw),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_mouse_presses_where_it_was_seen_last() {
        let mut inputs = Inputs::default();
        let moved = WindowEvent::CursorMoved {
            device_id: DEVICE,
            position: at(30.0, 40.0),
        };
        let place = [30.0, 40.0];
        let expected = Raw::Move {
            pointer: MOUSE,
            at: place,
        };
        assert_eq!(pointer(&mut inputs, moved), Some(expected));
        for (theirs, ours) in [
            (MouseButton::Left, Some(Button::Main)),
            (MouseButton::Right, Some(Button::Second)),
            (MouseButton::Middle, Some(Button::Middle)),
            (MouseButton::Back, None),
        ] {
            let mut press = |state| {
                let event = WindowEvent::MouseInput {
                    device_id: DEVICE,
                    state,
                    button: theirs,
                };
                pointer(&mut inputs, event)
            };
            let down = ours.map(|button| Raw::Down {
                pointer: MOUSE,
                button,
                at: place,
            });
            let up = ours.map(|button| Raw::Up {
                pointer: MOUSE,
                button,
                at: place,
            });
            assert_eq!(press(ElementState::Pressed), down);
            assert_eq!(press(ElementState::Released), up);
        }
        for (delta, lines) in [
            (MouseScrollDelta::LineDelta(1.0, -2.0), [1.0, -2.0]),
            // Two pixels of this screen are one of a normal one.
            (MouseScrollDelta::PixelDelta(at(80.0, -40.0)), [1.0, -0.5]),
        ] {
            let event = WindowEvent::MouseWheel {
                device_id: DEVICE,
                delta,
                phase: TouchPhase::Moved,
            };
            let expected = Raw::Wheel { at: place, lines };
            assert_eq!(pointer(&mut inputs, event), Some(expected));
        }
    }

    #[test]
    fn fingers_keep_their_numbers() {
        let mut inputs = Inputs::default();
        let finger = Pointer {
            id: 7,
            kind: PointerKind::Touch,
        };
        let (button, place) = (Button::Main, [5.0, 6.0]);
        for (phase, expected) in [
            (
                TouchPhase::Started,
                Raw::Down {
                    pointer: finger,
                    button,
                    at: place,
                },
            ),
            (
                TouchPhase::Moved,
                Raw::Move {
                    pointer: finger,
                    at: place,
                },
            ),
            (
                TouchPhase::Ended,
                Raw::Up {
                    pointer: finger,
                    button,
                    at: place,
                },
            ),
            (TouchPhase::Cancelled, Raw::Cancel { pointer: finger }),
        ] {
            let touch = WindowEvent::Touch(Touch {
                device_id: DEVICE,
                phase,
                location: at(5.0, 6.0),
                force: None,
                id: 7,
            });
            assert_eq!(pointer(&mut inputs, touch), Some(expected));
        }
    }

    #[test]
    fn what_the_window_tells() {
        let mut inputs = Inputs::default();
        let mut told = |event| inputs.translate(event, 1.0);
        assert_eq!(
            told(WindowEvent::Resized((5, 5).into())),
            [WindowInput::Resized]
        );
        assert_eq!(told(WindowEvent::CloseRequested), [WindowInput::Close]);
        let left = WindowEvent::CursorLeft { device_id: DEVICE };
        assert_eq!(told(left), [WindowInput::MouseLeft]);
        assert_eq!(
            told(WindowEvent::Focused(true)),
            [WindowInput::Focused(true)]
        );
        assert_eq!(
            told(WindowEvent::Focused(false)),
            [
                WindowInput::Pointer(Raw::FocusLost),
                WindowInput::Focused(false)
            ]
        );
        assert_eq!(told(WindowEvent::Occluded(true)), []);
    }

    #[test]
    fn keys_are_named_as_on_the_web() {
        let name = |code| key_name(PhysicalKey::Code(code)).unwrap();
        assert_eq!(name(KeyCode::KeyA), "KeyA");
        assert_eq!(name(KeyCode::Digit1), "Digit1");
        assert_eq!(name(KeyCode::ArrowLeft), "ArrowLeft");
        assert_eq!(name(KeyCode::SuperLeft), "MetaLeft");
        assert_eq!(name(KeyCode::SuperRight), "MetaRight");
        let native = |code| key_name(PhysicalKey::Unidentified(code));
        assert_eq!(native(NativeKeyCode::Unidentified), None);
        let back = native(NativeKeyCode::Android(4));
        assert_eq!(back.as_deref(), Some("BrowserBack"));
        let south = native(NativeKeyCode::Android(96));
        assert_eq!(south.as_deref(), Some("GamepadSouth"));
        assert_eq!(native(NativeKeyCode::Android(82)), None);
    }
}
