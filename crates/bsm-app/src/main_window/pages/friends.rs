//! Friends tab: invite commands, tunnel address and the network check.

use crate::actions::Action;
use crate::i18n::{tl, tlf};
use crate::theme::*;
use crate::widgets::*;
use crate::{icons, App};
use bsm_core::joining::{self, Reach};
use bsm_core::net::{self, Addr, AddrKind};
use bsm_core::netcheck::{self, Level};
use eframe::egui::{self, RichText};

const PUBLIC_HINT: &str =
    "Starts the server, lets players through the Windows Firewall and asks your router to \
    open the port. You are asked before anything changes, and Stop server closes the port again.";

const FRIENDS_ONLY_HINT: &str =
    "No port could be opened for this server (common on 4G/5G), so this is the way \
    in: friends add the code once in BOIII's launcher under Friends, and join in the game under \
    Social > Friends. It stays the same. The game goes straight from their PC to yours.";

const INVITE_FRIENDS_HINT: &str =
    "Whoever is in the game now gets a message, and the server into their list.";

const LOOKED_AFTER_HINT: &str = "This program keeps the PC awake and the port open, and starts the server \
    again after a crash. You can close the window: it asks, and goes on in the background.";

const TUNNEL_HINT: &str = "Optional, for when no port can be opened. A tunnel that is switched on is used instead of a direct connection: it has an address of its own and keeps the server out of BOIII's list.";

const NET_CHECK_HINT: &str =
    "Looks at the firewall, your public address and the BOIII server list. Changes nothing.";

const LIST_HINT: &str = "Ask BOIII to list the server publicly. Turning this off stops announcements. Anyone with the address may still connect.";
const FORWARDED_HINT: &str = "For a router without UPnP or NAT-PMP, after you have forwarded the server's \
    UDP port to this PC there. Go public then asks the router nothing.";
const LIST_TUNNEL_HINT: &str = "Not with a tunnel: the list can only show the address of this PC.";

const CANNOT_JOIN_HINT: &str =
    "What does BOIII say to them, at the top of the screen or in the console (the key below Esc, ~)?";

const MESSAGE_HINT: &str = "For somebody who has never joined: what they need, where to get the map and \
    the mod, and the command.";

/// Who can use a connect command for this kind of address.
fn address_note(kind: AddrKind) -> &'static str {
    match kind {
        AddrKind::Lan => "same home network",
        AddrKind::Radmin => "friends in your Radmin VPN network",
        AddrKind::SharedNat => "shared or VPN address",
        AddrKind::Public => "public address of this PC",
    }
}

fn level_badge(level: Level) -> (char, egui::Color32, &'static str) {
    match level {
        Level::Good => (icons::DONE, GOOD, "Good"),
        Level::Warn => (icons::WARNING, WARN, "Warning"),
        Level::Info => (icons::INFO, MUTED, "Info"),
    }
}

impl App {
    pub(crate) fn friends_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        card(ui, icons::MAIL, "Invite", |ui| self.invite_card(ui, actions));
        card(ui, icons::PUBLIC, "Play over the internet", |ui| self.public_card(ui, actions));
        card(ui, icons::TUNNEL, "4G/5G gateway", |ui| self.gateway_card(ui, actions));
        card(ui, icons::NETWORK, "Can friends reach me?", |ui| self.net_check_card(ui, actions));
        card(ui, icons::PERSON, "A friend cannot get in?", |ui| self.cannot_join_card(ui));
        card(ui, icons::TUNNEL, "Tunnel address (Playit)", |ui| self.tunnel_card(ui, actions));
    }

    fn gateway_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let paired = bsm_core::gateway::configured(&bsm_core::paths::data_dir());
        let idle = self.busy.is_none() && self.pending_public.is_none() && self.open_to_internet().is_none();
        let conflict = self.settings.port_forwarded || self.settings.tunnel_address().is_some();
        let community = bsm_core::gateway::bundled() && !paired && !self.settings.use_gateway;
        if community {
            ui.add_enabled_ui(idle && !conflict, |ui| {
                switch_row(ui, &mut self.settings.allow_community_gateway, "Use community gateways",
                    "Go public uses a community gateway. Its operator can see player addresses and game traffic. Keep BSM open.");
            });
        }
        if paired || self.settings.use_gateway {
            ui.add_enabled_ui(idle, |ui| {
                switch_row(
                    ui,
                    &mut self.settings.use_gateway,
                    "Use gateway for Go public",
                    "BSM picks the fastest paired gateway. Keep BSM open while playing.",
                );
            });
        }
        if conflict {
            muted(ui, "Turn off manual forwarding and Playit before importing a gateway.");
        } else if !idle {
            muted(ui, "Make private before changing gateways.");
        } else if !bsm_core::gateway::bundled() {
            muted(ui, "Importing enables a gateway for Go public. Only use gateway.json from a trusted host who can see game traffic. No gateway is bundled.");
        }
        ui.horizontal_wrapped(|ui| {
            if button_if(ui, idle && !conflict, icons::TUNNEL, "Import gateway").clicked() {
                actions.push(Action::ImportGateway);
            }
            if (paired || community)
                && button_if(ui, self.busy.is_none(), icons::NETWORK, "Test gateway ping").clicked()
            {
                actions.push(Action::TestGateway);
            }
        });
    }

    fn public_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        self.public_state(ui, actions);
        switch_row(ui, &mut self.settings.remember_public, "Remember Go public approval",
            "Skip BSM confirmation on repeat starts with the same access settings. Windows may still ask for permission.");
        ui.add_space(8.0);
        // The list would show this PC's address, and the tunnel is not there.
        let tunnel = self.settings.tunnel_address().is_some();
        let mut listed = self.settings.listed && !tunnel;
        let hint = if tunnel { LIST_TUNNEL_HINT } else { LIST_HINT };
        ui.add_enabled_ui(
            !tunnel
                && !((self.settings.use_gateway
                    || bsm_core::gateway::automatic(&self.settings, &bsm_core::paths::data_dir()))
                    && self.open_to_internet().is_some()),
            |ui| {
                switch_row(ui, &mut listed, "Show in BOIII's server list", hint);
            },
        );
        if tunnel {
            return;
        }
        self.settings.listed = listed;
        if self.settings.use_gateway && !self.settings.port_forwarded {
            return;
        }
        switch_row(ui, &mut self.settings.port_forwarded, "I opened the port myself", FORWARDED_HINT);
    }

    fn public_state(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let idle = self.busy.is_none();
        let Some(open) = self.open_to_internet() else {
            muted(
                ui,
                if self.settings.use_gateway {
                    "Go public uses your paired gateway. Keep BSM open."
                } else {
                    PUBLIC_HINT
                },
            );
            ui.add_space(4.0);
            if big_button(ui, icons::PUBLIC, "Go public", ACCENT_BUTTON, idle).clicked() {
                actions.push(if bsm_core::gateway::automatic(&self.settings, &bsm_core::paths::data_dir()) {
                    Action::HostPublic
                } else {
                    Action::GoPublic
                });
            }
            return;
        };
        if let Some(code) = open.friend_code() {
            if open.discover && self.settings.listed {
                icon_label(ui, icons::PERSON, &tlf("Backup friend code: {}", &[code]), 15.0, INK);
                muted(ui, "BOIII is trying public discovery without a port mapping. Friends can also add this code in the BOIII launcher.");
            } else {
                icon_label(ui, icons::PERSON, &tlf("Unlisted. Friend code: {}", &[code]), 15.0, INK);
                muted(ui, FRIENDS_ONLY_HINT);
            }
            ui.add_space(4.0);
            if !self.code_works {
                let text = "BOIII's master server does not know the code yet, so friends cannot use it. Trying again \
                            automatically.";
                paragraph(ui, text, 14.0, WARN);
            }
            ui.horizontal(|ui| {
                if button_if(ui, self.code_works, icons::COPY, "Copy friend code").clicked() {
                    actions.push(Action::Copy(code.into(), "Friend code"));
                }
                if button_if(ui, idle && self.code_works, icons::PERSON, "Invite my BOIII friends").clicked()
                {
                    actions.push(Action::InviteFriends);
                }
                muted_beside(ui, INVITE_FRIENDS_HINT);
            });
            ui.add_space(4.0);
        } else {
            icon_label(ui, icons::PUBLIC, &format!("Server address: {}", open.address), 15.0, INK);
        }
        if self.settings.listed
            && self.settings.tunnel_address().is_none()
            && (open.discover || open.friend_code().is_none())
        {
            muted(
                    ui,
                    match self.listing.state {
                        Some(netcheck::Listing::Listed) => {
                            "BOIII returned this server in its Internet list."
                        }
                        Some(netcheck::Listing::Missing) => {
                            "The address is missing from BOIII's list. Checking again automatically."
                        }
                        Some(netcheck::Listing::NoReply) => "BOIII lists a port at your public IP. This PC could not get a game reply there. Retrying automatically.",
                        Some(netcheck::Listing::Unverified) => "Could not match the server on BOIII's list. Your carrier may block this check. Retrying automatically.",
                        Some(netcheck::Listing::Unavailable) => {
                            "BOIII's list is unavailable. Checking again automatically."
                        }
                        None => "Checking BOIII's Internet list...",
                    },
                );
            muted(
                ui,
                if self.listing.listed_after_join {
                    "A player joined from a different public IP this session. BOIII returned the server on a fresh list check. The join method is unknown."
                } else if self.listing.saw_join() {
                    "A player joined from a different public IP this session. A public listing is still unverified."
                } else if self.players_error.is_some() {
                    "BOIII player status is unavailable. Checking again automatically."
                } else if self.players.iter().any(|p| p.connected_public_peer()) {
                    "A player is connected from a public IP. BOIII does not report which join method they used."
                } else if self.players.iter().any(|p| p.ping.is_some()) {
                    "Players are connected. Who comes with the friend code cannot be told from somebody at home."
                } else {
                    "No player connection from a public IP detected yet."
                },
            );
        }
        muted(ui, LOOKED_AFTER_HINT);
        ui.add_space(4.0);
        if button_if(ui, idle, icons::PUBLIC_OFF, "Close to the internet").clicked() {
            actions.push(Action::GoPrivate);
        }
    }

    fn invite_card(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        muted(
            ui,
            if self.friend_code().is_some() {
                "Send this to your friends:"
            } else {
                "Friends open the game console with the key below Esc (~) and paste this:"
            },
        );
        inset(ui, |ui| {
            let copy = |ui: &mut egui::Ui| {
                if button(ui, icons::COPY, "Copy").clicked() {
                    actions.push(Action::CopyInvite);
                }
            };
            split(ui, copy, |ui| {
                let command = RichText::new(self.invite()).monospace().size(15.0);
                // The command is known by its start; what to do with a code is not.
                let label = egui::Label::new(command);
                ui.add(if self.friend_code().is_some() { label.wrap() } else { label.truncate() });
            });
        });
        if let Some(limit) = self.limit_of_invite() {
            let go = |ui: &mut egui::Ui| {
                if button_if(ui, self.busy.is_none(), icons::PUBLIC, "Go public").clicked() {
                    actions.push(Action::GoPublic);
                }
            };
            split(ui, go, |ui| {
                named(icon_label(ui, icons::WARNING, "", 15.0, WARN), "Warning");
                wrapped(ui, limit, 14.0, WARN);
            });
        }
        ui.horizontal(|ui| {
            if button(ui, icons::CHAT, "Copy a message for friends").clicked() {
                actions.push(Action::CopyMessage);
            }
            muted_beside(ui, MESSAGE_HINT);
        });
        let add_ons = self.needed_by_players().add_ons;
        if !add_ons.is_empty() {
            let names: Vec<String> = add_ons.iter().map(|add_on| add_on.words()).collect();
            ui.horizontal_top(|ui| {
                named(icon_label(ui, icons::INFO, "", 15.0, MUTED), "Info");
                muted_beside(ui, &format!("Every player needs {} from Steam.", names.join(" and ")));
            });
        }

        ui.add_space(6.0);
        let port = self.server_port();
        let invite = self.invite();
        let command_for = |a: &Addr| net::connect_command(&a.ip.to_string(), port, &self.settings.password);
        let others: Vec<_> = self.addresses.iter().map(|a| (a, command_for(a))).collect();
        let others: Vec<_> = others.into_iter().filter(|(_, command)| *command != invite).collect();
        if !others.is_empty() {
            field_label(ui, "Other addresses of this PC");
        }
        for (address, command) in others {
            ui.horizontal(|ui| {
                if named(icon_button(ui, true, icons::COPY, "Copy this command"), &format!("Copy {command}"))
                    .clicked()
                {
                    actions.push(Action::Copy(command.clone(), "Command"));
                }
                // Below each other: a long password leaves no room beside it.
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(command).monospace()).wrap());
                    muted(ui, address_note(address.kind));
                });
            });
        }
    }

    fn cannot_join_card(&self, ui: &mut egui::Ui) {
        muted(ui, CANNOT_JOIN_HINT);
        ui.add_space(4.0);
        let open = self.open_to_internet().map(|open| open.address.as_str());
        let reach = Reach::of(&self.settings, self.running(), open);
        let needed = self.needed_by_players();
        for obstacle in joining::obstacles(&self.settings, self.server_port(), reach, &needed) {
            let seen = RichText::new(line(obstacle.seen)).size(14.5).color(INK);
            let shown = egui::CollapsingHeader::new(seen)
                .id_salt(obstacle.seen)
                .show(ui, |ui| paragraph(ui, &obstacle.help, 14.5, ui.visuals().text_color()));
            // egui does not show where the keyboard is here.
            let header = named(shown.header_response, obstacle.seen);
            if header.has_focus() {
                ui.painter().rect_stroke(header.rect, 7.0, egui::Stroke::new(1.5_f32, INK));
            }
        }
    }

    fn tunnel_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        muted(ui, TUNNEL_HINT);
        ui.horizontal(|ui| {
            let address = egui::TextEdit::singleline(&mut self.settings.playit_address)
                .desired_width(300.0)
                .hint_text(example("name.joinmc.link:12345"));
            field(ui, true, address, "Address of the playit.gg tunnel");
            let valid = netcheck::normalize_tunnel(&self.settings.playit_address).is_some();
            if !self.settings.playit_address.trim().is_empty() && !valid {
                ui.label(RichText::new(line("Needs the form host:port")).color(WARN));
            }
            if button(ui, icons::OPEN, "Open playit.gg").clicked() {
                actions.push(Action::OpenUrl("https://playit.gg".into()));
            }
        });

        let mut use_tunnel = self.settings.use_playit;
        switch_row(
            ui,
            &mut use_tunnel,
            "Use the tunnel address in invites",
            "Keep the tunnel program running while you host.",
        );
        // A half-typed address is never used in invites.
        let valid = netcheck::normalize_tunnel(&self.settings.playit_address).is_some();
        self.settings.use_playit = use_tunnel && valid;
    }

    fn net_check_card(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            if button_if(ui, self.busy.is_none(), icons::SEARCH, "Check network").clicked() {
                actions.push(Action::NetCheck);
            }
            if self.net_check_running {
                spinner(ui, 24.0);
                muted(ui, &tl("This takes a few seconds."));
            } else {
                muted_beside(ui, NET_CHECK_HINT);
            }
        });

        let Some(findings) = &self.net_findings else { return };
        ui.add_space(4.0);
        for (level, text) in findings {
            ui.horizontal_top(|ui| {
                let (icon, color, words) = level_badge(*level);
                named(icon_label(ui, icon, "", 15.0, color), words);
                wrapped(ui, text, 14.5, ui.visuals().text_color());
            });
        }
    }
}
