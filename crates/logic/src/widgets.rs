//! The widget (`WalletWidget`, 0.20.4's layout and names: four slots, today's pass first, never an ID card), the
//! Quick Settings tile (`WalletTile`: a pass on the day, otherwise your starred card) and the icon's shortcuts
//! (`card-<id>` for the card you need now and your most used, plus **Add a card**, `add`).

use plenty_shell::shortcut::{Shortcut, ShortcutIcon};
use plenty_shell::widget::WidgetView;
use wallet::record::Card;
use wallet::views;

use crate::keep::Wallet;
use crate::phone::Phone;
use crate::w;

/// The widget's layout (0.20.4's `wallet_widget`).
pub const LAYOUT: &str = "wallet_widget";
/// The place the tile opens (the manifest's `org.plentysoftware.tile_open`): the card you most likely want now.
pub const QUICK: &str = "quick";
/// The place the Add a card shortcut opens: the scanner, with Back going to Add to your wallet.
pub const ADD: &str = "add";

/// Whether a card is a flight (from its pass), for the on-the-day rule.
fn flights<'a>(t: &'a Wallet, phone: &'a dyn Phone) -> impl Fn(&Card) -> bool + 'a {
    move |c: &Card| t.is_flight(c, phone)
}

/// The widget's cards: today's pass first, then the most used, four in all.
pub fn widget_cards<'a>(t: &'a Wallet, phone: &dyn Phone) -> Vec<&'a Card> {
    let all = t.store.all();
    let f = flights(t, phone);
    views::widget_cards(&all, &t.settings, phone.now(), &f)
}

/// What the widget shows.
pub fn widget(t: &Wallet, phone: &dyn Phone) -> WidgetView {
    let cards = widget_cards(t, phone);
    let mut v = WidgetView::new(LAYOUT)
        .text("widget_title", &w("w_wallet"))
        .open("widget_title", "")
        .shown("widget_empty", cards.is_empty())
        .text("widget_empty", &w("w_widget_empty"))
        .open("widget_empty", "");
    for i in 1..=views::WIDGET_SLOTS {
        let slot = format!("slot{i}");
        match cards.get(i - 1) {
            Some(c) => {
                let colour = u32::from_ne_bytes(c.colour.to_ne_bytes()) | 0xFF00_0000;
                v = v
                    .shown(&slot, true)
                    .tint(&format!("{slot}_bg"), colour)
                    .text(&format!("{slot}_name"), &c.name)
                    .text_colour(&format!("{slot}_name"), on_colour(colour))
                    .spoken(&slot, &c.name)
                    .open(&slot, &crate::remind::place(&c.id));
            }
            None => {
                // the row stays, its slot just empty (the layout keeps its place)
                v = v.shown(&slot, false);
            }
        }
    }
    v
}

/// White words, or dark ones on a light card (4.5:1 either way).
pub fn on_colour(argb: u32) -> u32 {
    let ch = |shift: u32| {
        let c = f64::from((argb >> shift) & 0xFF) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0);
    if (1.05) / (l + 0.05) >= 4.5 {
        0xFFFF_FFFF
    } else {
        0xFF16_1A1F
    }
}

/// The card the tile opens now.
pub fn quick<'a>(t: &'a Wallet, phone: &dyn Phone) -> Option<&'a Card> {
    let all = t.store.all();
    let f = flights(t, phone);
    // a pass on the day comes first, as the widget's first slot
    let today = all
        .iter()
        .copied()
        .filter(|c| !c.archived && !c.is_id())
        .filter(|c| wallet::remind::on_the_day(c, &t.settings, phone.now(), f(c)))
        .min_by_key(|c| c.when_at);
    today.or_else(|| views::quick_card(&all, phone.now()))
}

/// The icon's shortcuts: Add a card, then the card you need now and your most used.
pub fn shortcuts(t: &Wallet, phone: &dyn Phone) -> Vec<Shortcut> {
    let all = t.store.all();
    let mut out = vec![
        Shortcut::new(views::SHORTCUT_ADD, &w("w_shortcut_add"), ADD)
            .icon(ShortcutIcon::Drawable("w_ic_add".into())),
    ];
    for c in views::shortcut_cards(&all, phone.now()) {
        out.push(card_shortcut(c));
    }
    out
}

/// One card's shortcut (also Add to home screen): a badge in the card's colour with its initials.
pub fn card_shortcut(c: &Card) -> Shortcut {
    let colour = u32::from_ne_bytes(c.colour.to_ne_bytes()) | 0xFF00_0000;
    let mut s = Shortcut::new(
        &views::shortcut_id(c),
        &views::shortcut_label(c),
        &crate::remind::place(&c.id),
    )
    .icon(ShortcutIcon::Badge {
        colour,
        on: on_colour(colour),
        letters: views::initials(&c.name),
    });
    s.long_label = c.name.clone();
    s
}

/// After a change: the widget, tile and shortcuts drawn again.
pub fn changed(phone: &dyn Phone, t: &Wallet) {
    phone.widgets_changed();
    phone.set_tile(&quick(t, phone).map(|c| c.name.clone()).unwrap_or_default());
    phone.set_shortcuts(&shortcuts(t, phone));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};
    use wallet::record::{ID, PASS};

    #[test]
    fn todays_pass_first_never_an_id_card() {
        let p = Fake::new();
        let mut t = Wallet::default();
        for (i, n) in ["FreshMart", "Gym", "Library", "Servo", "Pool"]
            .iter()
            .enumerate()
        {
            let mut c = Card::new(n, 1);
            c.id = format!("c{i}");
            c.uses = 10 - i as i64;
            t.store.put(c);
        }
        let mut id = Card::new("Licence", 1);
        id.kind = ID.into();
        id.uses = 100;
        t.store.put(id);
        let mut pass = Card::new("Home game", 1);
        pass.id = "p".into();
        pass.kind = PASS.into();
        pass.when_at = Some(MONDAY_8AM + 3_600_000);
        t.store.put(pass);
        let cards = widget_cards(&t, &p);
        assert_eq!(cards.len(), 4);
        assert_eq!(cards[0].id, "p");
        assert!(cards.iter().all(|c| !c.is_id()));
        let v = widget(&t, &p).encode();
        assert!(v.iter().any(|l| l.contains("Home game")));
        assert_eq!(quick(&t, &p).unwrap().id, "p");
        changed(&p, &t);
        assert_eq!(*p.tile.borrow(), "Home game");
        let s = p.shortcuts.borrow();
        assert_eq!(s[0].id, "add");
        assert!(s.iter().any(|x| x.id == "card-p"));
        assert!(!s.iter().any(|x| x.label == "Licence"));
    }

    #[test]
    fn empty_says_so() {
        let p = Fake::new();
        let t = Wallet::default();
        let v = widget(&t, &p).encode();
        assert!(v.iter().any(|l| l.contains("Add cards to see them here")));
        assert_eq!(on_colour(0xFFFF_FFFF), 0xFF16_1A1F);
        assert_eq!(on_colour(0xFF5C_3A21), 0xFFFF_FFFF);
    }
}
