mod config;
mod wayland;

use config::Config as AppletConfig;
use cosmic::iced::Length;
use wayland::WaylandState;

use cosmic::app::{Core, Task};
use cosmic::cctk::{
    sctk::{output::OutputState, registry::RegistryState},
    wayland_client::{Connection, globals::registry_queue_init},
    workspace::WorkspaceState,
};
use cosmic::cosmic_config::CosmicConfigEntry;
use cosmic::iced::{Subscription, mouse::ScrollDelta, window::Id};
use cosmic::{Application, Element, cosmic_config, iced, widget};
use std::sync::mpsc;
use std::time::Instant;

// TODO: implement group/workspace caching

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Applet>(())
}

struct Applet {
    core: Core,
    config: AppletConfig,
    popup: Option<Id>,
    scroll_tx: mpsc::Sender<f32>,
    last_scroll: Instant,
}

#[derive(Debug, Clone)]
enum Message {
    ToggleWorkspaces,
    Scroll(ScrollDelta),

    UpdateConfig(AppletConfig),
    UpdateScrollDelay(u32),
    TogglePopup,
    PopupClosed(Id),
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
        // i wish cosmic provided an ipc for this :eyes: :eyes: :eyes:
        let connection = Connection::connect_to_env().expect("failed to connect to wayland");
        let (globals, event_queue) = registry_queue_init::<WaylandState>(&connection)
            .expect("failed to init a registry queue");

        let qh = event_queue.handle();
        let registry_state = RegistryState::new(&globals);
        let workspace_state = WorkspaceState::new(&registry_state, &qh);
        let output_state = OutputState::new(&globals, &qh);

        let state = WaylandState::new(registry_state, workspace_state, output_state);

        let (scroll_tx, scroll_rx) = mpsc::channel::<f32>();
        let output_name = core.applet.output_name.clone();

        std::thread::spawn(move || {
            let mut event_queue = event_queue;
            let mut state = state;

            for y in scroll_rx {
                event_queue
                    .roundtrip(&mut state)
                    .expect("wayland roundtrip failed");
                event_queue
                    .roundtrip(&mut state)
                    .expect("wayland roundtrip failed");

                state.handle_delta_scroll(y, &output_name);
                event_queue.flush().expect("wayland flush failed");
            }
        });

        (
            Self {
                core,
                popup: None,
                config: cosmic_config::Config::new(Self::APP_ID, AppletConfig::VERSION)
                    .map(|context| match AppletConfig::get_entry(&context) {
                        Ok(cfg) => cfg,
                        Err((errs, cfg)) => {
                            for why in errs {
                                eprintln!("error occurred during config load: {why:?}");
                            }
                            cfg
                        }
                    })
                    .unwrap_or_default(),
                scroll_tx,
                last_scroll: Instant::now(),
            },
            Task::none(),
        )
    }

    // The panel button and its popup are separate views.
    fn view(&self) -> Element<'_, Message> {
        widget::mouse_area(
            self.core
                .applet
                .icon_button("preferences-workspaces-symbolic")
                .on_press(Message::ToggleWorkspaces),
        )
        .on_right_press(Message::TogglePopup)
        .into()
    }

    fn view_window(&self, _: Id) -> Element<'_, Self::Message> {
        let delay = self.config.scroll_delay_ms;
        let scroll_delay_widget = widget::settings::item(
            "Scroll delay",
            widget::row![
                widget::slider(0..=500, delay, Message::UpdateScrollDelay).width(128),
                widget::text(delay.to_string()).width(24)
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        );
        let content = widget::column![scroll_delay_widget]
            .padding(iced::Padding {
                top: 16.0,
                bottom: 16.0,
                left: 24.0,
                right: 24.0,
            })
            .spacing(8)
            .width(Length::Fill)
            .height(Length::Fixed(250.0));

        self.core.applet.popup_container(content).into()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleWorkspaces => {
                let _ = std::process::Command::new("cosmic-workspaces").spawn();
            }
            Message::Scroll(delta) => {
                match delta {
                    ScrollDelta::Lines { y, .. } => {
                        if self.last_scroll.elapsed().as_millis() as u32
                            >= self.config.scroll_delay_ms
                        {
                            self.last_scroll = Instant::now();
                            let _ = self.scroll_tx.send(y);
                        }
                    }
                    // idk how to implement this so figure it out urself
                    // not even letting my codex solve this lmao :3
                    ScrollDelta::Pixels { .. } => {}
                }
            }

            Message::UpdateConfig(new) => self.config = new,
            Message::UpdateScrollDelay(new) => {
                self.update_config(|cfg, cosmic| cfg.set_scroll_delay_ms(cosmic, new));
            }

            Message::TogglePopup => {
                use cosmic::iced::platform_specific::shell::wayland::commands::popup::destroy_popup;
                use cosmic::surface::{action, surface_task};

                if let Some(id) = self.popup.take() {
                    return destroy_popup(id);
                }

                if let Some(parent) = self.core.main_window_id() {
                    let id = Id::unique();
                    self.popup = Some(id);
                    return surface_task(action::app_popup::<Self>(
                        |_| action::LiveSettings::default(),
                        move |app| {
                            app.core
                                .applet
                                .get_popup_settings(parent, id, None, None, None)
                        },
                        None,
                    ));
                }
            }
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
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
        let config_subscription = self
            .core()
            .watch_config::<AppletConfig>(Self::APP_ID)
            .map(|update| Message::UpdateConfig(update.config));

        Subscription::batch([config_subscription, mouse_subscription])
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

use cosmic_config::{Config as CosmicConfig, Error as ConfigError};
impl Applet {
    fn update_config<C>(&mut self, callback: C)
    where
        C: FnOnce(&mut AppletConfig, &CosmicConfig) -> Result<bool, ConfigError>,
    {
        let mut config = self.config.clone();
        let result = cosmic_config::Config::new(Self::APP_ID, AppletConfig::VERSION)
            .and_then(|store| callback(&mut config, &store));

        match result {
            Ok(_) => self.config = config,
            Err(error) => eprintln!("Could not save title position: {error}"),
        }
    }
}
