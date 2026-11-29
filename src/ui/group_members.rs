//! A group's members in a dialog of their own, opened from the info panel's
//! "View all members": the panel shows only a few rows, and a large group
//! is easier to browse and search here. The rows are the panel's own, with
//! the same admin tags and menus.

use crate::app::App;
use crate::model::Action;
use crate::theme;

use super::info::{MEMBER_ROW_HEIGHT, member_rows, take_members};

/// The search field, for focus and interaction tests.
pub fn search_id() -> egui::Id {
    egui::Id::new("group-members-search")
}

pub fn show(app: &mut App, ui: &mut egui::Ui, chat: &str) {
    let palette = app.palette;
    // A group we left or that went away takes its dialog with it.
    if app.chat(chat).is_none_or(|chat| !chat.is_group()) {
        app.actions.push(Action::CloseDialog);
        return;
    }
    super::dialogs::title(ui, app, &crate::i18n::gettext(app.locale, "Group members"));
    let members = take_members(app, chat);
    let hint = crate::i18n::gettext(app.locale, "Search name or number");
    let search = super::widgets::search_field(
        ui,
        &palette,
        search_id(),
        &mut app.new_chat_search,
        &hint,
        ui.available_width(),
    );
    if ui.memory(|memory| memory.focused().is_none()) {
        search.request_focus();
    }
    let query = app.new_chat_search.trim().to_owned();
    let found = matching(&members, &query);
    let shown: &[(String, String)] = found.as_deref().unwrap_or(&members[..]);
    // The count follows the search, so it says how many the list holds.
    theme::text(
        ui,
        crate::i18n::ngettext(app.locale, "{} member", "{} members", shown.len() as u32)
            .replace("{}", &shown.len().to_string()),
        theme::medium(12.5),
        palette.secondary,
    );
    let mut picked = None;
    if members.is_empty() {
        // The list comes with the group's metadata, which may not be in yet.
        theme::text(
            ui,
            crate::i18n::gettext(app.locale, "The members are not known yet"),
            theme::regular(13.0),
            palette.secondary,
        );
    } else if shown.is_empty() {
        theme::text(
            ui,
            crate::i18n::gettext(app.locale, "No matching members"),
            theme::regular(13.0),
            palette.secondary,
        );
    } else {
        // As tall as its rows, up to the room the window leaves the dialog.
        let room = (ui.ctx().content_rect().height() - 240.0).clamp(120.0, 520.0);
        let height = (shown.len() as f32 * MEMBER_ROW_HEIGHT).min(room);
        ui.scope(|ui| {
            picked = Some(member_rows(app, ui, chat, shown, height));
        });
    }
    app.info_members = Some((chat.to_owned(), members));
    let Some(picked) = picked else {
        return;
    };
    let actions = picked.actions(chat, app.me.as_deref());
    // A member's own panel opens beside the chat, under no dialog.
    if actions
        .iter()
        .any(|action| matches!(action, Action::OpenInfo(_)))
    {
        app.actions.push(Action::CloseDialog);
    }
    app.actions.extend(actions);
}

/// The members matching `query` by name, accents and case aside, or, for a
/// query of digits, by phone number; `None` for an empty query, which lists
/// everyone.
fn matching(members: &[(String, String)], query: &str) -> Option<Vec<(String, String)>> {
    if query.is_empty() {
        return None;
    }
    let needle = crate::util::search_key(query);
    // "+49 170 …" searches numbers; a name with a digit in it does not.
    let number = query
        .chars()
        .all(|c| c.is_ascii_digit() || " +-().".contains(c))
        .then(|| {
            query
                .chars()
                .filter(char::is_ascii_digit)
                .collect::<String>()
        })
        .filter(|digits| !digits.is_empty());
    Some(
        members
            .iter()
            .filter(|(id, name)| {
                crate::util::search_matches(
                    &crate::util::search_key(name.trim_start_matches('~')),
                    &needle,
                ) || number.as_deref().is_some_and(|digits| {
                    crate::model::phone_of(id).is_some_and(|phone| phone.contains(digits))
                })
            })
            .cloned()
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::matching;

    fn members() -> Vec<(String, String)> {
        [
            ("491701111111@s.whatsapp.net", "José Álvarez"),
            ("12025550137@s.whatsapp.net", "~Marta"),
            ("4915112345678@s.whatsapp.net", "Room 42"),
            ("123456789@lid", "+1 555 0100"),
        ]
        .iter()
        .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
        .collect()
    }

    fn names(found: Option<Vec<(String, String)>>) -> Vec<String> {
        found
            .expect("a query filters")
            .into_iter()
            .map(|(_, name)| name)
            .collect()
    }

    /// No query lists everyone, in the order the panel sorted them.
    #[test]
    fn an_empty_search_lists_everyone() {
        assert!(matching(&members(), "").is_none());
    }

    /// Names match without their case or accents, and a pushname's tilde
    /// is not part of the name.
    #[test]
    fn names_match_without_case_or_accents() {
        assert_eq!(names(matching(&members(), "jose")), ["José Álvarez"]);
        assert_eq!(names(matching(&members(), "ALVA")), ["José Álvarez"]);
        assert_eq!(names(matching(&members(), "mar")), ["~Marta"]);
        assert!(names(matching(&members(), "nobody")).is_empty());
    }

    /// A query of digits finds members by phone number, however it is
    /// spaced or prefixed; a name with a digit in it is a name search.
    #[test]
    fn digits_find_members_by_number() {
        assert_eq!(names(matching(&members(), "+1 202 555")), ["~Marta"]);
        assert_eq!(names(matching(&members(), "1701111")), ["José Álvarez"]);
        assert_eq!(names(matching(&members(), "Room 4")), ["Room 42"]);
    }
}
