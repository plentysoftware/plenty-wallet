//! Wallet's own Settings pages (handover §7) and what Plenty Core's shared pages need from Wallet: the main page in
//! the fixed order (Plenty Connect, Other ways to sync; Your data, Backups, Recycle bin; **Wallet**: Showing a card,
//! Groups, Pass updates; Notifications; Permissions; Look and feel with Make it yours's Widgets first; Privacy and
//! security with ID cards and What leaves your phone; Help and About).

use plenty_ui::settings::{make, App, Need, NeedGroup, Page, Row, Section, Value};
use wallet::settings::{Row as WRow, Val};
use wallet::sync::SendKind;

use crate::keep::Wallet;
use crate::w;

/// Showing a card.
pub const SHOWING: &str = "w_showing";
/// Groups.
pub const GROUPS: &str = "w_groups";
/// Pass updates.
pub const PASS_UPDATES: &str = "w_pass_updates";
/// Other apps and files (from Your data).
pub const OTHER_APPS: &str = "w_other_apps";
/// Other apps and files' PDF or picture row: a picture or a PDF to bring in.
pub const OTHER_PICTURE: &str = "w_other_picture";

/// What Settings' main page holds (Plenty Core builds it in the fixed order).
pub fn app() -> App {
    App {
        name: w("app_name"),
        description: w("w_settings_desc"),
        connect: true,
        other_sync: true,
        backups: true,
        bin: true,
        own: vec![make::section(
            Some(&w("w_wallet")),
            vec![
                make::opens(&w("w_p_showing"), "card", SHOWING),
                make::opens(&w("w_p_groups"), "folder", GROUPS),
                make::opens(&w("w_p_updates"), "ticket", PASS_UPDATES),
            ],
        )],
        notifications: true,
        permissions: true,
        advanced: false,
        help_page: Some("https://github.com/plentysoftware/plenty-wallet#help".into()),
        version: crate::VERSION.into(),
        home_assistant: false,
        widgets: vec![
            make::action(
                &w("w_widget_add"),
                Some(&w("w_widget_by_hand")),
                "w_widget_add",
                None,
                false,
            ),
            make::action(
                &w("w_tile_add"),
                Some(&w("w_tile_by_hand")),
                "w_tile_add",
                None,
                false,
            ),
            make::note(&w("w_shortcuts_note")),
        ],
        bottom_bar: false,
        // Wallet's export can take a password; it doesn't carry the Plenty Connect details (STATUS, 15 Dec)
        export: plenty_ui::settings::Export {
            password: true,
            connect: false,
        },
    }
}

/// The crates About thanks (handover §4 #16), and the file formats.
pub fn credits() -> Vec<String> {
    let mut v: Vec<String> = [
        "Slint",
        "rxing",
        "zip",
        "flate2",
        "jiff",
        "serde_json",
        "image",
        "rusqlite",
        "zxing-android-embedded",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    v.push(w("w_credit_formats"));
    v
}

fn value_of(v: &Val) -> Value {
    match v {
        Val::Bool(b) => Value::Bool(*b),
        Val::Int(i) => Value::Int(*i),
        Val::Text(s) => Value::Text((*s).to_string()),
    }
}

/// One of the engine's rows as a page row, its value now from `t`.
fn row(t: &Wallet, r: WRow) -> Option<Row> {
    if !r.visible {
        return None;
    }
    let now = t
        .settings
        .to_map()
        .get(r.key)
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    Some(match r.choices {
        None => make::toggle(
            &r.title,
            r.info.as_deref(),
            r.key,
            now.as_bool().unwrap_or(false),
            None,
        ),
        Some(choices) => {
            let chosen = match &now {
                serde_json::Value::Bool(b) => Value::Bool(*b),
                serde_json::Value::Number(n) => Value::Int(n.as_i64().unwrap_or(0)),
                serde_json::Value::String(s) => Value::Text(s.clone()),
                _ => Value::Int(0),
            };
            make::choice(
                &r.title,
                r.info.as_deref(),
                r.key,
                choices
                    .iter()
                    .map(|(v, s)| (value_of(v), s.clone()))
                    .collect(),
                chosen,
            )
        }
    })
}

fn sections(t: &Wallet, rows: Vec<(String, Vec<WRow>)>) -> Vec<Section> {
    rows.into_iter()
        .map(|(label, rs)| {
            make::section(
                Some(&label),
                rs.into_iter().filter_map(|r| row(t, r)).collect(),
            )
        })
        .collect()
}

/// What the phone allows, for Notifications and Permissions.
#[derive(Debug, Clone, Copy, Default)]
pub struct Allowed {
    /// Notifications.
    pub notifications: bool,
    /// The camera.
    pub camera: bool,
}

/// One of Wallet's own pages, or one of the shared pages Wallet fills (Notifications, Permissions).
pub fn page(t: &Wallet, id: &str, a: Allowed, r: &wallet::format::Region) -> Option<Page> {
    match id {
        SHOWING => Some(make::page(
            SHOWING,
            &w("w_p_showing"),
            &w("w_p_showing_desc"),
            sections(t, wallet::settings::showing_rows()),
        )),
        GROUPS => {
            let mut rows: Vec<Row> = t
                .store
                .groups(&t.settings.groups)
                .into_iter()
                .map(|g| Row::Action {
                    value: Some(wallet::views::group_count(&t.store, &g)),
                    title: g,
                    info: None,
                    id: "w_group",
                    danger: false,
                    icon: None,
                })
                .collect();
            rows.push(Row::Action {
                title: w("w_new_group"),
                info: None,
                id: "w_new_group",
                value: None,
                danger: false,
                icon: Some("add"),
            });
            Some(make::page(
                GROUPS,
                &w("w_p_groups"),
                &w("w_p_groups_desc"),
                vec![make::section(None, rows)],
            ))
        }
        PASS_UPDATES => {
            let mut rows: Vec<Row> = wallet::settings::pass_update_rows()
                .into_iter()
                .filter_map(|x| row(t, x))
                .collect();
            rows.push(make::action(
                &w("w_update_now"),
                Some(&w("w_update_now_info")),
                "w_check_now",
                None,
                false,
            ));
            rows.push(make::note(&w("w_updates_privacy")));
            Some(make::page(
                PASS_UPDATES,
                &w("w_p_updates"),
                &w("w_p_updates_desc"),
                vec![make::section(None, rows)],
            ))
        }
        OTHER_APPS => {
            // each row brings that app's file in (they looked like rows and did nothing: the alignment findings,
            // 17 Dec 2026); a picture goes through Android's photo picker, a PDF through the file picker
            let mut rows: Vec<Row> = vec![make::note(&w("w_ie_intro")), make::note(&w("w_ie_tap"))];
            let picture = w("w_fmt_picture");
            for (name, line, way) in wallet::data::other_apps() {
                let id = if name == picture {
                    OTHER_PICTURE
                } else {
                    "choose_import"
                };
                rows.push(Row::Action {
                    title: name,
                    info: Some(line),
                    id,
                    value: Some(way),
                    danger: false,
                    icon: None,
                });
            }
            Some(make::page(
                OTHER_APPS,
                &w("w_data_apps_row"),
                &w("w_data_apps_row_info"),
                vec![
                    make::section(Some(&w("w_ie_apps")), rows),
                    make::section(
                        Some(&w("w_ie_barcodes")),
                        vec![make::note(&wallet::barcode::all_labels().join(", "))],
                    ),
                ],
            ))
        }
        plenty_ui::settings::ids::NOTIFICATIONS => {
            let mut own = Vec::new();
            if !a.notifications {
                own.push(make::section(
                    None,
                    vec![make::action(
                        &w("w_allow_notifications"),
                        Some(&w("w_allow_notifications_info")),
                        "w_allow_notifications",
                        None,
                        false,
                    )],
                ));
            }
            own.extend(sections(
                t,
                wallet::settings::notification_rows(&t.settings, r),
            ));
            let mut p = plenty_ui::settings::notifications(own, true);
            p.description = w("w_reminders_desc");
            Some(p)
        }
        plenty_ui::settings::ids::PERMISSIONS => Some(plenty_ui::settings::permissions_grouped(
            &[NeedGroup {
                label: w("w_perm_label"),
                needs: vec![
                    Need {
                        id: "camera",
                        title: w("w_perm_camera"),
                        why: w("w_perm_camera_why"),
                        allowed: a.camera,
                    },
                    Need {
                        id: "notifications",
                        title: w("w_perm_notifications"),
                        why: w("w_perm_notifications_why"),
                        allowed: a.notifications,
                    },
                ],
            }],
            None,
        )),
        _ => None,
    }
}

/// Privacy and security: Plenty Core's page (App lock, Hide from screenshots, Going online), then **ID cards**
/// (Lock ID cards, Keep ID cards on this phone only, the ID line) and **What leaves your phone**.
pub fn privacy(t: &Wallet, lock_on: bool, lock_after: i64, online: &[Row]) -> Page {
    privacy_on(
        t,
        plenty_ui::settings::privacy(lock_on, lock_after, t.shared.hide_screens, online),
    )
}

/// Wallet's sections (ID cards, What leaves your phone) added to Plenty Core's Privacy and security page, which
/// already holds the privacy round's rows Wallet turns on ([`pieces`]).
pub fn privacy_on(t: &Wallet, mut p: Page) -> Page {
    let mut ids: Vec<Row> = wallet::settings::id_rows()
        .into_iter()
        .filter_map(|x| row(t, x))
        .collect();
    ids.push(make::note(&t.settings.id_line()));
    p.sections.push(Section {
        label: Some(w("w_kind_id_plural")),
        rows: ids,
    });
    p.sections.push(Section {
        label: Some(w("w_s_leaves")),
        rows: vec![make::note(&w("w_leaves_text"))],
    });
    p
}

/// The privacy round's pieces Wallet turns on (Plenty Core's docs/PRIVACY-ROUND.md): clearing a copied card number
/// from the clipboard, and, as Wallet goes online for pass updates, offline mode, a proxy or Tor for them, and What
/// this app sent. Not Share privately or plain file names: every photo is drawn again smaller when it's added (no
/// location or hidden details are kept) and a shared barcode is drawn fresh. Not Lock exports: Wallet's exports
/// already ask for a password of their own (0.20.4's).
pub fn pieces() -> plenty_ui::privacy::Pieces {
    plenty_ui::privacy::Pieces {
        clipboard: true,
        offline: true,
        proxy: true,
        sent: true,
        ..Default::default()
    }
}

/// Privacy's Going online rows: only your own Plenty Connect server, and a pass's own address for pass updates.
pub fn online() -> Vec<Row> {
    vec![
        make::note(&w("w_online_connect")),
        make::note(&w("w_updates_privacy")),
    ]
}

/// What this app sends, for Plenty Connect's page: (kind, words, on).
pub fn kinds(t: &Wallet) -> Vec<(String, String, bool)> {
    SendKind::ALL
        .iter()
        .map(|k| (k.key().to_string(), k.words(), t.own.sends.is_on(*k)))
        .collect()
}

/// The Stays on this phone note.
pub fn stays_here() -> String {
    wallet::sync::stays_note()
}

/// Sets one of Wallet's own settings from a page. None when it isn't Wallet's; else what it needs first.
pub fn set(
    phone: &dyn crate::phone::Phone,
    t: &mut Wallet,
    key: &str,
    v: &Value,
) -> Option<crate::act::Needs> {
    if !wallet::settings::DEFAULTS.iter().any(|(k, _)| *k == key) {
        return None;
    }
    Some(crate::act::set_setting(phone, t, key, v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    fn rows(p: &Page) -> Vec<String> {
        p.sections
            .iter()
            .flat_map(|s| &s.rows)
            .map(|r| r.title().to_string())
            .collect()
    }

    #[test]
    fn the_main_page_in_its_order() {
        let main = plenty_ui::settings::main(&app());
        let titles = rows(&main);
        let at = |t: &str| titles.iter().position(|x| x == t).unwrap();
        assert!(at("Plenty Connect") < at("Showing a card"));
        assert!(at("Showing a card") < at("Groups"));
        assert!(at("Groups") < at("Pass updates"));
        assert!(at("Pass updates") < at("Notifications"));
    }

    #[test]
    fn own_pages_and_their_settings() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let r = wallet::format::Region::default();
        let s = page(&t, SHOWING, Allowed::default(), &r).unwrap();
        assert!(rows(&s).iter().any(|x| x == "Full brightness"));
        let g = page(&t, GROUPS, Allowed::default(), &r).unwrap();
        assert!(rows(&g).iter().any(|x| x == "Shopping"));
        assert!(rows(&g).iter().any(|x| x == "New group"));
        let u = page(&t, PASS_UPDATES, Allowed::default(), &r).unwrap();
        assert!(rows(&u).iter().any(|x| x == "Check now"));
        let n = page(
            &t,
            plenty_ui::settings::ids::NOTIFICATIONS,
            Allowed::default(),
            &r,
        )
        .unwrap();
        assert!(rows(&n).iter().any(|x| x == "On the day of a pass"));
        assert!(rows(&n).iter().any(|x| x == "Allow notifications"));
        let pr = privacy(&t, false, 0, &online());
        assert!(rows(&pr).iter().any(|x| x == "Lock ID cards"));
        let ps = pieces();
        assert!(ps.clipboard && ps.offline && ps.proxy && ps.sent);
        assert!(!ps.share_privately && !ps.lock_exports && !ps.private_notifications);
        assert_eq!(kinds(&t).len(), 2);
        assert_eq!(
            set(&p, &mut t, "lock_ids", &Value::Bool(false)),
            Some(crate::act::Needs::Unlock)
        );
        assert_eq!(set(&p, &mut t, "plenty_bold", &Value::Bool(true)), None);
        assert!(page(&t, OTHER_APPS, Allowed::default(), &r).is_some());
    }
}
