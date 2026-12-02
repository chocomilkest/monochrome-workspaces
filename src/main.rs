use cosmic::app::{Core, Task};
use cosmic::cctk::sctk;
use cosmic::cctk::sctk::output::{OutputHandler, OutputState};
use cosmic::cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cosmic::cctk::wayland_client::globals::registry_queue_init;
use cosmic::cctk::wayland_client::Connection;
use cosmic::cctk::workspace::{WorkspaceHandler, WorkspaceState};
use cosmic::iced::Subscription;
use std::sync::mpsc;
use cosmic::iced::mouse::ScrollDelta;
use cosmic::{Application, Element};

// TODO: implement group/workspace caching

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Applet>(())
}

struct Applet {
    core: Core,
    scroll_tx: mpsc::Sender<f32>,
}

#[derive(Debug, Clone)]
enum Message {
    ToggleWorkspaces,
    Scroll(ScrollDelta),
}

impl Application for Applet {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "io.github.chocomilkest.MonochromeWorkspaces";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _: ()) -> (Self, Task<Message>) {
        let connection = Connection::connect_to_env().expect("failed to connect to wayland");
        let (globals, event_queue) = registry_queue_init::<WaylandState>(&connection)
            .expect("failed to init a registry queue");

        let qh = event_queue.handle();
        let registry_state = RegistryState::new(&globals);
        let workspace_state = WorkspaceState::new(&registry_state, &qh);
        let output_state = OutputState::new(&globals, &qh);

        // let groups = WaylandState::get_groups(&workspace_state, &output_state);

        let state = WaylandState {
            registry_state,
            workspace_state,
            output_state,
            // groups,
        };

        let (scroll_tx, scroll_rx) = mpsc::channel::<f32>();
        let output_name = core.applet.output_name.clone();

        std::thread::spawn(move || {
            let mut event_queue = event_queue;
            let mut state = state;

            for y in scroll_rx {
                event_queue.roundtrip(&mut state).expect("wayland roundtrip failed");
                event_queue.roundtrip(&mut state).expect("wayland roundtrip failed");

                state.handle_delta_scroll(y, &output_name);
                event_queue.flush().expect("wayland flush failed");
            }
        });

        (Self { core, scroll_tx }, Task::none())
    }

    // The panel button and its popup are separate views.
    fn view(&self) -> Element<'_, Message> {
        self.core
            .applet
            .icon_button("preferences-workspaces-symbolic")
            .on_press(Message::ToggleWorkspaces)
            .into()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleWorkspaces => {
                let _ = std::process::Command::new("cosmic-workspaces").spawn();
            }
            Message::Scroll(delta) => {
                match delta {
                    ScrollDelta::Lines { y, .. } => {
                        let _ = self.scroll_tx.send(y);
                    },
                    // idk how to implement this so figure it out urself
                    // not even letting my codex solve this lmao :3
                    ScrollDelta::Pixels { .. } => {}
                }
            }
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        use cosmic::iced::event::{self, Event, Status};
        let mouse_subscription = event::listen_with(|event, status, _| match (event, status) {
            (
                Event::Mouse(cosmic::iced::mouse::Event::WheelScrolled { delta }),
                Status::Ignored,
            ) => Some(Message::Scroll(delta)),
            _ => None,
        });

        mouse_subscription
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

impl WaylandState {
    fn handle_delta_scroll(&self, y: f32, target_output: &str) {
        let workspace_state = &self.workspace_state;

        // let group = {
        //     let output_name = &self.core.applet.output_name;
        //     self.state
        //         .groups
        //         .iter()
        //         .find(|(_, outputs)| outputs.iter().any(|output| output == output_name))
        // };

        // let Some((group, _)) = group else {
        //     return;
        // };

        let group = {
            workspace_state.workspace_groups().find(|group| {
                group.outputs.iter().any(|output| {
                    self.output_state
                        .info(output)
                        .is_some_and(|info| info.name.as_deref() == Some(target_output))
                })
            })
        };

        let Some(group) = group else {
            return;
        };

        // cosmic doesnt have their workspaces in order so we sort them
        let mut workspaces: Vec<_> = workspace_state
            .workspaces()
            .filter(|w| group.workspaces.contains(&w.handle))
            .collect();
        workspaces.sort_by(|a, b| a.coordinates.cmp(&b.coordinates));

        use cosmic::cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::State;
        let Some(current) = workspaces
            .iter()
            .position(|w| w.state.contains(State::Active))
        else {
            return;
        };

        let next = if y < 0. {
            current.checked_add(1)
        } else if y > 0. {
            current.checked_sub(1)
        } else {
            None
        };

        let Some(next) = next else {
            return;
        };

        if let Some(workspace) = workspaces.get(next) {
            workspace.handle.activate();
            if let Ok(manager) = workspace_state.workspace_manager().get() {
                manager.commit();
            }
        }
    }
}

struct WaylandState {
    registry_state: RegistryState,
    workspace_state: WorkspaceState,
    output_state: OutputState,
    // groups: Vec<(WorkspaceGroup, Vec<String>)>,
}

// impl WaylandState {
//     fn get_groups(
//         workspace_state: &WorkspaceState,
//         output_state: &OutputState,
//     ) -> Vec<(WorkspaceGroup, Vec<String>)> {
//         workspace_state
//             .workspace_groups()
//             .map(|group| {
//                 let group_output_names = group
//                     .outputs
//                     .iter()
//                     .map(|output| {
//                         output_state
//                             .info(output)
//                             .expect("failed to get info about workspace")
//                             .name
//                             .expect("missing name")
//                     })
//                     .collect::<Vec<_>>();

//                 (group.to_owned(), group_output_names)
//             })
//             .collect()
//     }
// }

impl WorkspaceHandler for WaylandState {
    fn workspace_state(&mut self) -> &mut WorkspaceState {
        &mut self.workspace_state
    }

    fn done(&mut self) {}
}

impl OutputHandler for WaylandState {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &sctk::reexports::client::QueueHandle<Self>,
        _output: sctk::reexports::client::protocol::wl_output::WlOutput,
    ) {
        // self.groups = Self::get_groups(&self.workspace_state, &self.output_state);
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &sctk::reexports::client::QueueHandle<Self>,
        _output: sctk::reexports::client::protocol::wl_output::WlOutput,
    ) {
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &sctk::reexports::client::QueueHandle<Self>,
        _output: sctk::reexports::client::protocol::wl_output::WlOutput,
    ) {
        // self.groups = Self::get_groups(&self.workspace_state, &self.output_state);
    }
}

impl ProvidesRegistryState for WaylandState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }

    sctk::registry_handlers!(OutputState);
}

sctk::delegate_registry!(WaylandState);
cosmic::cctk::delegate_workspace!(WaylandState);
sctk::delegate_output!(WaylandState);
