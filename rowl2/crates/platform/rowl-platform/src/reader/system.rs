//! The way to the program that reads the screen, with the accessibility of the system.

use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Live, Node, NodeId, Rect,
    Role, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};

use super::{Ask, Part, PartKind, Told, Wanted};
use crate::window::Sent;

/// The window itself. [`Part::id`] is never this.
const ROOT: u64 = 0;
/// Sliders tell and take whole parts of a hundred.
const WHOLE: f64 = 100.0;

fn node(part: &Part) -> Node {
    let role = match part.kind {
        PartKind::Text | PartKind::Page => Role::Label,
        PartKind::Image => Role::Image,
        PartKind::Button => Role::Button,
        PartKind::Check(_) => Role::CheckBox,
        PartKind::Slider(_) => Role::Slider,
        PartKind::Meter(_) => Role::Meter,
    };
    let mut node = Node::new(role);
    // What a label says is its value.
    if role == Role::Label {
        node.set_value(part.name.as_str());
    } else {
        node.set_label(part.name.as_str());
    }
    if !part.about.is_empty() {
        node.set_description(part.about.as_str());
    }
    let [x, y, w, h] = part.area.map(f64::from);
    node.set_bounds(Rect::new(x, y, x + w, y + h));
    if part.live {
        node.set_live(Live::Polite);
    }
    match part.kind {
        PartKind::Check(on) => node.set_toggled(Toggled::from(on)),
        PartKind::Slider(at) | PartKind::Meter(at) => {
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(WHOLE);
            node.set_numeric_value((f64::from(at) * WHOLE).round());
        }
        _ => {}
    }
    if !part.enabled {
        node.set_disabled();
        return node;
    }
    match part.kind {
        PartKind::Text | PartKind::Image | PartKind::Meter(_) => {}
        PartKind::Page => node.add_action(Action::Click),
        PartKind::Button | PartKind::Check(_) => {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        }
        PartKind::Slider(_) => {
            node.add_action(Action::Focus);
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
            node.add_action(Action::SetValue);
        }
    }
    node.add_action(Action::ScrollIntoView);
    node
}

/// All of it for the library. It finds out itself what changed.
pub(crate) fn tree(told: &Told) -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_label(told.title.as_str());
    if !told.language.is_empty() {
        root.set_language(told.language.as_str());
    }
    // Android looks for the parts only inside of what is around them.
    let ends = told.parts.iter().map(|part| {
        let [x, y, w, h] = part.area.map(f64::from);
        [x + w, y + h]
    });
    let end = ends.fold([0.0, 0.0], |end: [f64; 2], one| {
        [end[0].max(one[0]), end[1].max(one[1])]
    });
    root.set_bounds(Rect::new(0.0, 0.0, end[0], end[1]));
    let mut nodes: Vec<(NodeId, Node)> = Vec::with_capacity(told.parts.len() + 1);
    let mut children: Vec<NodeId> = Vec::with_capacity(told.parts.len());
    for part in &told.parts {
        let id = NodeId(part.id);
        // The library stops the program when two have the same number.
        if part.id != ROOT && !children.contains(&id) {
            children.push(id);
            nodes.push((id, node(part)));
        }
    }
    let at = told.at.map(NodeId).filter(|at| children.contains(at));
    root.set_children(children);
    nodes.push((NodeId(ROOT), root));
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(NodeId(ROOT))),
        tree_id: TreeId::ROOT,
        focus: at.unwrap_or(NodeId(ROOT)),
    }
}

/// What a request of the library means, if it is one that a part can do.
pub(crate) fn asked(request: &ActionRequest) -> Option<Ask> {
    let what = match (request.action, &request.data) {
        (Action::Click, _) => Wanted::Press,
        (Action::Focus, _) => Wanted::Go,
        (Action::ScrollIntoView, _) => Wanted::Show,
        (Action::Increment, _) => Wanted::More,
        (Action::Decrement, _) => Wanted::Less,
        (Action::SetValue, Some(ActionData::NumericValue(value))) if value.is_finite() => {
            Wanted::Put((value / WHOLE).clamp(0.0, 1.0) as f32)
        }
        _ => return None,
    };
    let part = request.target_node.0;
    (part != ROOT).then_some(Ask { part, what })
}

/// Tells the window what the other program wants. That one calls from threads of its own.
struct Ear(EventLoopProxy<Sent>);

impl ActivationHandler for Ear {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.send_event(Sent::Look).ok();
        None
    }
}

impl ActionHandler for Ear {
    fn do_action(&mut self, request: ActionRequest) {
        if let Some(ask) = asked(&request) {
            self.0.send_event(Sent::Ask(ask)).ok();
        }
    }
}

#[cfg(not(target_os = "android"))]
impl accesskit::DeactivationHandler for Ear {
    fn deactivate_accessibility(&mut self) {}
}

/// The way to the system.
#[cfg(not(target_os = "android"))]
pub(crate) struct Reader(accesskit_winit::Adapter);

#[cfg(not(target_os = "android"))]
impl Reader {
    /// The window must not have been seen yet.
    pub(crate) fn open(
        events: &ActiveEventLoop,
        window: &winit::window::Window,
        door: &EventLoopProxy<Sent>,
    ) -> Option<Self> {
        let ear = || Ear(door.clone());
        let adapter =
            accesskit_winit::Adapter::with_direct_handlers(events, window, ear(), ear(), ear());
        Some(Self(adapter))
    }

    /// Something happened to the window.
    pub(crate) fn see(&mut self, window: &winit::window::Window, event: &WindowEvent) {
        self.0.process_event(window, event);
    }

    /// Tells what there is. `told` is only asked while somebody listens.
    pub(crate) fn tell(&mut self, told: impl FnOnce() -> Told) {
        self.0.update_if_active(|| tree(&told()));
    }
}

/// The way to the system.
#[cfg(target_os = "android")]
pub(crate) struct Reader(accesskit_android::InjectingAdapter);

#[cfg(target_os = "android")]
impl Reader {
    pub(crate) fn open(
        events: &ActiveEventLoop,
        _: &winit::window::Window,
        door: &EventLoopProxy<Sent>,
    ) -> Option<Self> {
        use winit::platform::android::ActiveEventLoopExtAndroid;
        let ear = || Ear(door.clone());
        // It panics where the system does not do what it wants. The game goes on without it.
        let open = || crate::android::reader(events.android_app(), ear(), ear());
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(open))
            .inspect_err(|_| tracing::warn!("the screen cannot be read aloud"))
            .ok()?
            .inspect_err(|error| tracing::warn!("the screen cannot be read aloud: {error}"))
            .ok()
            .map(Self)
    }

    pub(crate) fn see(&mut self, _: &winit::window::Window, _: &WindowEvent) {}

    /// Tells what there is. `told` is only asked while somebody listens.
    pub(crate) fn tell(&mut self, told: impl FnOnce() -> Told) {
        self.0.update_if_active(|| tree(&told()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: u64, kind: PartKind) -> Part {
        Part {
            id,
            kind,
            name: format!("part {id}"),
            about: String::new(),
            area: [10.0, 20.0, 30.0, 40.0],
            enabled: true,
            live: false,
        }
    }

    #[test]
    fn a_window_is_told_part_by_part() {
        let mut line = part(1, PartKind::Page);
        line.live = true;
        let mut shut = part(3, PartKind::Button);
        shut.enabled = false;
        shut.about = "a key is needed".to_owned();
        let told = Told {
            title: "Game".to_owned(),
            language: "tr".to_owned(),
            parts: vec![
                line,
                part(2, PartKind::Slider(0.251)),
                shut,
                // A number that is there already, and that of the window.
                part(2, PartKind::Text),
                part(0, PartKind::Text),
                part(4, PartKind::Check(true)),
            ],
            at: Some(2),
        };
        let update = tree(&told);
        assert_eq!(update.focus, NodeId(2));
        let node = |id: u64| {
            let found = update.nodes.iter().find(|(own, _)| own.0 == id);
            found.map(|(_, node)| node.clone()).unwrap()
        };
        assert_eq!(update.nodes.len(), 5);
        let root = node(0);
        assert_eq!(root.children(), [1, 2, 3, 4].map(NodeId));
        assert_eq!((root.label(), root.language()), (Some("Game"), Some("tr")));
        assert_eq!(node(1).value(), Some("part 1"));
        assert_eq!(node(1).live(), Some(Live::Polite));
        assert!(node(1).supports_action(Action::Click));
        assert!(!node(1).supports_action(Action::Focus));
        assert_eq!(node(1).bounds(), Some(Rect::new(10.0, 20.0, 40.0, 60.0)));
        assert_eq!(node(2).numeric_value(), Some(25.0));
        assert!(node(2).supports_action(Action::Increment));
        assert!(node(3).is_disabled() && !node(3).supports_action(Action::Click));
        assert_eq!(node(3).description(), Some("a key is needed"));
        assert_eq!(node(4).toggled(), Some(Toggled::True));
        // Who is nowhere is at the window.
        let nowhere = Told {
            at: Some(9),
            ..told
        };
        assert_eq!(tree(&nowhere).focus, NodeId(0));
    }

    #[test]
    fn requests_become_what_a_game_can_do() {
        let request = |action, id, data| ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: NodeId(id),
            data,
        };
        let ask = |what| Some(Ask { part: 7, what });
        let put = |value| Some(ActionData::NumericValue(value));
        for (action, data, what) in [
            (Action::Click, None, ask(Wanted::Press)),
            (Action::Focus, None, ask(Wanted::Go)),
            (Action::ScrollIntoView, None, ask(Wanted::Show)),
            (Action::Increment, None, ask(Wanted::More)),
            (Action::Decrement, None, ask(Wanted::Less)),
            (Action::SetValue, put(25.0), ask(Wanted::Put(0.25))),
            (Action::SetValue, put(900.0), ask(Wanted::Put(1.0))),
            (Action::SetValue, put(f64::NAN), None),
            (Action::SetValue, None, None),
            (Action::Blur, None, None),
        ] {
            assert_eq!(asked(&request(action, 7, data)), what, "{action:?}");
        }
        assert_eq!(asked(&request(Action::Click, 0, None)), None);
    }
}
