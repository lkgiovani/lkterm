//! The settings page. It takes the place of the terminal while it is open.

use iced::widget::{button, column, container, row, scrollable, space, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::app::settings::{Message, Settings, Update};
use crate::data::shell::profile::Profile;
use crate::data::system::install;
use crate::data::system::prefs::{Prefs, SLEEP_CHOICES};
use crate::data::system::update::Version;
use crate::theme::ui;

/// The text does not get wider than this. A long line is hard to read.
const WIDTH: f32 = 620.0;

/// `default_profile` is the position, in `profiles`, of the profile that a
/// new tab starts with.
pub fn view<'a>(
    settings: &'a Settings,
    profiles: &'a [Profile],
    default_profile: usize,
    prefs: &Prefs,
    workspaces: &'a [String],
    current: Option<&'a str>,
) -> Element<'a, Message> {
    let header = row![
        text("Configurações").size(20),
        space().width(Length::Fill),
        action("Voltar (Esc)", Kind::Normal, Some(Message::Close)),
    ]
    .align_y(Alignment::Center);

    let page = column![
        header,
        section("terminal padrão", terminal(profiles, default_profile)),
        section("abas do claude", sleep(prefs.sleep_after)),
        section("avisos do claude", alerts(prefs)),
        section("workspaces", workspace_list(workspaces, current)),
        section("versão", version(settings)),
        section("atualização", update(settings)),
        section("desinstalar", uninstall(settings)),
    ]
    .spacing(28)
    .max_width(WIDTH);

    scrollable(container(page).padding(32).width(Length::Fill))
        .height(Length::Fill)
        .into()
}

/// One button for each profile. The one of the default profile is marked.
fn terminal<'a>(profiles: &'a [Profile], default_profile: usize) -> Element<'a, Message> {
    let choices = profiles.iter().enumerate().map(|(index, profile)| {
        let kind = if index == default_profile {
            Kind::Chosen
        } else {
            Kind::Normal
        };

        action(
            profile.name.as_str(),
            kind,
            Some(Message::DefaultProfile(index)),
        )
    });

    column![
        note(
            "Uma aba nova abre com este terminal: a primeira aba da janela, o botão + da \
             barra e Ctrl+Shift+T. Uma aba filha abre com o terminal da aba mãe."
        ),
        row(choices).spacing(8).wrap(),
    ]
    .spacing(10)
    .into()
}

/// One button for each time before a tab sleeps. The chosen one is marked.
fn sleep<'a>(sleep_after: u32) -> Element<'a, Message> {
    let choices = SLEEP_CHOICES.into_iter().map(|minutes| {
        let kind = if minutes == sleep_after {
            Kind::Chosen
        } else {
            Kind::Normal
        };

        action(
            sleep_label(minutes),
            kind,
            Some(Message::SleepAfter(minutes)),
        )
    });

    column![
        note(
            "Uma aba com o Claude parado e fora da tela dorme depois deste tempo. O programa \
             da aba fecha e libera a memória. O texto fica. Quando você abre a aba, o Claude \
             volta na mesma conversa. Clique com o botão direito numa aba para fazer ela \
             dormir agora."
        ),
        row(choices).spacing(8).wrap(),
    ]
    .spacing(10)
    .into()
}

/// Turns the notifications and the flash of the taskbar icon on and off.
fn alerts<'a>(prefs: &Prefs) -> Element<'a, Message> {
    let choice = |label: &'a str, chosen, message| {
        let kind = if chosen { Kind::Chosen } else { Kind::Normal };
        action(label, kind, Some(message))
    };

    column![
        note(
            "Quando o Claude termina ou espera uma resposta sua, e o lkterm está sem foco, o \
             Windows mostra uma notificação e o ícone pisca na barra de tarefas. Um clique na \
             notificação abre a aba. As marcas na árvore aparecem sempre."
        ),
        row![
            choice(
                "Notificar",
                prefs.notifications,
                Message::Notifications(true)
            ),
            choice(
                "Não notificar",
                !prefs.notifications,
                Message::Notifications(false)
            ),
        ]
        .spacing(8),
        row![
            choice("Piscar", prefs.alerts, Message::Alerts(true)),
            choice("Não piscar", !prefs.alerts, Message::Alerts(false)),
        ]
        .spacing(8),
    ]
    .spacing(10)
    .into()
}

/// The workspaces, each with a button that deletes it.
fn workspace_list<'a>(workspaces: &'a [String], current: Option<&'a str>) -> Element<'a, Message> {
    let mut list = column![note(
        "Um workspace guarda as abas da janela: cada terminal na sua pasta, e cada Claude \
         dormindo na sua conversa. Clique no nome no alto da árvore para criar um ou abrir \
         outro. Apagar não fecha nenhuma aba. Um workspace aberto em outra janela fica."
    )]
    .spacing(10);
    if workspaces.is_empty() {
        list = list.push(note("Nenhum workspace ainda."));
    }
    for name in workspaces {
        let label = if current == Some(name.as_str()) {
            format!("{name} (esta janela)")
        } else {
            name.clone()
        };
        list = list.push(
            row![
                text(label).size(14).width(Length::Fill),
                action(
                    "Apagar",
                    Kind::Danger,
                    Some(Message::DeleteWorkspace(name.clone()))
                ),
            ]
            .align_y(Alignment::Center),
        );
    }

    list.into()
}

fn sleep_label(minutes: u32) -> String {
    match minutes {
        0 => "Nunca".to_string(),
        minutes if minutes % 60 == 0 => format!("{} h", minutes / 60),
        minutes => format!("{minutes} min"),
    }
}

fn version<'a>(settings: &'a Settings) -> Element<'a, Message> {
    let origin = match &settings.install {
        Some(install) => format!("Instalado em {}", install.directory.display()),
        None if install::from_package() => "Instalado por um pacote do sistema.".to_string(),
        None => "Cópia avulsa: ela não veio do instalador.".to_string(),
    };

    column![
        text(format!("lkterm {}", Version::current())).size(15),
        note(origin),
    ]
    .spacing(4)
    .into()
}

fn update<'a>(settings: &'a Settings) -> Element<'a, Message> {
    let installed = settings.install.is_some();
    let search = |label| action(label, Kind::Normal, Some(Message::Check));

    let (status, control): (Element<'a, Message>, Element<'a, Message>) = match &settings.update {
        Update::Idle => (
            note("Procura a versão mais nova no GitHub."),
            search("Procurar atualização"),
        ),
        Update::Checking => (
            note("Procurando..."),
            action("Procurar atualização", Kind::Normal, None),
        ),
        Update::UpToDate => (
            plain("Você já tem a versão mais nova."),
            search("Procurar de novo"),
        ),
        Update::Available(release) if installed => (
            plain(format!("A versão {} está disponível.", release.version)),
            action(
                format!("Atualizar para {}", release.version),
                Kind::Normal,
                Some(Message::Install),
            ),
        ),
        // A loose copy has no installer to run. The user gets the new
        // files from the page.
        Update::Available(release) => (
            plain(format!("A versão {} está disponível.", release.version)),
            action(
                "Abrir a página de download",
                Kind::Normal,
                Some(Message::Downloads),
            ),
        ),
        Update::Installing(release) => (
            note(format!(
                "Baixando e instalando a versão {}...",
                release.version
            )),
            action("Atualizando...", Kind::Normal, None),
        ),
        Update::Installed(version) => (
            plain(format!(
                "A versão {version} está instalada. Esta janela continua na versão antiga. \
                 Abra uma janela nova para usar a versão nova."
            )),
            search("Procurar de novo"),
        ),
        Update::Failed(error) => (
            text(error.to_string()).size(13).color(ui::RED).into(),
            search("Tentar de novo"),
        ),
    };

    let mut content = column![status, control].spacing(10);
    if installed {
        content = content.push(note(
            "A atualização não fecha as janelas abertas. Elas continuam na versão antiga.",
        ));
    }

    content.into()
}

fn uninstall<'a>(settings: &'a Settings) -> Element<'a, Message> {
    if install::from_package() {
        return note("Para remover, use o gerenciador de pacotes do sistema.");
    }
    if settings.install.is_none() {
        return note(
            "Esta cópia não veio do instalador. Para remover, apague a pasta do programa.",
        );
    }

    let mut content = if settings.confirms_uninstall {
        column![
            plain(
                "As abas desta janela vão fechar. Feche também as outras janelas do lkterm: \
                 o desinstalador espera por elas."
            ),
            row![
                action("Desinstalar agora", Kind::Danger, Some(Message::Uninstall)),
                action("Cancelar", Kind::Normal, Some(Message::CancelUninstall)),
            ]
            .spacing(8),
        ]
    } else {
        column![
            note("Remove o programa e as preferências deste computador."),
            action("Desinstalar", Kind::Danger, Some(Message::AskUninstall)),
        ]
    }
    .spacing(10);

    if let Some(error) = &settings.uninstall_error {
        let error = format!("O desinstalador não abriu: {error}");
        content = content.push(text(error).size(13).color(ui::RED));
    }

    content.into()
}

/// A part of the page, with its small gray title.
fn section<'a>(title: &'a str, body: Element<'a, Message>) -> Element<'a, Message> {
    column![text(title).size(12).color(ui::TEXT_DIM), body]
        .spacing(8)
        .into()
}

fn plain<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(content).size(13).into()
}

/// A text that explains. It is less visible than the text around it.
fn note<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(content).size(13).color(ui::TEXT_DIM).into()
}

#[derive(Clone, Copy)]
enum Kind {
    Normal,
    /// For an action that the user cannot undo.
    Danger,
    /// The one that is in effect, among some choices.
    Chosen,
}

/// A button. `None`: it shows, but it cannot be used now.
fn action<'a>(
    label: impl text::IntoFragment<'a>,
    kind: Kind,
    message: Option<Message>,
) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([6, 12])
        .style(move |_, status| {
            let (text_color, border) = match (kind, status) {
                (_, button::Status::Disabled) => (ui::GRAY, ui::BORDER),
                (Kind::Normal, _) => (ui::TEXT, ui::BORDER),
                (Kind::Danger, _) => (ui::RED, ui::RED),
                (Kind::Chosen, _) => (ui::TEXT, ui::ACCENT),
            };
            let background = match (kind, status) {
                (_, button::Status::Hovered | button::Status::Pressed) => ui::ACTIVE,
                (_, button::Status::Disabled) => Color::TRANSPARENT,
                (Kind::Chosen, button::Status::Active) => ui::ACTIVE,
                (_, button::Status::Active) => ui::HOVER,
            };

            button::Style {
                background: Some(Background::Color(background)),
                text_color,
                border: Border::default().rounded(4).color(border).width(1),
                ..button::Style::default()
            }
        })
        .on_press_maybe(message)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_times_of_sleep_have_short_labels() {
        let labels: Vec<String> = SLEEP_CHOICES.into_iter().map(sleep_label).collect();

        assert_eq!(labels, ["Nunca", "10 min", "30 min", "1 h", "2 h"]);
    }
}
